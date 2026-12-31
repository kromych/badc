// Made by `scripts/gen_neon.py` from the instructions that rustc emits for each function. A blank
// line ends an item: the compiler leaves out the functions that a program does not name.

use crate::arch::asm;
use crate::fmt;
use crate::mem::transmute;

macro_rules! vectors {
    ($($name:ident $len:literal $t:ty;)*) => { $(
        #[repr(simd)]
        #[derive(Copy, Clone)]
        pub struct $name([$t; $len]);

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let mut tuple = f.debug_tuple(stringify!($name));
                self.0.iter().for_each(|e| {
                    tuple.field(e);
                });
                tuple.finish()
            }
        }
    )* };
}
vectors! {
    int8x8_t 8 i8;
    uint8x8_t 8 u8;
    poly8x8_t 8 u8;
    int16x4_t 4 i16;
    uint16x4_t 4 u16;
    poly16x4_t 4 u16;
    float16x4_t 4 f16;
    int32x2_t 2 i32;
    uint32x2_t 2 u32;
    float32x2_t 2 f32;
    int64x1_t 1 i64;
    uint64x1_t 1 u64;
    poly64x1_t 1 u64;
    float64x1_t 1 f64;
    int8x16_t 16 i8;
    uint8x16_t 16 u8;
    poly8x16_t 16 u8;
    int16x8_t 8 i16;
    uint16x8_t 8 u16;
    poly16x8_t 8 u16;
    float16x8_t 8 f16;
    int32x4_t 4 i32;
    uint32x4_t 4 u32;
    float32x4_t 4 f32;
    int64x2_t 2 i64;
    uint64x2_t 2 u64;
    poly64x2_t 2 u64;
    float64x2_t 2 f64;
}

macro_rules! lists {
    ($($name:ident $($part:ident)*;)*) => { $(
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct $name($(pub $part),*);
    )* };
}
lists! {
    int8x8x2_t int8x8_t int8x8_t;
    int8x8x3_t int8x8_t int8x8_t int8x8_t;
    int8x8x4_t int8x8_t int8x8_t int8x8_t int8x8_t;
    uint8x8x2_t uint8x8_t uint8x8_t;
    uint8x8x3_t uint8x8_t uint8x8_t uint8x8_t;
    uint8x8x4_t uint8x8_t uint8x8_t uint8x8_t uint8x8_t;
    poly8x8x2_t poly8x8_t poly8x8_t;
    poly8x8x3_t poly8x8_t poly8x8_t poly8x8_t;
    poly8x8x4_t poly8x8_t poly8x8_t poly8x8_t poly8x8_t;
    int16x4x2_t int16x4_t int16x4_t;
    int16x4x3_t int16x4_t int16x4_t int16x4_t;
    int16x4x4_t int16x4_t int16x4_t int16x4_t int16x4_t;
    uint16x4x2_t uint16x4_t uint16x4_t;
    uint16x4x3_t uint16x4_t uint16x4_t uint16x4_t;
    uint16x4x4_t uint16x4_t uint16x4_t uint16x4_t uint16x4_t;
    poly16x4x2_t poly16x4_t poly16x4_t;
    poly16x4x3_t poly16x4_t poly16x4_t poly16x4_t;
    poly16x4x4_t poly16x4_t poly16x4_t poly16x4_t poly16x4_t;
    float16x4x2_t float16x4_t float16x4_t;
    float16x4x3_t float16x4_t float16x4_t float16x4_t;
    float16x4x4_t float16x4_t float16x4_t float16x4_t float16x4_t;
    int32x2x2_t int32x2_t int32x2_t;
    int32x2x3_t int32x2_t int32x2_t int32x2_t;
    int32x2x4_t int32x2_t int32x2_t int32x2_t int32x2_t;
    uint32x2x2_t uint32x2_t uint32x2_t;
    uint32x2x3_t uint32x2_t uint32x2_t uint32x2_t;
    uint32x2x4_t uint32x2_t uint32x2_t uint32x2_t uint32x2_t;
    float32x2x2_t float32x2_t float32x2_t;
    float32x2x3_t float32x2_t float32x2_t float32x2_t;
    float32x2x4_t float32x2_t float32x2_t float32x2_t float32x2_t;
    int64x1x2_t int64x1_t int64x1_t;
    int64x1x3_t int64x1_t int64x1_t int64x1_t;
    int64x1x4_t int64x1_t int64x1_t int64x1_t int64x1_t;
    uint64x1x2_t uint64x1_t uint64x1_t;
    uint64x1x3_t uint64x1_t uint64x1_t uint64x1_t;
    uint64x1x4_t uint64x1_t uint64x1_t uint64x1_t uint64x1_t;
    poly64x1x2_t poly64x1_t poly64x1_t;
    poly64x1x3_t poly64x1_t poly64x1_t poly64x1_t;
    poly64x1x4_t poly64x1_t poly64x1_t poly64x1_t poly64x1_t;
    float64x1x2_t float64x1_t float64x1_t;
    float64x1x3_t float64x1_t float64x1_t float64x1_t;
    float64x1x4_t float64x1_t float64x1_t float64x1_t float64x1_t;
    int8x16x2_t int8x16_t int8x16_t;
    int8x16x3_t int8x16_t int8x16_t int8x16_t;
    int8x16x4_t int8x16_t int8x16_t int8x16_t int8x16_t;
    uint8x16x2_t uint8x16_t uint8x16_t;
    uint8x16x3_t uint8x16_t uint8x16_t uint8x16_t;
    uint8x16x4_t uint8x16_t uint8x16_t uint8x16_t uint8x16_t;
    poly8x16x2_t poly8x16_t poly8x16_t;
    poly8x16x3_t poly8x16_t poly8x16_t poly8x16_t;
    poly8x16x4_t poly8x16_t poly8x16_t poly8x16_t poly8x16_t;
    int16x8x2_t int16x8_t int16x8_t;
    int16x8x3_t int16x8_t int16x8_t int16x8_t;
    int16x8x4_t int16x8_t int16x8_t int16x8_t int16x8_t;
    uint16x8x2_t uint16x8_t uint16x8_t;
    uint16x8x3_t uint16x8_t uint16x8_t uint16x8_t;
    uint16x8x4_t uint16x8_t uint16x8_t uint16x8_t uint16x8_t;
    poly16x8x2_t poly16x8_t poly16x8_t;
    poly16x8x3_t poly16x8_t poly16x8_t poly16x8_t;
    poly16x8x4_t poly16x8_t poly16x8_t poly16x8_t poly16x8_t;
    float16x8x2_t float16x8_t float16x8_t;
    float16x8x3_t float16x8_t float16x8_t float16x8_t;
    float16x8x4_t float16x8_t float16x8_t float16x8_t float16x8_t;
    int32x4x2_t int32x4_t int32x4_t;
    int32x4x3_t int32x4_t int32x4_t int32x4_t;
    int32x4x4_t int32x4_t int32x4_t int32x4_t int32x4_t;
    uint32x4x2_t uint32x4_t uint32x4_t;
    uint32x4x3_t uint32x4_t uint32x4_t uint32x4_t;
    uint32x4x4_t uint32x4_t uint32x4_t uint32x4_t uint32x4_t;
    float32x4x2_t float32x4_t float32x4_t;
    float32x4x3_t float32x4_t float32x4_t float32x4_t;
    float32x4x4_t float32x4_t float32x4_t float32x4_t float32x4_t;
    int64x2x2_t int64x2_t int64x2_t;
    int64x2x3_t int64x2_t int64x2_t int64x2_t;
    int64x2x4_t int64x2_t int64x2_t int64x2_t int64x2_t;
    uint64x2x2_t uint64x2_t uint64x2_t;
    uint64x2x3_t uint64x2_t uint64x2_t uint64x2_t;
    uint64x2x4_t uint64x2_t uint64x2_t uint64x2_t uint64x2_t;
    poly64x2x2_t poly64x2_t poly64x2_t;
    poly64x2x3_t poly64x2_t poly64x2_t poly64x2_t;
    poly64x2x4_t poly64x2_t poly64x2_t poly64x2_t poly64x2_t;
    float64x2x2_t float64x2_t float64x2_t;
    float64x2x3_t float64x2_t float64x2_t float64x2_t;
    float64x2x4_t float64x2_t float64x2_t float64x2_t float64x2_t;
}

#[target_feature(enable = "crc")]
#[rustc_intrinsic = "crc32b {r:w}, {crc:w}, {data:w}"]
pub fn __crc32b(crc: u32, data: u8) -> u32;

#[target_feature(enable = "crc")]
#[rustc_intrinsic = "crc32cb {r:w}, {crc:w}, {data:w}"]
pub fn __crc32cb(crc: u32, data: u8) -> u32;

#[target_feature(enable = "crc")]
#[rustc_intrinsic = "crc32cx {r:w}, {crc:w}, {data:x}"]
pub fn __crc32cd(crc: u32, data: u64) -> u32;

#[target_feature(enable = "crc")]
#[rustc_intrinsic = "crc32ch {r:w}, {crc:w}, {data:w}"]
pub fn __crc32ch(crc: u32, data: u16) -> u32;

#[target_feature(enable = "crc")]
#[rustc_intrinsic = "crc32cw {r:w}, {crc:w}, {data:w}"]
pub fn __crc32cw(crc: u32, data: u32) -> u32;

#[target_feature(enable = "crc")]
#[rustc_intrinsic = "crc32x {r:w}, {crc:w}, {data:x}"]
pub fn __crc32d(crc: u32, data: u64) -> u32;

#[target_feature(enable = "crc")]
#[rustc_intrinsic = "crc32h {r:w}, {crc:w}, {data:w}"]
pub fn __crc32h(crc: u32, data: u16) -> u32;

#[target_feature(enable = "crc")]
#[rustc_intrinsic = "crc32w {r:w}, {crc:w}, {data:w}"]
pub fn __crc32w(crc: u32, data: u32) -> u32;

#[target_feature(enable = "jsconv")]
#[rustc_intrinsic = "fjcvtzs {r:w}, {a:d}"]
pub fn __jcvt(a: f64) -> i32;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "saba {a:v}.4h, {b:v}.4h, {c:v}.4h"]
pub fn vaba_s16(a: int16x4_t, b: int16x4_t, c: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "saba {a:v}.2s, {b:v}.2s, {c:v}.2s"]
pub fn vaba_s32(a: int32x2_t, b: int32x2_t, c: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "saba {a:v}.8b, {b:v}.8b, {c:v}.8b"]
pub fn vaba_s8(a: int8x8_t, b: int8x8_t, c: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uaba {a:v}.4h, {b:v}.4h, {c:v}.4h"]
pub fn vaba_u16(a: uint16x4_t, b: uint16x4_t, c: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uaba {a:v}.2s, {b:v}.2s, {c:v}.2s"]
pub fn vaba_u32(a: uint32x2_t, b: uint32x2_t, c: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uaba {a:v}.8b, {b:v}.8b, {c:v}.8b"]
pub fn vaba_u8(a: uint8x8_t, b: uint8x8_t, c: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sabal2 {a:v}.4s, {b:v}.8h, {c:v}.8h"]
pub fn vabal_high_s16(a: int32x4_t, b: int16x8_t, c: int16x8_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sabal2 {a:v}.2d, {b:v}.4s, {c:v}.4s"]
pub fn vabal_high_s32(a: int64x2_t, b: int32x4_t, c: int32x4_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sabal2 {a:v}.8h, {b:v}.16b, {c:v}.16b"]
pub fn vabal_high_s8(a: int16x8_t, b: int8x16_t, c: int8x16_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uabal2 {a:v}.4s, {b:v}.8h, {c:v}.8h"]
pub fn vabal_high_u16(a: uint32x4_t, b: uint16x8_t, c: uint16x8_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uabal2 {a:v}.2d, {b:v}.4s, {c:v}.4s"]
pub fn vabal_high_u32(a: uint64x2_t, b: uint32x4_t, c: uint32x4_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uabal2 {a:v}.8h, {b:v}.16b, {c:v}.16b"]
pub fn vabal_high_u8(a: uint16x8_t, b: uint8x16_t, c: uint8x16_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sabal {a:v}.4s, {b:v}.4h, {c:v}.4h"]
pub fn vabal_s16(a: int32x4_t, b: int16x4_t, c: int16x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sabal {a:v}.2d, {b:v}.2s, {c:v}.2s"]
pub fn vabal_s32(a: int64x2_t, b: int32x2_t, c: int32x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sabal {a:v}.8h, {b:v}.8b, {c:v}.8b"]
pub fn vabal_s8(a: int16x8_t, b: int8x8_t, c: int8x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uabal {a:v}.4s, {b:v}.4h, {c:v}.4h"]
pub fn vabal_u16(a: uint32x4_t, b: uint16x4_t, c: uint16x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uabal {a:v}.2d, {b:v}.2s, {c:v}.2s"]
pub fn vabal_u32(a: uint64x2_t, b: uint32x2_t, c: uint32x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uabal {a:v}.8h, {b:v}.8b, {c:v}.8b"]
pub fn vabal_u8(a: uint16x8_t, b: uint8x8_t, c: uint8x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "saba {a:v}.8h, {b:v}.8h, {c:v}.8h"]
pub fn vabaq_s16(a: int16x8_t, b: int16x8_t, c: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "saba {a:v}.4s, {b:v}.4s, {c:v}.4s"]
pub fn vabaq_s32(a: int32x4_t, b: int32x4_t, c: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "saba {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn vabaq_s8(a: int8x16_t, b: int8x16_t, c: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uaba {a:v}.8h, {b:v}.8h, {c:v}.8h"]
pub fn vabaq_u16(a: uint16x8_t, b: uint16x8_t, c: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uaba {a:v}.4s, {b:v}.4s, {c:v}.4s"]
pub fn vabaq_u32(a: uint32x4_t, b: uint32x4_t, c: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uaba {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn vabaq_u8(a: uint8x16_t, b: uint8x16_t, c: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fabd {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vabd_f16(a: float16x4_t, b: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fabd {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vabd_f32(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fabd {r:d}, {a:d}, {b:d}"]
pub fn vabd_f64(a: float64x1_t, b: float64x1_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sabd {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vabd_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sabd {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vabd_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sabd {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vabd_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uabd {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vabd_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uabd {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vabd_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uabd {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vabd_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fabd {r:d}, {a:d}, {b:d}"]
pub fn vabdd_f64(a: f64, b: f64) -> f64;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sabdl2 {r:v}.4s, {a:v}.8h, {b:v}.8h"]
pub fn vabdl_high_s16(a: int16x8_t, b: int16x8_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sabdl2 {r:v}.2d, {a:v}.4s, {b:v}.4s"]
pub fn vabdl_high_s32(a: int32x4_t, b: int32x4_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sabdl2 {r:v}.8h, {a:v}.16b, {b:v}.16b"]
pub fn vabdl_high_s8(a: int8x16_t, b: int8x16_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uabdl2 {r:v}.4s, {a:v}.8h, {b:v}.8h"]
pub fn vabdl_high_u16(a: uint16x8_t, b: uint16x8_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uabdl2 {r:v}.2d, {a:v}.4s, {b:v}.4s"]
pub fn vabdl_high_u32(a: uint32x4_t, b: uint32x4_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uabdl2 {r:v}.8h, {a:v}.16b, {b:v}.16b"]
pub fn vabdl_high_u8(a: uint8x16_t, b: uint8x16_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sabdl {r:v}.4s, {a:v}.4h, {b:v}.4h"]
pub fn vabdl_s16(a: int16x4_t, b: int16x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sabdl {r:v}.2d, {a:v}.2s, {b:v}.2s"]
pub fn vabdl_s32(a: int32x2_t, b: int32x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sabdl {r:v}.8h, {a:v}.8b, {b:v}.8b"]
pub fn vabdl_s8(a: int8x8_t, b: int8x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uabdl {r:v}.4s, {a:v}.4h, {b:v}.4h"]
pub fn vabdl_u16(a: uint16x4_t, b: uint16x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uabdl {r:v}.2d, {a:v}.2s, {b:v}.2s"]
pub fn vabdl_u32(a: uint32x2_t, b: uint32x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uabdl {r:v}.8h, {a:v}.8b, {b:v}.8b"]
pub fn vabdl_u8(a: uint8x8_t, b: uint8x8_t) -> uint16x8_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fabd {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vabdq_f16(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fabd {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vabdq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fabd {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vabdq_f64(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sabd {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vabdq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sabd {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vabdq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sabd {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vabdq_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uabd {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vabdq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uabd {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vabdq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uabd {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vabdq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
pub fn vabds_f32(a: f32, b: f32) -> f32 {
    let r0: f32;
    unsafe { asm!("dup {v0:v}.2s, {v0:v}.s[0]", "dup {v1:v}.2s, {v1:v}.s[0]", "fabd {v0:v}.2s, {v0:v}.2s, {v1:v}.2s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fabs {r:v}.4h, {a:v}.4h"]
pub fn vabs_f16(a: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fabs {r:v}.2s, {a:v}.2s"]
pub fn vabs_f32(a: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fabs {r:d}, {a:d}"]
pub fn vabs_f64(a: float64x1_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "abs {r:v}.4h, {a:v}.4h"]
pub fn vabs_s16(a: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "abs {r:v}.2s, {a:v}.2s"]
pub fn vabs_s32(a: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "abs {r:d}, {a:d}"]
pub fn vabs_s64(a: int64x1_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "abs {r:v}.8b, {a:v}.8b"]
pub fn vabs_s8(a: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
pub fn vabsd_s64(a: i64) -> i64 {
    let r0: i64;
    unsafe { asm!("fmov {v0:d}, {x0:x}", "abs {v0:d}, {v0:d}", "fmov {x0:x}, {v0:d}", x0 = inlateout(reg) a => r0, v0 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fabs {r:v}.8h, {a:v}.8h"]
pub fn vabsq_f16(a: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fabs {r:v}.4s, {a:v}.4s"]
pub fn vabsq_f32(a: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fabs {r:v}.2d, {a:v}.2d"]
pub fn vabsq_f64(a: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "abs {r:v}.8h, {a:v}.8h"]
pub fn vabsq_s16(a: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "abs {r:v}.4s, {a:v}.4s"]
pub fn vabsq_s32(a: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "abs {r:v}.2d, {a:v}.2d"]
pub fn vabsq_s64(a: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "abs {r:v}.16b, {a:v}.16b"]
pub fn vabsq_s8(a: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fadd {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vadd_f16(a: float16x4_t, b: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fadd {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vadd_f32(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fadd {r:d}, {a:d}, {b:d}"]
pub fn vadd_f64(a: float64x1_t, b: float64x1_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "eor {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vadd_p16(a: poly16x4_t, b: poly16x4_t) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "eor {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vadd_p64(a: poly64x1_t, b: poly64x1_t) -> poly64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "eor {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vadd_p8(a: poly8x8_t, b: poly8x8_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "add {r:v}.4h, {b:v}.4h, {a:v}.4h"]
pub fn vadd_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "add {r:v}.2s, {b:v}.2s, {a:v}.2s"]
pub fn vadd_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "add {r:d}, {b:d}, {a:d}"]
pub fn vadd_s64(a: int64x1_t, b: int64x1_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "add {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vadd_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "add {r:v}.4h, {b:v}.4h, {a:v}.4h"]
pub fn vadd_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "add {r:v}.2s, {b:v}.2s, {a:v}.2s"]
pub fn vadd_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "add {r:d}, {b:d}, {a:d}"]
pub fn vadd_u64(a: uint64x1_t, b: uint64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "add {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vadd_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "add {r:x}, {b:x}, {a:x}"]
pub fn vaddd_s64(a: i64, b: i64) -> i64;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "add {r:x}, {b:x}, {a:x}"]
pub fn vaddd_u64(a: u64, b: u64) -> u64;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addhn2 {r:v}.16b, {b:v}.8h, {a:v}.8h"]
pub fn vaddhn_high_s16(r: int8x8_t, a: int16x8_t, b: int16x8_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addhn2 {r:v}.8h, {b:v}.4s, {a:v}.4s"]
pub fn vaddhn_high_s32(r: int16x4_t, a: int32x4_t, b: int32x4_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addhn2 {r:v}.4s, {b:v}.2d, {a:v}.2d"]
pub fn vaddhn_high_s64(r: int32x2_t, a: int64x2_t, b: int64x2_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addhn2 {r:v}.16b, {b:v}.8h, {a:v}.8h"]
pub fn vaddhn_high_u16(r: uint8x8_t, a: uint16x8_t, b: uint16x8_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addhn2 {r:v}.8h, {b:v}.4s, {a:v}.4s"]
pub fn vaddhn_high_u32(r: uint16x4_t, a: uint32x4_t, b: uint32x4_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addhn2 {r:v}.4s, {b:v}.2d, {a:v}.2d"]
pub fn vaddhn_high_u64(r: uint32x2_t, a: uint64x2_t, b: uint64x2_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addhn {r:v}.8b, {b:v}.8h, {a:v}.8h"]
pub fn vaddhn_s16(a: int16x8_t, b: int16x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addhn {r:v}.4h, {b:v}.4s, {a:v}.4s"]
pub fn vaddhn_s32(a: int32x4_t, b: int32x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addhn {r:v}.2s, {b:v}.2d, {a:v}.2d"]
pub fn vaddhn_s64(a: int64x2_t, b: int64x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addhn {r:v}.8b, {b:v}.8h, {a:v}.8h"]
pub fn vaddhn_u16(a: uint16x8_t, b: uint16x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addhn {r:v}.4h, {b:v}.4s, {a:v}.4s"]
pub fn vaddhn_u32(a: uint32x4_t, b: uint32x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addhn {r:v}.2s, {b:v}.2d, {a:v}.2d"]
pub fn vaddhn_u64(a: uint64x2_t, b: uint64x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "saddl2 {r:v}.4s, {b:v}.8h, {a:v}.8h"]
pub fn vaddl_high_s16(a: int16x8_t, b: int16x8_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "saddl2 {r:v}.2d, {b:v}.4s, {a:v}.4s"]
pub fn vaddl_high_s32(a: int32x4_t, b: int32x4_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "saddl2 {r:v}.8h, {b:v}.16b, {a:v}.16b"]
pub fn vaddl_high_s8(a: int8x16_t, b: int8x16_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uaddl2 {r:v}.4s, {b:v}.8h, {a:v}.8h"]
pub fn vaddl_high_u16(a: uint16x8_t, b: uint16x8_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uaddl2 {r:v}.2d, {b:v}.4s, {a:v}.4s"]
pub fn vaddl_high_u32(a: uint32x4_t, b: uint32x4_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uaddl2 {r:v}.8h, {b:v}.16b, {a:v}.16b"]
pub fn vaddl_high_u8(a: uint8x16_t, b: uint8x16_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "saddl {r:v}.4s, {b:v}.4h, {a:v}.4h"]
pub fn vaddl_s16(a: int16x4_t, b: int16x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "saddl {r:v}.2d, {b:v}.2s, {a:v}.2s"]
pub fn vaddl_s32(a: int32x2_t, b: int32x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "saddl {r:v}.8h, {b:v}.8b, {a:v}.8b"]
pub fn vaddl_s8(a: int8x8_t, b: int8x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uaddl {r:v}.4s, {b:v}.4h, {a:v}.4h"]
pub fn vaddl_u16(a: uint16x4_t, b: uint16x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uaddl {r:v}.2d, {b:v}.2s, {a:v}.2s"]
pub fn vaddl_u32(a: uint32x2_t, b: uint32x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uaddl {r:v}.8h, {b:v}.8b, {a:v}.8b"]
pub fn vaddl_u8(a: uint8x8_t, b: uint8x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
pub fn vaddlv_s16(a: int16x4_t) -> i32 {
    let r0: i32;
    unsafe { asm!("saddlv {v0:s}, {v0:v}.4h", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vaddlv_s32(a: int32x2_t) -> i64 {
    let r0: i64;
    unsafe { asm!("saddlp {v0:v}.1d, {v0:v}.2s", "fmov {x0:x}, {v0:d}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vaddlv_s8(a: int8x8_t) -> i16 {
    let r0: u32;
    unsafe { asm!("saddlv {v0:h}, {v0:v}.8b", "fmov {x8:w}, {v0:s}", "sxth {x0:w}, {x8:w}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, x8 = out(reg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[target_feature(enable = "neon")]
pub fn vaddlv_u16(a: uint16x4_t) -> u32 {
    let r0: u32;
    unsafe { asm!("uaddlv {v0:s}, {v0:v}.4h", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vaddlv_u32(a: uint32x2_t) -> u64 {
    let r0: u64;
    unsafe { asm!("uaddlp {v0:v}.1d, {v0:v}.2s", "fmov {x0:x}, {v0:d}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vaddlv_u8(a: uint8x8_t) -> u16 {
    let r0: u32;
    unsafe { asm!("uaddlv {v0:h}, {v0:v}.8b", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u16
}

#[target_feature(enable = "neon")]
pub fn vaddlvq_s16(a: int16x8_t) -> i32 {
    let r0: i32;
    unsafe { asm!("saddlv {v0:s}, {v0:v}.8h", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vaddlvq_s32(a: int32x4_t) -> i64 {
    let r0: i64;
    unsafe { asm!("saddlv {v0:d}, {v0:v}.4s", "fmov {x0:x}, {v0:d}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vaddlvq_s8(a: int8x16_t) -> i16 {
    let r0: u32;
    unsafe { asm!("saddlv {v0:h}, {v0:v}.16b", "fmov {x8:w}, {v0:s}", "sxth {x0:w}, {x8:w}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, x8 = out(reg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[target_feature(enable = "neon")]
pub fn vaddlvq_u16(a: uint16x8_t) -> u32 {
    let r0: u32;
    unsafe { asm!("uaddlv {v0:s}, {v0:v}.8h", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vaddlvq_u32(a: uint32x4_t) -> u64 {
    let r0: u64;
    unsafe { asm!("uaddlv {v0:d}, {v0:v}.4s", "fmov {x0:x}, {v0:d}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vaddlvq_u8(a: uint8x16_t) -> u16 {
    let r0: u32;
    unsafe { asm!("uaddlv {v0:h}, {v0:v}.16b", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u16
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fadd {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vaddq_f16(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fadd {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vaddq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fadd {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vaddq_f64(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
pub fn vaddq_p128(a: u128, b: u128) -> u128 {
    let a: uint8x16_t = unsafe { transmute(a) };
    let b: uint8x16_t = unsafe { transmute(b) };
    let r: uint8x16_t;
    unsafe { asm!("eor {r:v}.16b, {b:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, b = in(vreg) b, options(pure, nomem, nostack, preserves_flags)) };
    unsafe { transmute(r) }
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "eor {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vaddq_p16(a: poly16x8_t, b: poly16x8_t) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "eor {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vaddq_p64(a: poly64x2_t, b: poly64x2_t) -> poly64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "eor {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vaddq_p8(a: poly8x16_t, b: poly8x16_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "add {r:v}.8h, {b:v}.8h, {a:v}.8h"]
pub fn vaddq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "add {r:v}.4s, {b:v}.4s, {a:v}.4s"]
pub fn vaddq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "add {r:v}.2d, {b:v}.2d, {a:v}.2d"]
pub fn vaddq_s64(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "add {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vaddq_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "add {r:v}.8h, {b:v}.8h, {a:v}.8h"]
pub fn vaddq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "add {r:v}.4s, {b:v}.4s, {a:v}.4s"]
pub fn vaddq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "add {r:v}.2d, {b:v}.2d, {a:v}.2d"]
pub fn vaddq_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "add {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vaddq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "faddp {r:s}, {a:v}.2s"]
pub fn vaddv_f32(a: float32x2_t) -> f32;

#[target_feature(enable = "neon")]
pub fn vaddv_s16(a: int16x4_t) -> i16 {
    let r0: u32;
    unsafe { asm!("addv {v0:h}, {v0:v}.4h", "smov {x0:w}, {v0:v}.h[0]", v0 = inlateout(vreg_low16) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[target_feature(enable = "neon")]
pub fn vaddv_s32(a: int32x2_t) -> i32 {
    let r0: i32;
    unsafe { asm!("addp {v0:v}.2s, {v0:v}.2s, {v0:v}.2s", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vaddv_s8(a: int8x8_t) -> i8 {
    let r0: u32;
    unsafe { asm!("addv {v0:b}, {v0:v}.8b", "smov {x0:w}, {v0:v}.b[0]", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i8
}

#[target_feature(enable = "neon")]
pub fn vaddv_u16(a: uint16x4_t) -> u16 {
    let r0: u32;
    unsafe { asm!("addv {v0:h}, {v0:v}.4h", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u16
}

#[target_feature(enable = "neon")]
pub fn vaddv_u32(a: uint32x2_t) -> u32 {
    let r0: u32;
    unsafe { asm!("addp {v0:v}.2s, {v0:v}.2s, {v0:v}.2s", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vaddv_u8(a: uint8x8_t) -> u8 {
    let r0: u32;
    unsafe { asm!("addv {v0:b}, {v0:v}.8b", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u8
}

#[target_feature(enable = "neon")]
pub fn vaddvq_f32(a: float32x4_t) -> f32 {
    let r0: f32;
    unsafe { asm!("faddp v0.4s, v0.4s, v0.4s", "faddp s0, v0.2s", in("v0") a, lateout("v0") r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "faddp {r:d}, {a:v}.2d"]
pub fn vaddvq_f64(a: float64x2_t) -> f64;

#[target_feature(enable = "neon")]
pub fn vaddvq_s16(a: int16x8_t) -> i16 {
    let r0: u32;
    unsafe { asm!("addv {v0:h}, {v0:v}.8h", "smov {x0:w}, {v0:v}.h[0]", v0 = inlateout(vreg_low16) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[target_feature(enable = "neon")]
pub fn vaddvq_s32(a: int32x4_t) -> i32 {
    let r0: i32;
    unsafe { asm!("addv {v0:s}, {v0:v}.4s", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vaddvq_s64(a: int64x2_t) -> i64 {
    let r0: i64;
    unsafe { asm!("addp {v0:d}, {v0:v}.2d", "fmov {x0:x}, {v0:d}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vaddvq_s8(a: int8x16_t) -> i8 {
    let r0: u32;
    unsafe { asm!("addv {v0:b}, {v0:v}.16b", "smov {x0:w}, {v0:v}.b[0]", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i8
}

#[target_feature(enable = "neon")]
pub fn vaddvq_u16(a: uint16x8_t) -> u16 {
    let r0: u32;
    unsafe { asm!("addv {v0:h}, {v0:v}.8h", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u16
}

#[target_feature(enable = "neon")]
pub fn vaddvq_u32(a: uint32x4_t) -> u32 {
    let r0: u32;
    unsafe { asm!("addv {v0:s}, {v0:v}.4s", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vaddvq_u64(a: uint64x2_t) -> u64 {
    let r0: u64;
    unsafe { asm!("addp {v0:d}, {v0:v}.2d", "fmov {x0:x}, {v0:d}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vaddvq_u8(a: uint8x16_t) -> u8 {
    let r0: u32;
    unsafe { asm!("addv {v0:b}, {v0:v}.16b", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u8
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "saddw2 {r:v}.4s, {a:v}.4s, {b:v}.8h"]
pub fn vaddw_high_s16(a: int32x4_t, b: int16x8_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "saddw2 {r:v}.2d, {a:v}.2d, {b:v}.4s"]
pub fn vaddw_high_s32(a: int64x2_t, b: int32x4_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "saddw2 {r:v}.8h, {a:v}.8h, {b:v}.16b"]
pub fn vaddw_high_s8(a: int16x8_t, b: int8x16_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uaddw2 {r:v}.4s, {a:v}.4s, {b:v}.8h"]
pub fn vaddw_high_u16(a: uint32x4_t, b: uint16x8_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uaddw2 {r:v}.2d, {a:v}.2d, {b:v}.4s"]
pub fn vaddw_high_u32(a: uint64x2_t, b: uint32x4_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uaddw2 {r:v}.8h, {a:v}.8h, {b:v}.16b"]
pub fn vaddw_high_u8(a: uint16x8_t, b: uint8x16_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "saddw {r:v}.4s, {a:v}.4s, {b:v}.4h"]
pub fn vaddw_s16(a: int32x4_t, b: int16x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "saddw {r:v}.2d, {a:v}.2d, {b:v}.2s"]
pub fn vaddw_s32(a: int64x2_t, b: int32x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "saddw {r:v}.8h, {a:v}.8h, {b:v}.8b"]
pub fn vaddw_s8(a: int16x8_t, b: int8x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uaddw {r:v}.4s, {a:v}.4s, {b:v}.4h"]
pub fn vaddw_u16(a: uint32x4_t, b: uint16x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uaddw {r:v}.2d, {a:v}.2d, {b:v}.2s"]
pub fn vaddw_u32(a: uint64x2_t, b: uint32x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uaddw {r:v}.8h, {a:v}.8h, {b:v}.8b"]
pub fn vaddw_u8(a: uint16x8_t, b: uint8x8_t) -> uint16x8_t;

#[target_feature(enable = "aes")]
#[rustc_intrinsic = "aesd {data:v}.16b, {key:v}.16b"]
pub fn vaesdq_u8(data: uint8x16_t, key: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "aes")]
#[rustc_intrinsic = "aese {data:v}.16b, {key:v}.16b"]
pub fn vaeseq_u8(data: uint8x16_t, key: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "aes")]
#[rustc_intrinsic = "aesimc {r:v}.16b, {data:v}.16b"]
pub fn vaesimcq_u8(data: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "aes")]
#[rustc_intrinsic = "aesmc {r:v}.16b, {data:v}.16b"]
pub fn vaesmcq_u8(data: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "and {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vand_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "and {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vand_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "and {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vand_s64(a: int64x1_t, b: int64x1_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "and {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vand_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "and {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vand_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "and {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vand_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "and {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vand_u64(a: uint64x1_t, b: uint64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "and {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vand_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "and {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vandq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "and {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vandq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "and {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vandq_s64(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "and {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vandq_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "and {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vandq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "and {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vandq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "and {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vandq_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "and {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vandq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon,sha3")]
#[rustc_intrinsic = "bcax {r:v}.16b, {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn vbcaxq_s16(a: int16x8_t, b: int16x8_t, c: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon,sha3")]
#[rustc_intrinsic = "bcax {r:v}.16b, {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn vbcaxq_s32(a: int32x4_t, b: int32x4_t, c: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon,sha3")]
#[rustc_intrinsic = "bcax {r:v}.16b, {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn vbcaxq_s64(a: int64x2_t, b: int64x2_t, c: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon,sha3")]
#[rustc_intrinsic = "bcax {r:v}.16b, {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn vbcaxq_s8(a: int8x16_t, b: int8x16_t, c: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon,sha3")]
#[rustc_intrinsic = "bcax {r:v}.16b, {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn vbcaxq_u16(a: uint16x8_t, b: uint16x8_t, c: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon,sha3")]
#[rustc_intrinsic = "bcax {r:v}.16b, {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn vbcaxq_u32(a: uint32x4_t, b: uint32x4_t, c: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon,sha3")]
#[rustc_intrinsic = "bcax {r:v}.16b, {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn vbcaxq_u64(a: uint64x2_t, b: uint64x2_t, c: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon,sha3")]
#[rustc_intrinsic = "bcax {r:v}.16b, {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn vbcaxq_u8(a: uint8x16_t, b: uint8x16_t, c: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bic {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vbic_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bic {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vbic_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bic {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vbic_s64(a: int64x1_t, b: int64x1_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bic {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vbic_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bic {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vbic_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bic {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vbic_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bic {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vbic_u64(a: uint64x1_t, b: uint64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bic {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vbic_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bic {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vbicq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bic {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vbicq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bic {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vbicq_s64(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bic {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vbicq_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bic {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vbicq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bic {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vbicq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bic {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vbicq_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bic {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vbicq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "bsl {a:v}.8b, {b:v}.8b, {c:v}.8b"]
pub fn vbsl_f16(a: uint16x4_t, b: float16x4_t, c: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.8b, {b:v}.8b, {c:v}.8b"]
pub fn vbsl_f32(a: uint32x2_t, b: float32x2_t, c: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.8b, {b:v}.8b, {c:v}.8b"]
pub fn vbsl_f64(a: uint64x1_t, b: float64x1_t, c: float64x1_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.8b, {b:v}.8b, {c:v}.8b"]
pub fn vbsl_p16(a: uint16x4_t, b: poly16x4_t, c: poly16x4_t) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.8b, {b:v}.8b, {c:v}.8b"]
pub fn vbsl_p64(a: poly64x1_t, b: poly64x1_t, c: poly64x1_t) -> poly64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.8b, {b:v}.8b, {c:v}.8b"]
pub fn vbsl_p8(a: uint8x8_t, b: poly8x8_t, c: poly8x8_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.8b, {b:v}.8b, {c:v}.8b"]
pub fn vbsl_s16(a: uint16x4_t, b: int16x4_t, c: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.8b, {b:v}.8b, {c:v}.8b"]
pub fn vbsl_s32(a: uint32x2_t, b: int32x2_t, c: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.8b, {b:v}.8b, {c:v}.8b"]
pub fn vbsl_s64(a: uint64x1_t, b: int64x1_t, c: int64x1_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.8b, {b:v}.8b, {c:v}.8b"]
pub fn vbsl_s8(a: uint8x8_t, b: int8x8_t, c: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.8b, {b:v}.8b, {c:v}.8b"]
pub fn vbsl_u16(a: uint16x4_t, b: uint16x4_t, c: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.8b, {b:v}.8b, {c:v}.8b"]
pub fn vbsl_u32(a: uint32x2_t, b: uint32x2_t, c: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.8b, {b:v}.8b, {c:v}.8b"]
pub fn vbsl_u64(a: uint64x1_t, b: uint64x1_t, c: uint64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.8b, {b:v}.8b, {c:v}.8b"]
pub fn vbsl_u8(a: uint8x8_t, b: uint8x8_t, c: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "bsl {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn vbslq_f16(a: uint16x8_t, b: float16x8_t, c: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn vbslq_f32(a: uint32x4_t, b: float32x4_t, c: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn vbslq_f64(a: uint64x2_t, b: float64x2_t, c: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn vbslq_p16(a: uint16x8_t, b: poly16x8_t, c: poly16x8_t) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn vbslq_p64(a: poly64x2_t, b: poly64x2_t, c: poly64x2_t) -> poly64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn vbslq_p8(a: uint8x16_t, b: poly8x16_t, c: poly8x16_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn vbslq_s16(a: uint16x8_t, b: int16x8_t, c: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn vbslq_s32(a: uint32x4_t, b: int32x4_t, c: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn vbslq_s64(a: uint64x2_t, b: int64x2_t, c: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn vbslq_s8(a: uint8x16_t, b: int8x16_t, c: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn vbslq_u16(a: uint16x8_t, b: uint16x8_t, c: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn vbslq_u32(a: uint32x4_t, b: uint32x4_t, c: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn vbslq_u64(a: uint64x2_t, b: uint64x2_t, c: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "bsl {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn vbslq_u8(a: uint8x16_t, b: uint8x16_t, c: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "facge {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vcage_f16(a: float16x4_t, b: float16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "facge {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vcage_f32(a: float32x2_t, b: float32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "facge {r:d}, {a:d}, {b:d}"]
pub fn vcage_f64(a: float64x1_t, b: float64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
pub fn vcaged_f64(a: f64, b: f64) -> u64 {
    let r0: u64;
    unsafe { asm!("facge {v0:d}, {v0:d}, {v1:d}", "fmov {x0:x}, {v0:d}", v0 = inlateout(vreg) a => _, v1 = inlateout(vreg) b => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "facge {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vcageq_f16(a: float16x8_t, b: float16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "facge {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vcageq_f32(a: float32x4_t, b: float32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "facge {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vcageq_f64(a: float64x2_t, b: float64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
pub fn vcages_f32(a: f32, b: f32) -> u32 {
    let r0: u32;
    unsafe { asm!("facge {v0:s}, {v0:s}, {v1:s}", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, v1 = inlateout(vreg) b => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "facgt {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vcagt_f16(a: float16x4_t, b: float16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "facgt {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vcagt_f32(a: float32x2_t, b: float32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "facgt {r:d}, {a:d}, {b:d}"]
pub fn vcagt_f64(a: float64x1_t, b: float64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
pub fn vcagtd_f64(a: f64, b: f64) -> u64 {
    let r0: u64;
    unsafe { asm!("facgt {v0:d}, {v0:d}, {v1:d}", "fmov {x0:x}, {v0:d}", v0 = inlateout(vreg) a => _, v1 = inlateout(vreg) b => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "facgt {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vcagtq_f16(a: float16x8_t, b: float16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "facgt {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vcagtq_f32(a: float32x4_t, b: float32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "facgt {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vcagtq_f64(a: float64x2_t, b: float64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
pub fn vcagts_f32(a: f32, b: f32) -> u32 {
    let r0: u32;
    unsafe { asm!("facgt {v0:s}, {v0:s}, {v1:s}", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, v1 = inlateout(vreg) b => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "facge {r:v}.4h, {b:v}.4h, {a:v}.4h"]
pub fn vcale_f16(a: float16x4_t, b: float16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "facge {r:v}.2s, {b:v}.2s, {a:v}.2s"]
pub fn vcale_f32(a: float32x2_t, b: float32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "facge {r:d}, {b:d}, {a:d}"]
pub fn vcale_f64(a: float64x1_t, b: float64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
pub fn vcaled_f64(a: f64, b: f64) -> u64 {
    let r0: u64;
    unsafe { asm!("facge {v0:d}, {v1:d}, {v0:d}", "fmov {x0:x}, {v0:d}", v0 = inlateout(vreg) a => _, v1 = inlateout(vreg) b => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "facge {r:v}.8h, {b:v}.8h, {a:v}.8h"]
pub fn vcaleq_f16(a: float16x8_t, b: float16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "facge {r:v}.4s, {b:v}.4s, {a:v}.4s"]
pub fn vcaleq_f32(a: float32x4_t, b: float32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "facge {r:v}.2d, {b:v}.2d, {a:v}.2d"]
pub fn vcaleq_f64(a: float64x2_t, b: float64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
pub fn vcales_f32(a: f32, b: f32) -> u32 {
    let r0: u32;
    unsafe { asm!("facge {v0:s}, {v1:s}, {v0:s}", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, v1 = inlateout(vreg) b => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "facgt {r:v}.4h, {b:v}.4h, {a:v}.4h"]
pub fn vcalt_f16(a: float16x4_t, b: float16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "facgt {r:v}.2s, {b:v}.2s, {a:v}.2s"]
pub fn vcalt_f32(a: float32x2_t, b: float32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "facgt {r:d}, {b:d}, {a:d}"]
pub fn vcalt_f64(a: float64x1_t, b: float64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
pub fn vcaltd_f64(a: f64, b: f64) -> u64 {
    let r0: u64;
    unsafe { asm!("facgt {v0:d}, {v1:d}, {v0:d}", "fmov {x0:x}, {v0:d}", v0 = inlateout(vreg) a => _, v1 = inlateout(vreg) b => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "facgt {r:v}.8h, {b:v}.8h, {a:v}.8h"]
pub fn vcaltq_f16(a: float16x8_t, b: float16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "facgt {r:v}.4s, {b:v}.4s, {a:v}.4s"]
pub fn vcaltq_f32(a: float32x4_t, b: float32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "facgt {r:v}.2d, {b:v}.2d, {a:v}.2d"]
pub fn vcaltq_f64(a: float64x2_t, b: float64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
pub fn vcalts_f32(a: f32, b: f32) -> u32 {
    let r0: u32;
    unsafe { asm!("facgt {v0:s}, {v1:s}, {v0:s}", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, v1 = inlateout(vreg) b => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcmeq {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vceq_f16(a: float16x4_t, b: float16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmeq {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vceq_f32(a: float32x2_t, b: float32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmeq {r:d}, {a:d}, {b:d}"]
pub fn vceq_f64(a: float64x1_t, b: float64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:d}, {a:d}, {b:d}"]
pub fn vceq_p64(a: poly64x1_t, b: poly64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vceq_p8(a: poly8x8_t, b: poly8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vceq_s16(a: int16x4_t, b: int16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vceq_s32(a: int32x2_t, b: int32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:d}, {a:d}, {b:d}"]
pub fn vceq_s64(a: int64x1_t, b: int64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vceq_s8(a: int8x8_t, b: int8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vceq_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vceq_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:d}, {a:d}, {b:d}"]
pub fn vceq_u64(a: uint64x1_t, b: uint64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vceq_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
pub fn vceqd_f64(a: f64, b: f64) -> u64 {
    let r0: u64;
    unsafe { asm!("fcmp {v0:d}, {v1:d}", "csetm {x0:x}, eq", v0 = inlateout(vreg) a => _, v1 = inlateout(vreg) b => _, x0 = lateout(reg) r0, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vceqd_s64(a: i64, b: i64) -> u64 {
    let r0: u64;
    unsafe { asm!("cmp {x0:x}, {x1:x}", "csetm {x0:x}, eq", x0 = inlateout(reg) a as u64 => r0, x1 = inlateout(reg) b => _, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vceqd_u64(a: u64, b: u64) -> u64 {
    let r0: u64;
    unsafe { asm!("cmp {x0:x}, {x1:x}", "csetm {x0:x}, eq", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcmeq {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vceqq_f16(a: float16x8_t, b: float16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmeq {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vceqq_f32(a: float32x4_t, b: float32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmeq {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vceqq_f64(a: float64x2_t, b: float64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vceqq_p64(a: poly64x2_t, b: poly64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vceqq_p8(a: poly8x16_t, b: poly8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vceqq_s16(a: int16x8_t, b: int16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vceqq_s32(a: int32x4_t, b: int32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vceqq_s64(a: int64x2_t, b: int64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vceqq_s8(a: int8x16_t, b: int8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vceqq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vceqq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vceqq_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vceqq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
pub fn vceqs_f32(a: f32, b: f32) -> u32 {
    let r0: u32;
    unsafe { asm!("fcmp {v0:s}, {v1:s}", "csetm {x0:w}, eq", v0 = inlateout(vreg) a => _, v1 = inlateout(vreg) b => _, x0 = lateout(reg) r0, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcmeq {r:v}.4h, {a:v}.4h, #0.0"]
pub fn vceqz_f16(a: float16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmeq {r:v}.2s, {a:v}.2s, #0.0"]
pub fn vceqz_f32(a: float32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmeq {r:d}, {a:d}, #0.0"]
pub fn vceqz_f64(a: float64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:d}, {a:d}, #0"]
pub fn vceqz_p64(a: poly64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.8b, {a:v}.8b, #0"]
pub fn vceqz_p8(a: poly8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.4h, {a:v}.4h, #0"]
pub fn vceqz_s16(a: int16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.2s, {a:v}.2s, #0"]
pub fn vceqz_s32(a: int32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:d}, {a:d}, #0"]
pub fn vceqz_s64(a: int64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.8b, {a:v}.8b, #0"]
pub fn vceqz_s8(a: int8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.4h, {a:v}.4h, #0"]
pub fn vceqz_u16(a: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.2s, {a:v}.2s, #0"]
pub fn vceqz_u32(a: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:d}, {a:d}, #0"]
pub fn vceqz_u64(a: uint64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.8b, {a:v}.8b, #0"]
pub fn vceqz_u8(a: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
pub fn vceqzd_f64(a: f64) -> u64 {
    let r0: u64;
    unsafe { asm!("fcmp {v0:d}, #0.0", "csetm {x0:x}, eq", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vceqzd_s64(a: i64) -> u64 {
    let r0: u64;
    unsafe { asm!("cmp {x0:x}, #0", "csetm {x0:x}, eq", x0 = inlateout(reg) a as u64 => r0, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vceqzd_u64(a: u64) -> u64 {
    let r0: u64;
    unsafe { asm!("cmp {x0:x}, #0", "csetm {x0:x}, eq", x0 = inlateout(reg) a => r0, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcmeq {r:v}.8h, {a:v}.8h, #0.0"]
pub fn vceqzq_f16(a: float16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmeq {r:v}.4s, {a:v}.4s, #0.0"]
pub fn vceqzq_f32(a: float32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmeq {r:v}.2d, {a:v}.2d, #0.0"]
pub fn vceqzq_f64(a: float64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.2d, {a:v}.2d, #0"]
pub fn vceqzq_p64(a: poly64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.16b, {a:v}.16b, #0"]
pub fn vceqzq_p8(a: poly8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.8h, {a:v}.8h, #0"]
pub fn vceqzq_s16(a: int16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.4s, {a:v}.4s, #0"]
pub fn vceqzq_s32(a: int32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.2d, {a:v}.2d, #0"]
pub fn vceqzq_s64(a: int64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.16b, {a:v}.16b, #0"]
pub fn vceqzq_s8(a: int8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.8h, {a:v}.8h, #0"]
pub fn vceqzq_u16(a: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.4s, {a:v}.4s, #0"]
pub fn vceqzq_u32(a: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.2d, {a:v}.2d, #0"]
pub fn vceqzq_u64(a: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmeq {r:v}.16b, {a:v}.16b, #0"]
pub fn vceqzq_u8(a: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
pub fn vceqzs_f32(a: f32) -> u32 {
    let r0: u32;
    unsafe { asm!("fcmp {v0:s}, #0.0", "csetm {x0:w}, eq", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcmge {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vcge_f16(a: float16x4_t, b: float16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmge {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vcge_f32(a: float32x2_t, b: float32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmge {r:d}, {a:d}, {b:d}"]
pub fn vcge_f64(a: float64x1_t, b: float64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmge {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vcge_s16(a: int16x4_t, b: int16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmge {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vcge_s32(a: int32x2_t, b: int32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmge {r:d}, {a:d}, {b:d}"]
pub fn vcge_s64(a: int64x1_t, b: int64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmge {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vcge_s8(a: int8x8_t, b: int8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhs {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vcge_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhs {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vcge_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhs {r:d}, {a:d}, {b:d}"]
pub fn vcge_u64(a: uint64x1_t, b: uint64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhs {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vcge_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
pub fn vcged_f64(a: f64, b: f64) -> u64 {
    let r0: u64;
    unsafe { asm!("fcmp {v0:d}, {v1:d}", "csetm {x0:x}, ge", v0 = inlateout(vreg) a => _, v1 = inlateout(vreg) b => _, x0 = lateout(reg) r0, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vcged_s64(a: i64, b: i64) -> u64 {
    let r0: u64;
    unsafe { asm!("cmp {x0:x}, {x1:x}", "csetm {x0:x}, ge", x0 = inlateout(reg) a as u64 => r0, x1 = inlateout(reg) b => _, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vcged_u64(a: u64, b: u64) -> u64 {
    let r0: u64;
    unsafe { asm!("cmp {x0:x}, {x1:x}", "csetm {x0:x}, hs", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcmge {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vcgeq_f16(a: float16x8_t, b: float16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmge {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vcgeq_f32(a: float32x4_t, b: float32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmge {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vcgeq_f64(a: float64x2_t, b: float64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmge {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vcgeq_s16(a: int16x8_t, b: int16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmge {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vcgeq_s32(a: int32x4_t, b: int32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmge {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vcgeq_s64(a: int64x2_t, b: int64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmge {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vcgeq_s8(a: int8x16_t, b: int8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhs {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vcgeq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhs {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vcgeq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhs {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vcgeq_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhs {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vcgeq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
pub fn vcges_f32(a: f32, b: f32) -> u32 {
    let r0: u32;
    unsafe { asm!("fcmp {v0:s}, {v1:s}", "csetm {x0:w}, ge", v0 = inlateout(vreg) a => _, v1 = inlateout(vreg) b => _, x0 = lateout(reg) r0, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcmge {r:v}.4h, {a:v}.4h, #0.0"]
pub fn vcgez_f16(a: float16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmge {r:v}.2s, {a:v}.2s, #0.0"]
pub fn vcgez_f32(a: float32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmge {r:d}, {a:d}, #0.0"]
pub fn vcgez_f64(a: float64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmge {r:v}.4h, {a:v}.4h, #0"]
pub fn vcgez_s16(a: int16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmge {r:v}.2s, {a:v}.2s, #0"]
pub fn vcgez_s32(a: int32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmge {r:d}, {a:d}, #0"]
pub fn vcgez_s64(a: int64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmge {r:v}.8b, {a:v}.8b, #0"]
pub fn vcgez_s8(a: int8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
pub fn vcgezd_f64(a: f64) -> u64 {
    let r0: u64;
    unsafe { asm!("fcmp {v0:d}, #0.0", "csetm {x0:x}, ge", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vcgezd_s64(a: i64) -> u64 {
    let r0: u64;
    unsafe { asm!("mvn {x8:x}, {x0:x}", "asr {x0:x}, {x8:x}, #63", x0 = inlateout(reg) a as u64 => r0, x8 = out(reg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcmge {r:v}.8h, {a:v}.8h, #0.0"]
pub fn vcgezq_f16(a: float16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmge {r:v}.4s, {a:v}.4s, #0.0"]
pub fn vcgezq_f32(a: float32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmge {r:v}.2d, {a:v}.2d, #0.0"]
pub fn vcgezq_f64(a: float64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmge {r:v}.8h, {a:v}.8h, #0"]
pub fn vcgezq_s16(a: int16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmge {r:v}.4s, {a:v}.4s, #0"]
pub fn vcgezq_s32(a: int32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmge {r:v}.2d, {a:v}.2d, #0"]
pub fn vcgezq_s64(a: int64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmge {r:v}.16b, {a:v}.16b, #0"]
pub fn vcgezq_s8(a: int8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
pub fn vcgezs_f32(a: f32) -> u32 {
    let r0: u32;
    unsafe { asm!("fcmp {v0:s}, #0.0", "csetm {x0:w}, ge", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcmgt {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vcgt_f16(a: float16x4_t, b: float16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmgt {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vcgt_f32(a: float32x2_t, b: float32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmgt {r:d}, {a:d}, {b:d}"]
pub fn vcgt_f64(a: float64x1_t, b: float64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmgt {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vcgt_s16(a: int16x4_t, b: int16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmgt {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vcgt_s32(a: int32x2_t, b: int32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmgt {r:d}, {a:d}, {b:d}"]
pub fn vcgt_s64(a: int64x1_t, b: int64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmgt {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vcgt_s8(a: int8x8_t, b: int8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhi {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vcgt_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhi {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vcgt_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhi {r:d}, {a:d}, {b:d}"]
pub fn vcgt_u64(a: uint64x1_t, b: uint64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhi {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vcgt_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
pub fn vcgtd_f64(a: f64, b: f64) -> u64 {
    let r0: u64;
    unsafe { asm!("fcmp {v0:d}, {v1:d}", "csetm {x0:x}, gt", v0 = inlateout(vreg) a => _, v1 = inlateout(vreg) b => _, x0 = lateout(reg) r0, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vcgtd_s64(a: i64, b: i64) -> u64 {
    let r0: u64;
    unsafe { asm!("cmp {x0:x}, {x1:x}", "csetm {x0:x}, gt", x0 = inlateout(reg) a as u64 => r0, x1 = inlateout(reg) b => _, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vcgtd_u64(a: u64, b: u64) -> u64 {
    let r0: u64;
    unsafe { asm!("cmp {x0:x}, {x1:x}", "csetm {x0:x}, hi", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcmgt {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vcgtq_f16(a: float16x8_t, b: float16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmgt {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vcgtq_f32(a: float32x4_t, b: float32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmgt {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vcgtq_f64(a: float64x2_t, b: float64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmgt {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vcgtq_s16(a: int16x8_t, b: int16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmgt {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vcgtq_s32(a: int32x4_t, b: int32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmgt {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vcgtq_s64(a: int64x2_t, b: int64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmgt {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vcgtq_s8(a: int8x16_t, b: int8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhi {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vcgtq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhi {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vcgtq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhi {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vcgtq_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhi {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vcgtq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
pub fn vcgts_f32(a: f32, b: f32) -> u32 {
    let r0: u32;
    unsafe { asm!("fcmp {v0:s}, {v1:s}", "csetm {x0:w}, gt", v0 = inlateout(vreg) a => _, v1 = inlateout(vreg) b => _, x0 = lateout(reg) r0, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcmgt {r:v}.4h, {a:v}.4h, #0.0"]
pub fn vcgtz_f16(a: float16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmgt {r:v}.2s, {a:v}.2s, #0.0"]
pub fn vcgtz_f32(a: float32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmgt {r:d}, {a:d}, #0.0"]
pub fn vcgtz_f64(a: float64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmgt {r:v}.4h, {a:v}.4h, #0"]
pub fn vcgtz_s16(a: int16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmgt {r:v}.2s, {a:v}.2s, #0"]
pub fn vcgtz_s32(a: int32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmgt {r:d}, {a:d}, #0"]
pub fn vcgtz_s64(a: int64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmgt {r:v}.8b, {a:v}.8b, #0"]
pub fn vcgtz_s8(a: int8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
pub fn vcgtzd_f64(a: f64) -> u64 {
    let r0: u64;
    unsafe { asm!("fcmp {v0:d}, #0.0", "csetm {x0:x}, gt", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vcgtzd_s64(a: i64) -> u64 {
    let r0: u64;
    unsafe { asm!("cmp {x0:x}, #0", "csetm {x0:x}, gt", x0 = inlateout(reg) a as u64 => r0, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcmgt {r:v}.8h, {a:v}.8h, #0.0"]
pub fn vcgtzq_f16(a: float16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmgt {r:v}.4s, {a:v}.4s, #0.0"]
pub fn vcgtzq_f32(a: float32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmgt {r:v}.2d, {a:v}.2d, #0.0"]
pub fn vcgtzq_f64(a: float64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmgt {r:v}.8h, {a:v}.8h, #0"]
pub fn vcgtzq_s16(a: int16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmgt {r:v}.4s, {a:v}.4s, #0"]
pub fn vcgtzq_s32(a: int32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmgt {r:v}.2d, {a:v}.2d, #0"]
pub fn vcgtzq_s64(a: int64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmgt {r:v}.16b, {a:v}.16b, #0"]
pub fn vcgtzq_s8(a: int8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
pub fn vcgtzs_f32(a: f32) -> u32 {
    let r0: u32;
    unsafe { asm!("fcmp {v0:s}, #0.0", "csetm {x0:w}, gt", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcmge {r:v}.4h, {b:v}.4h, {a:v}.4h"]
pub fn vcle_f16(a: float16x4_t, b: float16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmge {r:v}.2s, {b:v}.2s, {a:v}.2s"]
pub fn vcle_f32(a: float32x2_t, b: float32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmge {r:d}, {b:d}, {a:d}"]
pub fn vcle_f64(a: float64x1_t, b: float64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmge {r:v}.4h, {b:v}.4h, {a:v}.4h"]
pub fn vcle_s16(a: int16x4_t, b: int16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmge {r:v}.2s, {b:v}.2s, {a:v}.2s"]
pub fn vcle_s32(a: int32x2_t, b: int32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmge {r:d}, {b:d}, {a:d}"]
pub fn vcle_s64(a: int64x1_t, b: int64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmge {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vcle_s8(a: int8x8_t, b: int8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhs {r:v}.4h, {b:v}.4h, {a:v}.4h"]
pub fn vcle_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhs {r:v}.2s, {b:v}.2s, {a:v}.2s"]
pub fn vcle_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhs {r:d}, {b:d}, {a:d}"]
pub fn vcle_u64(a: uint64x1_t, b: uint64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhs {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vcle_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
pub fn vcled_f64(a: f64, b: f64) -> u64 {
    let r0: u64;
    unsafe { asm!("fcmp {v0:d}, {v1:d}", "csetm {x0:x}, ls", v0 = inlateout(vreg) a => _, v1 = inlateout(vreg) b => _, x0 = lateout(reg) r0, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vcled_s64(a: i64, b: i64) -> u64 {
    let r0: u64;
    unsafe { asm!("cmp {x0:x}, {x1:x}", "csetm {x0:x}, le", x0 = inlateout(reg) a as u64 => r0, x1 = inlateout(reg) b => _, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vcled_u64(a: u64, b: u64) -> u64 {
    let r0: u64;
    unsafe { asm!("cmp {x0:x}, {x1:x}", "csetm {x0:x}, ls", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcmge {r:v}.8h, {b:v}.8h, {a:v}.8h"]
pub fn vcleq_f16(a: float16x8_t, b: float16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmge {r:v}.4s, {b:v}.4s, {a:v}.4s"]
pub fn vcleq_f32(a: float32x4_t, b: float32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmge {r:v}.2d, {b:v}.2d, {a:v}.2d"]
pub fn vcleq_f64(a: float64x2_t, b: float64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmge {r:v}.8h, {b:v}.8h, {a:v}.8h"]
pub fn vcleq_s16(a: int16x8_t, b: int16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmge {r:v}.4s, {b:v}.4s, {a:v}.4s"]
pub fn vcleq_s32(a: int32x4_t, b: int32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmge {r:v}.2d, {b:v}.2d, {a:v}.2d"]
pub fn vcleq_s64(a: int64x2_t, b: int64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmge {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vcleq_s8(a: int8x16_t, b: int8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhs {r:v}.8h, {b:v}.8h, {a:v}.8h"]
pub fn vcleq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhs {r:v}.4s, {b:v}.4s, {a:v}.4s"]
pub fn vcleq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhs {r:v}.2d, {b:v}.2d, {a:v}.2d"]
pub fn vcleq_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhs {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vcleq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
pub fn vcles_f32(a: f32, b: f32) -> u32 {
    let r0: u32;
    unsafe { asm!("fcmp {v0:s}, {v1:s}", "csetm {x0:w}, ls", v0 = inlateout(vreg) a => _, v1 = inlateout(vreg) b => _, x0 = lateout(reg) r0, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcmle {r:v}.4h, {a:v}.4h, #0.0"]
pub fn vclez_f16(a: float16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmle {r:v}.2s, {a:v}.2s, #0.0"]
pub fn vclez_f32(a: float32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmle {r:d}, {a:d}, #0.0"]
pub fn vclez_f64(a: float64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmle {r:v}.4h, {a:v}.4h, #0"]
pub fn vclez_s16(a: int16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmle {r:v}.2s, {a:v}.2s, #0"]
pub fn vclez_s32(a: int32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmle {r:d}, {a:d}, #0"]
pub fn vclez_s64(a: int64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmle {r:v}.8b, {a:v}.8b, #0"]
pub fn vclez_s8(a: int8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
pub fn vclezd_f64(a: f64) -> u64 {
    let r0: u64;
    unsafe { asm!("fcmp {v0:d}, #0.0", "csetm {x0:x}, ls", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vclezd_s64(a: i64) -> u64 {
    let r0: u64;
    unsafe { asm!("cmp {x0:x}, #1", "csetm {x0:x}, lt", x0 = inlateout(reg) a as u64 => r0, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcmle {r:v}.8h, {a:v}.8h, #0.0"]
pub fn vclezq_f16(a: float16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmle {r:v}.4s, {a:v}.4s, #0.0"]
pub fn vclezq_f32(a: float32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmle {r:v}.2d, {a:v}.2d, #0.0"]
pub fn vclezq_f64(a: float64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmle {r:v}.8h, {a:v}.8h, #0"]
pub fn vclezq_s16(a: int16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmle {r:v}.4s, {a:v}.4s, #0"]
pub fn vclezq_s32(a: int32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmle {r:v}.2d, {a:v}.2d, #0"]
pub fn vclezq_s64(a: int64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmle {r:v}.16b, {a:v}.16b, #0"]
pub fn vclezq_s8(a: int8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
pub fn vclezs_f32(a: f32) -> u32 {
    let r0: u32;
    unsafe { asm!("fcmp {v0:s}, #0.0", "csetm {x0:w}, ls", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cls {r:v}.4h, {a:v}.4h"]
pub fn vcls_s16(a: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cls {r:v}.2s, {a:v}.2s"]
pub fn vcls_s32(a: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cls {r:v}.8b, {a:v}.8b"]
pub fn vcls_s8(a: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cls {r:v}.4h, {a:v}.4h"]
pub fn vcls_u16(a: uint16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cls {r:v}.2s, {a:v}.2s"]
pub fn vcls_u32(a: uint32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cls {r:v}.8b, {a:v}.8b"]
pub fn vcls_u8(a: uint8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cls {r:v}.8h, {a:v}.8h"]
pub fn vclsq_s16(a: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cls {r:v}.4s, {a:v}.4s"]
pub fn vclsq_s32(a: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cls {r:v}.16b, {a:v}.16b"]
pub fn vclsq_s8(a: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cls {r:v}.8h, {a:v}.8h"]
pub fn vclsq_u16(a: uint16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cls {r:v}.4s, {a:v}.4s"]
pub fn vclsq_u32(a: uint32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cls {r:v}.16b, {a:v}.16b"]
pub fn vclsq_u8(a: uint8x16_t) -> int8x16_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcmgt {r:v}.4h, {b:v}.4h, {a:v}.4h"]
pub fn vclt_f16(a: float16x4_t, b: float16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmgt {r:v}.2s, {b:v}.2s, {a:v}.2s"]
pub fn vclt_f32(a: float32x2_t, b: float32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmgt {r:d}, {b:d}, {a:d}"]
pub fn vclt_f64(a: float64x1_t, b: float64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmgt {r:v}.4h, {b:v}.4h, {a:v}.4h"]
pub fn vclt_s16(a: int16x4_t, b: int16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmgt {r:v}.2s, {b:v}.2s, {a:v}.2s"]
pub fn vclt_s32(a: int32x2_t, b: int32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmgt {r:d}, {b:d}, {a:d}"]
pub fn vclt_s64(a: int64x1_t, b: int64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmgt {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vclt_s8(a: int8x8_t, b: int8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhi {r:v}.4h, {b:v}.4h, {a:v}.4h"]
pub fn vclt_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhi {r:v}.2s, {b:v}.2s, {a:v}.2s"]
pub fn vclt_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhi {r:d}, {b:d}, {a:d}"]
pub fn vclt_u64(a: uint64x1_t, b: uint64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhi {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vclt_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
pub fn vcltd_f64(a: f64, b: f64) -> u64 {
    let r0: u64;
    unsafe { asm!("fcmp {v0:d}, {v1:d}", "csetm {x0:x}, mi", v0 = inlateout(vreg) a => _, v1 = inlateout(vreg) b => _, x0 = lateout(reg) r0, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vcltd_s64(a: i64, b: i64) -> u64 {
    let r0: u64;
    unsafe { asm!("cmp {x0:x}, {x1:x}", "csetm {x0:x}, lt", x0 = inlateout(reg) a as u64 => r0, x1 = inlateout(reg) b => _, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vcltd_u64(a: u64, b: u64) -> u64 {
    let r0: u64;
    unsafe { asm!("cmp {x0:x}, {x1:x}", "csetm {x0:x}, lo", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcmgt {r:v}.8h, {b:v}.8h, {a:v}.8h"]
pub fn vcltq_f16(a: float16x8_t, b: float16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmgt {r:v}.4s, {b:v}.4s, {a:v}.4s"]
pub fn vcltq_f32(a: float32x4_t, b: float32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmgt {r:v}.2d, {b:v}.2d, {a:v}.2d"]
pub fn vcltq_f64(a: float64x2_t, b: float64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmgt {r:v}.8h, {b:v}.8h, {a:v}.8h"]
pub fn vcltq_s16(a: int16x8_t, b: int16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmgt {r:v}.4s, {b:v}.4s, {a:v}.4s"]
pub fn vcltq_s32(a: int32x4_t, b: int32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmgt {r:v}.2d, {b:v}.2d, {a:v}.2d"]
pub fn vcltq_s64(a: int64x2_t, b: int64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmgt {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vcltq_s8(a: int8x16_t, b: int8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhi {r:v}.8h, {b:v}.8h, {a:v}.8h"]
pub fn vcltq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhi {r:v}.4s, {b:v}.4s, {a:v}.4s"]
pub fn vcltq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhi {r:v}.2d, {b:v}.2d, {a:v}.2d"]
pub fn vcltq_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmhi {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vcltq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
pub fn vclts_f32(a: f32, b: f32) -> u32 {
    let r0: u32;
    unsafe { asm!("fcmp {v0:s}, {v1:s}", "csetm {x0:w}, mi", v0 = inlateout(vreg) a => _, v1 = inlateout(vreg) b => _, x0 = lateout(reg) r0, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcmlt {r:v}.4h, {a:v}.4h, #0.0"]
pub fn vcltz_f16(a: float16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmlt {r:v}.2s, {a:v}.2s, #0.0"]
pub fn vcltz_f32(a: float32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmlt {r:d}, {a:d}, #0.0"]
pub fn vcltz_f64(a: float64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmlt {r:v}.4h, {a:v}.4h, #0"]
pub fn vcltz_s16(a: int16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmlt {r:v}.2s, {a:v}.2s, #0"]
pub fn vcltz_s32(a: int32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmlt {r:d}, {a:d}, #0"]
pub fn vcltz_s64(a: int64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmlt {r:v}.8b, {a:v}.8b, #0"]
pub fn vcltz_s8(a: int8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
pub fn vcltzd_f64(a: f64) -> u64 {
    let r0: u64;
    unsafe { asm!("fcmp {v0:d}, #0.0", "csetm {x0:x}, mi", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "asr {r:x}, {a:x}, #63"]
pub fn vcltzd_s64(a: i64) -> u64;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcmlt {r:v}.8h, {a:v}.8h, #0.0"]
pub fn vcltzq_f16(a: float16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmlt {r:v}.4s, {a:v}.4s, #0.0"]
pub fn vcltzq_f32(a: float32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcmlt {r:v}.2d, {a:v}.2d, #0.0"]
pub fn vcltzq_f64(a: float64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmlt {r:v}.8h, {a:v}.8h, #0"]
pub fn vcltzq_s16(a: int16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmlt {r:v}.4s, {a:v}.4s, #0"]
pub fn vcltzq_s32(a: int32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmlt {r:v}.2d, {a:v}.2d, #0"]
pub fn vcltzq_s64(a: int64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmlt {r:v}.16b, {a:v}.16b, #0"]
pub fn vcltzq_s8(a: int8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
pub fn vcltzs_f32(a: f32) -> u32 {
    let r0: u32;
    unsafe { asm!("fcmp {v0:s}, #0.0", "csetm {x0:w}, mi", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "clz {r:v}.4h, {a:v}.4h"]
pub fn vclz_s16(a: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "clz {r:v}.2s, {a:v}.2s"]
pub fn vclz_s32(a: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "clz {r:v}.8b, {a:v}.8b"]
pub fn vclz_s8(a: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "clz {r:v}.4h, {a:v}.4h"]
pub fn vclz_u16(a: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "clz {r:v}.2s, {a:v}.2s"]
pub fn vclz_u32(a: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "clz {r:v}.8b, {a:v}.8b"]
pub fn vclz_u8(a: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "clz {r:v}.8h, {a:v}.8h"]
pub fn vclzq_s16(a: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "clz {r:v}.4s, {a:v}.4s"]
pub fn vclzq_s32(a: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "clz {r:v}.16b, {a:v}.16b"]
pub fn vclzq_s8(a: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "clz {r:v}.8h, {a:v}.8h"]
pub fn vclzq_u16(a: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "clz {r:v}.4s, {a:v}.4s"]
pub fn vclzq_u32(a: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "clz {r:v}.16b, {a:v}.16b"]
pub fn vclzq_u8(a: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cnt {r:v}.8b, {a:v}.8b"]
pub fn vcnt_p8(a: poly8x8_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cnt {r:v}.8b, {a:v}.8b"]
pub fn vcnt_s8(a: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cnt {r:v}.8b, {a:v}.8b"]
pub fn vcnt_u8(a: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cnt {r:v}.16b, {a:v}.16b"]
pub fn vcntq_p8(a: poly8x16_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cnt {r:v}.16b, {a:v}.16b"]
pub fn vcntq_s8(a: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cnt {r:v}.16b, {a:v}.16b"]
pub fn vcntq_u8(a: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.d[1], {b:v}.d[0]"]
pub fn vcombine_f16(a: float16x4_t, b: float16x4_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.d[1], {b:v}.d[0]"]
pub fn vcombine_f32(a: float32x2_t, b: float32x2_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.d[1], {b:v}.d[0]"]
pub fn vcombine_f64(a: float64x1_t, b: float64x1_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.d[1], {b:v}.d[0]"]
pub fn vcombine_p16(a: poly16x4_t, b: poly16x4_t) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.d[1], {b:v}.d[0]"]
pub fn vcombine_p64(a: poly64x1_t, b: poly64x1_t) -> poly64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.d[1], {b:v}.d[0]"]
pub fn vcombine_p8(a: poly8x8_t, b: poly8x8_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.d[1], {b:v}.d[0]"]
pub fn vcombine_s16(a: int16x4_t, b: int16x4_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.d[1], {b:v}.d[0]"]
pub fn vcombine_s32(a: int32x2_t, b: int32x2_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.d[1], {b:v}.d[0]"]
pub fn vcombine_s64(a: int64x1_t, b: int64x1_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.d[1], {b:v}.d[0]"]
pub fn vcombine_s8(a: int8x8_t, b: int8x8_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.d[1], {b:v}.d[0]"]
pub fn vcombine_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.d[1], {b:v}.d[0]"]
pub fn vcombine_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.d[1], {b:v}.d[0]"]
pub fn vcombine_u64(a: uint64x1_t, b: uint64x1_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.d[1], {b:v}.d[0]"]
pub fn vcombine_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x16_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.s[{LANE1:0..=1}], {b:v}.s[{LANE2:0..=1}]"]
pub fn vcopy_lane_f32<const LANE1: i32, const LANE2: i32>(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {b:d} // {LANE1:0..=0} // {LANE2:0..=0}"]
pub fn vcopy_lane_f64<const LANE1: i32, const LANE2: i32>(_a: float64x1_t, b: float64x1_t) -> float64x1_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.h[{LANE1:0..=3}], {b:v}.h[{LANE2:0..=3}]"]
pub fn vcopy_lane_p16<const LANE1: i32, const LANE2: i32>(a: poly16x4_t, b: poly16x4_t) -> poly16x4_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {b:d} // {LANE1:0..=0} // {LANE2:0..=0}"]
pub fn vcopy_lane_p64<const LANE1: i32, const LANE2: i32>(_a: poly64x1_t, b: poly64x1_t) -> poly64x1_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.b[{LANE1:0..=7}], {b:v}.b[{LANE2:0..=7}]"]
pub fn vcopy_lane_p8<const LANE1: i32, const LANE2: i32>(a: poly8x8_t, b: poly8x8_t) -> poly8x8_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.h[{LANE1:0..=3}], {b:v}.h[{LANE2:0..=3}]"]
pub fn vcopy_lane_s16<const LANE1: i32, const LANE2: i32>(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.s[{LANE1:0..=1}], {b:v}.s[{LANE2:0..=1}]"]
pub fn vcopy_lane_s32<const LANE1: i32, const LANE2: i32>(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {b:d} // {LANE1:0..=0} // {LANE2:0..=0}"]
pub fn vcopy_lane_s64<const LANE1: i32, const LANE2: i32>(_a: int64x1_t, b: int64x1_t) -> int64x1_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.b[{LANE1:0..=7}], {b:v}.b[{LANE2:0..=7}]"]
pub fn vcopy_lane_s8<const LANE1: i32, const LANE2: i32>(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.h[{LANE1:0..=3}], {b:v}.h[{LANE2:0..=3}]"]
pub fn vcopy_lane_u16<const LANE1: i32, const LANE2: i32>(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.s[{LANE1:0..=1}], {b:v}.s[{LANE2:0..=1}]"]
pub fn vcopy_lane_u32<const LANE1: i32, const LANE2: i32>(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {b:d} // {LANE1:0..=0} // {LANE2:0..=0}"]
pub fn vcopy_lane_u64<const LANE1: i32, const LANE2: i32>(_a: uint64x1_t, b: uint64x1_t) -> uint64x1_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.b[{LANE1:0..=7}], {b:v}.b[{LANE2:0..=7}]"]
pub fn vcopy_lane_u8<const LANE1: i32, const LANE2: i32>(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.s[{LANE1:0..=1}], {b:v}.s[{LANE2:0..=3}]"]
pub fn vcopy_laneq_f32<const LANE1: i32, const LANE2: i32>(a: float32x2_t, b: float32x4_t) -> float32x2_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
pub fn vcopy_laneq_f64<const LANE1: i32, const LANE2: i32>(_a: float64x1_t, b: float64x2_t) -> float64x1_t {
    const { assert!(LANE1 >= 0 && LANE1 <= 0, "LANE1 must be in 0..=0") };
    let r0: float64x1_t;
    unsafe { asm!("mov {x8:x}, {v1:v}.d[{n0}]", "fmov {v0:d}, {x8:x}", v0 = inlateout(vreg) _a => r0, v1 = inlateout(vreg) b => _, x8 = out(reg) _, n0 = const LANE2, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.h[{LANE1:0..=3}], {b:v}.h[{LANE2:0..=7}]"]
pub fn vcopy_laneq_p16<const LANE1: i32, const LANE2: i32>(a: poly16x4_t, b: poly16x8_t) -> poly16x4_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:d}, {b:v}.d[{LANE2:0..=1}] // {LANE1:0..=0}"]
pub fn vcopy_laneq_p64<const LANE1: i32, const LANE2: i32>(_a: poly64x1_t, b: poly64x2_t) -> poly64x1_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.b[{LANE1:0..=7}], {b:v}.b[{LANE2:0..=15}]"]
pub fn vcopy_laneq_p8<const LANE1: i32, const LANE2: i32>(a: poly8x8_t, b: poly8x16_t) -> poly8x8_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.h[{LANE1:0..=3}], {b:v}.h[{LANE2:0..=7}]"]
pub fn vcopy_laneq_s16<const LANE1: i32, const LANE2: i32>(a: int16x4_t, b: int16x8_t) -> int16x4_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.s[{LANE1:0..=1}], {b:v}.s[{LANE2:0..=3}]"]
pub fn vcopy_laneq_s32<const LANE1: i32, const LANE2: i32>(a: int32x2_t, b: int32x4_t) -> int32x2_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:d}, {b:v}.d[{LANE2:0..=1}] // {LANE1:0..=0}"]
pub fn vcopy_laneq_s64<const LANE1: i32, const LANE2: i32>(_a: int64x1_t, b: int64x2_t) -> int64x1_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.b[{LANE1:0..=7}], {b:v}.b[{LANE2:0..=15}]"]
pub fn vcopy_laneq_s8<const LANE1: i32, const LANE2: i32>(a: int8x8_t, b: int8x16_t) -> int8x8_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.h[{LANE1:0..=3}], {b:v}.h[{LANE2:0..=7}]"]
pub fn vcopy_laneq_u16<const LANE1: i32, const LANE2: i32>(a: uint16x4_t, b: uint16x8_t) -> uint16x4_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.s[{LANE1:0..=1}], {b:v}.s[{LANE2:0..=3}]"]
pub fn vcopy_laneq_u32<const LANE1: i32, const LANE2: i32>(a: uint32x2_t, b: uint32x4_t) -> uint32x2_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:d}, {b:v}.d[{LANE2:0..=1}] // {LANE1:0..=0}"]
pub fn vcopy_laneq_u64<const LANE1: i32, const LANE2: i32>(_a: uint64x1_t, b: uint64x2_t) -> uint64x1_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.b[{LANE1:0..=7}], {b:v}.b[{LANE2:0..=15}]"]
pub fn vcopy_laneq_u8<const LANE1: i32, const LANE2: i32>(a: uint8x8_t, b: uint8x16_t) -> uint8x8_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.s[{LANE1:0..=3}], {b:v}.s[{LANE2:0..=1}]"]
pub fn vcopyq_lane_f32<const LANE1: i32, const LANE2: i32>(a: float32x4_t, b: float32x2_t) -> float32x4_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.d[{LANE1:0..=1}], {b:v}.d[{0 * LANE1:0..=1}] // {LANE2:0..=0}"]
pub fn vcopyq_lane_f64<const LANE1: i32, const LANE2: i32>(a: float64x2_t, b: float64x1_t) -> float64x2_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.h[{LANE1:0..=7}], {b:v}.h[{LANE2:0..=3}]"]
pub fn vcopyq_lane_p16<const LANE1: i32, const LANE2: i32>(a: poly16x8_t, b: poly16x4_t) -> poly16x8_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.d[{LANE1:0..=1}], {b:v}.d[{0 * LANE1:0..=1}] // {LANE2:0..=0}"]
pub fn vcopyq_lane_p64<const LANE1: i32, const LANE2: i32>(a: poly64x2_t, b: poly64x1_t) -> poly64x2_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.b[{LANE1:0..=15}], {b:v}.b[{LANE2:0..=7}]"]
pub fn vcopyq_lane_p8<const LANE1: i32, const LANE2: i32>(a: poly8x16_t, b: poly8x8_t) -> poly8x16_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.h[{LANE1:0..=7}], {b:v}.h[{LANE2:0..=3}]"]
pub fn vcopyq_lane_s16<const LANE1: i32, const LANE2: i32>(a: int16x8_t, b: int16x4_t) -> int16x8_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.s[{LANE1:0..=3}], {b:v}.s[{LANE2:0..=1}]"]
pub fn vcopyq_lane_s32<const LANE1: i32, const LANE2: i32>(a: int32x4_t, b: int32x2_t) -> int32x4_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.d[{LANE1:0..=1}], {b:v}.d[{0 * LANE1:0..=1}] // {LANE2:0..=0}"]
pub fn vcopyq_lane_s64<const LANE1: i32, const LANE2: i32>(a: int64x2_t, b: int64x1_t) -> int64x2_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.b[{LANE1:0..=15}], {b:v}.b[{LANE2:0..=7}]"]
pub fn vcopyq_lane_s8<const LANE1: i32, const LANE2: i32>(a: int8x16_t, b: int8x8_t) -> int8x16_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.h[{LANE1:0..=7}], {b:v}.h[{LANE2:0..=3}]"]
pub fn vcopyq_lane_u16<const LANE1: i32, const LANE2: i32>(a: uint16x8_t, b: uint16x4_t) -> uint16x8_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.s[{LANE1:0..=3}], {b:v}.s[{LANE2:0..=1}]"]
pub fn vcopyq_lane_u32<const LANE1: i32, const LANE2: i32>(a: uint32x4_t, b: uint32x2_t) -> uint32x4_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.d[{LANE1:0..=1}], {b:v}.d[{0 * LANE1:0..=1}] // {LANE2:0..=0}"]
pub fn vcopyq_lane_u64<const LANE1: i32, const LANE2: i32>(a: uint64x2_t, b: uint64x1_t) -> uint64x2_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.b[{LANE1:0..=15}], {b:v}.b[{LANE2:0..=7}]"]
pub fn vcopyq_lane_u8<const LANE1: i32, const LANE2: i32>(a: uint8x16_t, b: uint8x8_t) -> uint8x16_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.s[{LANE1:0..=3}], {b:v}.s[{LANE2:0..=3}]"]
pub fn vcopyq_laneq_f32<const LANE1: i32, const LANE2: i32>(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.d[{LANE1:0..=1}], {b:v}.d[{LANE2:0..=1}]"]
pub fn vcopyq_laneq_f64<const LANE1: i32, const LANE2: i32>(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.h[{LANE1:0..=7}], {b:v}.h[{LANE2:0..=7}]"]
pub fn vcopyq_laneq_p16<const LANE1: i32, const LANE2: i32>(a: poly16x8_t, b: poly16x8_t) -> poly16x8_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.d[{LANE1:0..=1}], {b:v}.d[{LANE2:0..=1}]"]
pub fn vcopyq_laneq_p64<const LANE1: i32, const LANE2: i32>(a: poly64x2_t, b: poly64x2_t) -> poly64x2_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.b[{LANE1:0..=15}], {b:v}.b[{LANE2:0..=15}]"]
pub fn vcopyq_laneq_p8<const LANE1: i32, const LANE2: i32>(a: poly8x16_t, b: poly8x16_t) -> poly8x16_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.h[{LANE1:0..=7}], {b:v}.h[{LANE2:0..=7}]"]
pub fn vcopyq_laneq_s16<const LANE1: i32, const LANE2: i32>(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.s[{LANE1:0..=3}], {b:v}.s[{LANE2:0..=3}]"]
pub fn vcopyq_laneq_s32<const LANE1: i32, const LANE2: i32>(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.d[{LANE1:0..=1}], {b:v}.d[{LANE2:0..=1}]"]
pub fn vcopyq_laneq_s64<const LANE1: i32, const LANE2: i32>(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.b[{LANE1:0..=15}], {b:v}.b[{LANE2:0..=15}]"]
pub fn vcopyq_laneq_s8<const LANE1: i32, const LANE2: i32>(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.h[{LANE1:0..=7}], {b:v}.h[{LANE2:0..=7}]"]
pub fn vcopyq_laneq_u16<const LANE1: i32, const LANE2: i32>(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.s[{LANE1:0..=3}], {b:v}.s[{LANE2:0..=3}]"]
pub fn vcopyq_laneq_u32<const LANE1: i32, const LANE2: i32>(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.d[{LANE1:0..=1}], {b:v}.d[{LANE2:0..=1}]"]
pub fn vcopyq_laneq_u64<const LANE1: i32, const LANE2: i32>(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[rustc_legacy_const_generics(1, 3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {a:v}.b[{LANE1:0..=15}], {b:v}.b[{LANE2:0..=15}]"]
pub fn vcopyq_laneq_u8<const LANE1: i32, const LANE2: i32>(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {a:x}"]
pub fn vcreate_f16(a: u64) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {a:x}"]
pub fn vcreate_f32(a: u64) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {a:x}"]
pub fn vcreate_f64(a: u64) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {a:x}"]
pub fn vcreate_p16(a: u64) -> poly16x4_t;

#[target_feature(enable = "neon,aes")]
#[rustc_intrinsic = "fmov {r:d}, {a:x}"]
pub fn vcreate_p64(a: u64) -> poly64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {a:x}"]
pub fn vcreate_p8(a: u64) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {a:x}"]
pub fn vcreate_s16(a: u64) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {a:x}"]
pub fn vcreate_s32(a: u64) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {a:x}"]
pub fn vcreate_s64(a: u64) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {a:x}"]
pub fn vcreate_s8(a: u64) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {a:x}"]
pub fn vcreate_u16(a: u64) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {a:x}"]
pub fn vcreate_u32(a: u64) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {a:x}"]
pub fn vcreate_u64(a: u64) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {a:x}"]
pub fn vcreate_u8(a: u64) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtn {r:v}.4h, {a:v}.4s"]
pub fn vcvt_f16_f32(a: float32x4_t) -> float16x4_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "scvtf {r:v}.4h, {a:v}.4h"]
pub fn vcvt_f16_s16(a: int16x4_t) -> float16x4_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "ucvtf {r:v}.4h, {a:v}.4h"]
pub fn vcvt_f16_u16(a: uint16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtl {r:v}.4s, {a:v}.4h"]
pub fn vcvt_f32_f16(a: float16x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtn {r:v}.2s, {a:v}.2d"]
pub fn vcvt_f32_f64(a: float64x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "scvtf {r:v}.2s, {a:v}.2s"]
pub fn vcvt_f32_s32(a: int32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ucvtf {r:v}.2s, {a:v}.2s"]
pub fn vcvt_f32_u32(a: uint32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtl {r:v}.2d, {a:v}.2s"]
pub fn vcvt_f64_f32(a: float32x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "scvtf {r:d}, {a:d}"]
pub fn vcvt_f64_s64(a: int64x1_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ucvtf {r:d}, {a:d}"]
pub fn vcvt_f64_u64(a: uint64x1_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtn2 {a:v}.8h, {b:v}.4s"]
pub fn vcvt_high_f16_f32(a: float16x4_t, b: float32x4_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtl2 {r:v}.4s, {a:v}.8h"]
pub fn vcvt_high_f32_f16(a: float16x8_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtn2 {a:v}.4s, {b:v}.2d"]
pub fn vcvt_high_f32_f64(a: float32x2_t, b: float64x2_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtl2 {r:v}.2d, {a:v}.4s"]
pub fn vcvt_high_f64_f32(a: float32x4_t) -> float64x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "scvtf {r:v}.4h, {a:v}.4h, #{N:1..=16}"]
pub fn vcvt_n_f16_s16<const N: i32>(a: int16x4_t) -> float16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "ucvtf {r:v}.4h, {a:v}.4h, #{N:1..=16}"]
pub fn vcvt_n_f16_u16<const N: i32>(a: uint16x4_t) -> float16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "scvtf {r:v}.2s, {a:v}.2s, #{N:1..=32}"]
pub fn vcvt_n_f32_s32<const N: i32>(a: int32x2_t) -> float32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ucvtf {r:v}.2s, {a:v}.2s, #{N:1..=32}"]
pub fn vcvt_n_f32_u32<const N: i32>(a: uint32x2_t) -> float32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "scvtf {r:d}, {a:d}, #{N:1..=64}"]
pub fn vcvt_n_f64_s64<const N: i32>(a: int64x1_t) -> float64x1_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ucvtf {r:d}, {a:d}, #{N:1..=64}"]
pub fn vcvt_n_f64_u64<const N: i32>(a: uint64x1_t) -> float64x1_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcvtzs {r:v}.4h, {a:v}.4h, #{N:1..=16}"]
pub fn vcvt_n_s16_f16<const N: i32>(a: float16x4_t) -> int16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtzs {r:v}.2s, {a:v}.2s, #{N:1..=32}"]
pub fn vcvt_n_s32_f32<const N: i32>(a: float32x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtzs {r:d}, {a:d}, #{N:1..=64}"]
pub fn vcvt_n_s64_f64<const N: i32>(a: float64x1_t) -> int64x1_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcvtzu {r:v}.4h, {a:v}.4h, #{N:1..=16}"]
pub fn vcvt_n_u16_f16<const N: i32>(a: float16x4_t) -> uint16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtzu {r:v}.2s, {a:v}.2s, #{N:1..=32}"]
pub fn vcvt_n_u32_f32<const N: i32>(a: float32x2_t) -> uint32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtzu {r:d}, {a:d}, #{N:1..=64}"]
pub fn vcvt_n_u64_f64<const N: i32>(a: float64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcvtzs {r:v}.4h, {a:v}.4h"]
pub fn vcvt_s16_f16(a: float16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtzs {r:v}.2s, {a:v}.2s"]
pub fn vcvt_s32_f32(a: float32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtzs {r:d}, {a:d}"]
pub fn vcvt_s64_f64(a: float64x1_t) -> int64x1_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcvtzu {r:v}.4h, {a:v}.4h"]
pub fn vcvt_u16_f16(a: float16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtzu {r:v}.2s, {a:v}.2s"]
pub fn vcvt_u32_f32(a: float32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtzu {r:d}, {a:d}"]
pub fn vcvt_u64_f64(a: float64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcvtas {r:v}.4h, {a:v}.4h"]
pub fn vcvta_s16_f16(a: float16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtas {r:v}.2s, {a:v}.2s"]
pub fn vcvta_s32_f32(a: float32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtas {r:d}, {a:d}"]
pub fn vcvta_s64_f64(a: float64x1_t) -> int64x1_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcvtau {r:v}.4h, {a:v}.4h"]
pub fn vcvta_u16_f16(a: float16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtau {r:v}.2s, {a:v}.2s"]
pub fn vcvta_u32_f32(a: float32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtau {r:d}, {a:d}"]
pub fn vcvta_u64_f64(a: float64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtas {r:x}, {a:d}"]
pub fn vcvtad_s64_f64(a: f64) -> i64;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtau {r:x}, {a:d}"]
pub fn vcvtad_u64_f64(a: f64) -> u64;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcvtas {r:v}.8h, {a:v}.8h"]
pub fn vcvtaq_s16_f16(a: float16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtas {r:v}.4s, {a:v}.4s"]
pub fn vcvtaq_s32_f32(a: float32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtas {r:v}.2d, {a:v}.2d"]
pub fn vcvtaq_s64_f64(a: float64x2_t) -> int64x2_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcvtau {r:v}.8h, {a:v}.8h"]
pub fn vcvtaq_u16_f16(a: float16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtau {r:v}.4s, {a:v}.4s"]
pub fn vcvtaq_u32_f32(a: float32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtau {r:v}.2d, {a:v}.2d"]
pub fn vcvtaq_u64_f64(a: float64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtas {r:w}, {a:s}"]
pub fn vcvtas_s32_f32(a: f32) -> i32;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtau {r:w}, {a:s}"]
pub fn vcvtas_u32_f32(a: f32) -> u32;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "scvtf {r:d}, {a:x}"]
pub fn vcvtd_f64_s64(a: i64) -> f64;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ucvtf {r:d}, {a:x}"]
pub fn vcvtd_f64_u64(a: u64) -> f64;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vcvtd_n_f64_s64<const N: i32>(a: i64) -> f64 {
    let r0: f64;
    unsafe { asm!("fmov {v0:d}, {x0:x}", "scvtf {v0:d}, {v0:d}, #{n0}", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vcvtd_n_f64_u64<const N: i32>(a: u64) -> f64 {
    let r0: f64;
    unsafe { asm!("fmov {v0:d}, {x0:x}", "ucvtf {v0:d}, {v0:d}, #{n0}", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vcvtd_n_s64_f64<const N: i32>(a: f64) -> i64 {
    let r0: i64;
    unsafe { asm!("fcvtzs {v0:d}, {v0:d}, #{n0}", "fmov {x0:x}, {v0:d}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vcvtd_n_u64_f64<const N: i32>(a: f64) -> u64 {
    let r0: u64;
    unsafe { asm!("fcvtzu {v0:d}, {v0:d}, #{n0}", "fmov {x0:x}, {v0:d}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtzs {r:x}, {a:d}"]
pub fn vcvtd_s64_f64(a: f64) -> i64;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtzu {r:x}, {a:d}"]
pub fn vcvtd_u64_f64(a: f64) -> u64;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcvtms {r:v}.4h, {a:v}.4h"]
pub fn vcvtm_s16_f16(a: float16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtms {r:v}.2s, {a:v}.2s"]
pub fn vcvtm_s32_f32(a: float32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtms {r:d}, {a:d}"]
pub fn vcvtm_s64_f64(a: float64x1_t) -> int64x1_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcvtmu {r:v}.4h, {a:v}.4h"]
pub fn vcvtm_u16_f16(a: float16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtmu {r:v}.2s, {a:v}.2s"]
pub fn vcvtm_u32_f32(a: float32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtmu {r:d}, {a:d}"]
pub fn vcvtm_u64_f64(a: float64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtms {r:x}, {a:d}"]
pub fn vcvtmd_s64_f64(a: f64) -> i64;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtmu {r:x}, {a:d}"]
pub fn vcvtmd_u64_f64(a: f64) -> u64;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcvtms {r:v}.8h, {a:v}.8h"]
pub fn vcvtmq_s16_f16(a: float16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtms {r:v}.4s, {a:v}.4s"]
pub fn vcvtmq_s32_f32(a: float32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtms {r:v}.2d, {a:v}.2d"]
pub fn vcvtmq_s64_f64(a: float64x2_t) -> int64x2_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcvtmu {r:v}.8h, {a:v}.8h"]
pub fn vcvtmq_u16_f16(a: float16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtmu {r:v}.4s, {a:v}.4s"]
pub fn vcvtmq_u32_f32(a: float32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtmu {r:v}.2d, {a:v}.2d"]
pub fn vcvtmq_u64_f64(a: float64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtms {r:w}, {a:s}"]
pub fn vcvtms_s32_f32(a: f32) -> i32;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtmu {r:w}, {a:s}"]
pub fn vcvtms_u32_f32(a: f32) -> u32;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcvtns {r:v}.4h, {a:v}.4h"]
pub fn vcvtn_s16_f16(a: float16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtns {r:v}.2s, {a:v}.2s"]
pub fn vcvtn_s32_f32(a: float32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtns {r:d}, {a:d}"]
pub fn vcvtn_s64_f64(a: float64x1_t) -> int64x1_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcvtnu {r:v}.4h, {a:v}.4h"]
pub fn vcvtn_u16_f16(a: float16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtnu {r:v}.2s, {a:v}.2s"]
pub fn vcvtn_u32_f32(a: float32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtnu {r:d}, {a:d}"]
pub fn vcvtn_u64_f64(a: float64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtns {r:x}, {a:d}"]
pub fn vcvtnd_s64_f64(a: f64) -> i64;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtnu {r:x}, {a:d}"]
pub fn vcvtnd_u64_f64(a: f64) -> u64;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcvtns {r:v}.8h, {a:v}.8h"]
pub fn vcvtnq_s16_f16(a: float16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtns {r:v}.4s, {a:v}.4s"]
pub fn vcvtnq_s32_f32(a: float32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtns {r:v}.2d, {a:v}.2d"]
pub fn vcvtnq_s64_f64(a: float64x2_t) -> int64x2_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcvtnu {r:v}.8h, {a:v}.8h"]
pub fn vcvtnq_u16_f16(a: float16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtnu {r:v}.4s, {a:v}.4s"]
pub fn vcvtnq_u32_f32(a: float32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtnu {r:v}.2d, {a:v}.2d"]
pub fn vcvtnq_u64_f64(a: float64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtns {r:w}, {a:s}"]
pub fn vcvtns_s32_f32(a: f32) -> i32;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtnu {r:w}, {a:s}"]
pub fn vcvtns_u32_f32(a: f32) -> u32;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcvtps {r:v}.4h, {a:v}.4h"]
pub fn vcvtp_s16_f16(a: float16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtps {r:v}.2s, {a:v}.2s"]
pub fn vcvtp_s32_f32(a: float32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtps {r:d}, {a:d}"]
pub fn vcvtp_s64_f64(a: float64x1_t) -> int64x1_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcvtpu {r:v}.4h, {a:v}.4h"]
pub fn vcvtp_u16_f16(a: float16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtpu {r:v}.2s, {a:v}.2s"]
pub fn vcvtp_u32_f32(a: float32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtpu {r:d}, {a:d}"]
pub fn vcvtp_u64_f64(a: float64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtps {r:x}, {a:d}"]
pub fn vcvtpd_s64_f64(a: f64) -> i64;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtpu {r:x}, {a:d}"]
pub fn vcvtpd_u64_f64(a: f64) -> u64;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcvtps {r:v}.8h, {a:v}.8h"]
pub fn vcvtpq_s16_f16(a: float16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtps {r:v}.4s, {a:v}.4s"]
pub fn vcvtpq_s32_f32(a: float32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtps {r:v}.2d, {a:v}.2d"]
pub fn vcvtpq_s64_f64(a: float64x2_t) -> int64x2_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcvtpu {r:v}.8h, {a:v}.8h"]
pub fn vcvtpq_u16_f16(a: float16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtpu {r:v}.4s, {a:v}.4s"]
pub fn vcvtpq_u32_f32(a: float32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtpu {r:v}.2d, {a:v}.2d"]
pub fn vcvtpq_u64_f64(a: float64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtps {r:w}, {a:s}"]
pub fn vcvtps_s32_f32(a: f32) -> i32;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtpu {r:w}, {a:s}"]
pub fn vcvtps_u32_f32(a: f32) -> u32;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "scvtf {r:v}.8h, {a:v}.8h"]
pub fn vcvtq_f16_s16(a: int16x8_t) -> float16x8_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "ucvtf {r:v}.8h, {a:v}.8h"]
pub fn vcvtq_f16_u16(a: uint16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "scvtf {r:v}.4s, {a:v}.4s"]
pub fn vcvtq_f32_s32(a: int32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ucvtf {r:v}.4s, {a:v}.4s"]
pub fn vcvtq_f32_u32(a: uint32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "scvtf {r:v}.2d, {a:v}.2d"]
pub fn vcvtq_f64_s64(a: int64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ucvtf {r:v}.2d, {a:v}.2d"]
pub fn vcvtq_f64_u64(a: uint64x2_t) -> float64x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "scvtf {r:v}.8h, {a:v}.8h, #{N:1..=16}"]
pub fn vcvtq_n_f16_s16<const N: i32>(a: int16x8_t) -> float16x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "ucvtf {r:v}.8h, {a:v}.8h, #{N:1..=16}"]
pub fn vcvtq_n_f16_u16<const N: i32>(a: uint16x8_t) -> float16x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "scvtf {r:v}.4s, {a:v}.4s, #{N:1..=32}"]
pub fn vcvtq_n_f32_s32<const N: i32>(a: int32x4_t) -> float32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ucvtf {r:v}.4s, {a:v}.4s, #{N:1..=32}"]
pub fn vcvtq_n_f32_u32<const N: i32>(a: uint32x4_t) -> float32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "scvtf {r:v}.2d, {a:v}.2d, #{N:1..=64}"]
pub fn vcvtq_n_f64_s64<const N: i32>(a: int64x2_t) -> float64x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ucvtf {r:v}.2d, {a:v}.2d, #{N:1..=64}"]
pub fn vcvtq_n_f64_u64<const N: i32>(a: uint64x2_t) -> float64x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcvtzs {r:v}.8h, {a:v}.8h, #{N:1..=16}"]
pub fn vcvtq_n_s16_f16<const N: i32>(a: float16x8_t) -> int16x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtzs {r:v}.4s, {a:v}.4s, #{N:1..=32}"]
pub fn vcvtq_n_s32_f32<const N: i32>(a: float32x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtzs {r:v}.2d, {a:v}.2d, #{N:1..=64}"]
pub fn vcvtq_n_s64_f64<const N: i32>(a: float64x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcvtzu {r:v}.8h, {a:v}.8h, #{N:1..=16}"]
pub fn vcvtq_n_u16_f16<const N: i32>(a: float16x8_t) -> uint16x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtzu {r:v}.4s, {a:v}.4s, #{N:1..=32}"]
pub fn vcvtq_n_u32_f32<const N: i32>(a: float32x4_t) -> uint32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtzu {r:v}.2d, {a:v}.2d, #{N:1..=64}"]
pub fn vcvtq_n_u64_f64<const N: i32>(a: float64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcvtzs {r:v}.8h, {a:v}.8h"]
pub fn vcvtq_s16_f16(a: float16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtzs {r:v}.4s, {a:v}.4s"]
pub fn vcvtq_s32_f32(a: float32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtzs {r:v}.2d, {a:v}.2d"]
pub fn vcvtq_s64_f64(a: float64x2_t) -> int64x2_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fcvtzu {r:v}.8h, {a:v}.8h"]
pub fn vcvtq_u16_f16(a: float16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtzu {r:v}.4s, {a:v}.4s"]
pub fn vcvtq_u32_f32(a: float32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtzu {r:v}.2d, {a:v}.2d"]
pub fn vcvtq_u64_f64(a: float64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "scvtf {r:s}, {a:w}"]
pub fn vcvts_f32_s32(a: i32) -> f32;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ucvtf {r:s}, {a:w}"]
pub fn vcvts_f32_u32(a: u32) -> f32;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vcvts_n_f32_s32<const N: i32>(a: i32) -> f32 {
    let r0: f32;
    unsafe { asm!("fmov {v0:s}, {x0:w}", "scvtf {v0:s}, {v0:s}, #{n0}", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vcvts_n_f32_u32<const N: i32>(a: u32) -> f32 {
    let r0: f32;
    unsafe { asm!("fmov {v0:s}, {x0:w}", "ucvtf {v0:s}, {v0:s}, #{n0}", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vcvts_n_s32_f32<const N: i32>(a: f32) -> i32 {
    let r0: i32;
    unsafe { asm!("fcvtzs {v0:s}, {v0:s}, #{n0}", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vcvts_n_u32_f32<const N: i32>(a: f32) -> u32 {
    let r0: u32;
    unsafe { asm!("fcvtzu {v0:s}, {v0:s}, #{n0}", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtzs {r:w}, {a:s}"]
pub fn vcvts_s32_f32(a: f32) -> i32;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtzu {r:w}, {a:s}"]
pub fn vcvts_u32_f32(a: f32) -> u32;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtxn {r:v}.2s, {a:v}.2d"]
pub fn vcvtx_f32_f64(a: float64x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtxn2 {a:v}.4s, {b:v}.2d"]
pub fn vcvtx_high_f32_f64(a: float32x2_t, b: float64x2_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fcvtxn {r:v}.2s, {a:v}.2d"]
pub fn vcvtxd_f32_f64(a: f64) -> f32;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fdiv {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vdiv_f16(a: float16x4_t, b: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fdiv {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vdiv_f32(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fdiv {r:d}, {a:d}, {b:d}"]
pub fn vdiv_f64(a: float64x1_t, b: float64x1_t) -> float64x1_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fdiv {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vdivq_f16(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fdiv {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vdivq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fdiv {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vdivq_f64(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,dotprod")]
#[rustc_intrinsic = "sdot {a:v}.2s, {b:v}.8b, {c:v}.4b[{LANE:0..=1}]"]
pub fn vdot_lane_s32<const LANE: i32>(a: int32x2_t, b: int8x8_t, c: int8x8_t) -> int32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,dotprod")]
#[rustc_intrinsic = "udot {a:v}.2s, {b:v}.8b, {c:v}.4b[{LANE:0..=1}]"]
pub fn vdot_lane_u32<const LANE: i32>(a: uint32x2_t, b: uint8x8_t, c: uint8x8_t) -> uint32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,dotprod")]
#[rustc_intrinsic = "sdot {a:v}.2s, {b:v}.8b, {c:v}.4b[{LANE:0..=3}]"]
pub fn vdot_laneq_s32<const LANE: i32>(a: int32x2_t, b: int8x8_t, c: int8x16_t) -> int32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,dotprod")]
#[rustc_intrinsic = "udot {a:v}.2s, {b:v}.8b, {c:v}.4b[{LANE:0..=3}]"]
pub fn vdot_laneq_u32<const LANE: i32>(a: uint32x2_t, b: uint8x8_t, c: uint8x16_t) -> uint32x2_t;

#[target_feature(enable = "neon,dotprod")]
#[rustc_intrinsic = "sdot {a:v}.2s, {b:v}.8b, {c:v}.8b"]
pub fn vdot_s32(a: int32x2_t, b: int8x8_t, c: int8x8_t) -> int32x2_t;

#[target_feature(enable = "neon,dotprod")]
#[rustc_intrinsic = "udot {a:v}.2s, {b:v}.8b, {c:v}.8b"]
pub fn vdot_u32(a: uint32x2_t, b: uint8x8_t, c: uint8x8_t) -> uint32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,dotprod")]
#[rustc_intrinsic = "sdot {a:v}.4s, {b:v}.16b, {c:v}.4b[{LANE:0..=1}]"]
pub fn vdotq_lane_s32<const LANE: i32>(a: int32x4_t, b: int8x16_t, c: int8x8_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,dotprod")]
#[rustc_intrinsic = "udot {a:v}.4s, {b:v}.16b, {c:v}.4b[{LANE:0..=1}]"]
pub fn vdotq_lane_u32<const LANE: i32>(a: uint32x4_t, b: uint8x16_t, c: uint8x8_t) -> uint32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,dotprod")]
#[rustc_intrinsic = "sdot {a:v}.4s, {b:v}.16b, {c:v}.4b[{LANE:0..=3}]"]
pub fn vdotq_laneq_s32<const LANE: i32>(a: int32x4_t, b: int8x16_t, c: int8x16_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,dotprod")]
#[rustc_intrinsic = "udot {a:v}.4s, {b:v}.16b, {c:v}.4b[{LANE:0..=3}]"]
pub fn vdotq_laneq_u32<const LANE: i32>(a: uint32x4_t, b: uint8x16_t, c: uint8x16_t) -> uint32x4_t;

#[target_feature(enable = "neon,dotprod")]
#[rustc_intrinsic = "sdot {a:v}.4s, {b:v}.16b, {c:v}.16b"]
pub fn vdotq_s32(a: int32x4_t, b: int8x16_t, c: int8x16_t) -> int32x4_t;

#[target_feature(enable = "neon,dotprod")]
#[rustc_intrinsic = "udot {a:v}.4s, {b:v}.16b, {c:v}.16b"]
pub fn vdotq_u32(a: uint32x4_t, b: uint8x16_t, c: uint8x16_t) -> uint32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4h, {a:v}.h[{N:0..=3}]"]
pub fn vdup_lane_f16<const N: i32>(a: float16x4_t) -> float16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2s, {a:v}.s[{N:0..=1}]"]
pub fn vdup_lane_f32<const N: i32>(a: float32x2_t) -> float32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vdup_lane_f64<const N: i32>(a: float64x1_t) -> float64x1_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4h, {a:v}.h[{N:0..=3}]"]
pub fn vdup_lane_p16<const N: i32>(a: poly16x4_t) -> poly16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vdup_lane_p64<const N: i32>(a: poly64x1_t) -> poly64x1_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8b, {a:v}.b[{N:0..=7}]"]
pub fn vdup_lane_p8<const N: i32>(a: poly8x8_t) -> poly8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4h, {a:v}.h[{N:0..=3}]"]
pub fn vdup_lane_s16<const N: i32>(a: int16x4_t) -> int16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2s, {a:v}.s[{N:0..=1}]"]
pub fn vdup_lane_s32<const N: i32>(a: int32x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vdup_lane_s64<const N: i32>(a: int64x1_t) -> int64x1_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8b, {a:v}.b[{N:0..=7}]"]
pub fn vdup_lane_s8<const N: i32>(a: int8x8_t) -> int8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4h, {a:v}.h[{N:0..=3}]"]
pub fn vdup_lane_u16<const N: i32>(a: uint16x4_t) -> uint16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2s, {a:v}.s[{N:0..=1}]"]
pub fn vdup_lane_u32<const N: i32>(a: uint32x2_t) -> uint32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vdup_lane_u64<const N: i32>(a: uint64x1_t) -> uint64x1_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8b, {a:v}.b[{N:0..=7}]"]
pub fn vdup_lane_u8<const N: i32>(a: uint8x8_t) -> uint8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4h, {a:v}.h[{N:0..=7}]"]
pub fn vdup_laneq_f16<const N: i32>(a: float16x8_t) -> float16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2s, {a:v}.s[{N:0..=3}]"]
pub fn vdup_laneq_f32<const N: i32>(a: float32x4_t) -> float32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vdup_laneq_f64<const N: i32>(a: float64x2_t) -> float64x1_t {
    let r0: float64x1_t;
    unsafe { asm!("mov x8, v0.d[{n0}]", "fmov d0, x8", in("v0") a, lateout("v0") r0, out("x8") _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4h, {a:v}.h[{N:0..=7}]"]
pub fn vdup_laneq_p16<const N: i32>(a: poly16x8_t) -> poly16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:d}, {a:v}.d[{N:0..=1}]"]
pub fn vdup_laneq_p64<const N: i32>(a: poly64x2_t) -> poly64x1_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8b, {a:v}.b[{N:0..=15}]"]
pub fn vdup_laneq_p8<const N: i32>(a: poly8x16_t) -> poly8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4h, {a:v}.h[{N:0..=7}]"]
pub fn vdup_laneq_s16<const N: i32>(a: int16x8_t) -> int16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2s, {a:v}.s[{N:0..=3}]"]
pub fn vdup_laneq_s32<const N: i32>(a: int32x4_t) -> int32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:d}, {a:v}.d[{N:0..=1}]"]
pub fn vdup_laneq_s64<const N: i32>(a: int64x2_t) -> int64x1_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8b, {a:v}.b[{N:0..=15}]"]
pub fn vdup_laneq_s8<const N: i32>(a: int8x16_t) -> int8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4h, {a:v}.h[{N:0..=7}]"]
pub fn vdup_laneq_u16<const N: i32>(a: uint16x8_t) -> uint16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2s, {a:v}.s[{N:0..=3}]"]
pub fn vdup_laneq_u32<const N: i32>(a: uint32x4_t) -> uint32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:d}, {a:v}.d[{N:0..=1}]"]
pub fn vdup_laneq_u64<const N: i32>(a: uint64x2_t) -> uint64x1_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8b, {a:v}.b[{N:0..=15}]"]
pub fn vdup_laneq_u8<const N: i32>(a: uint8x16_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2s, {value:v}.s[0]"]
pub fn vdup_n_f32(value: f32) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{value}"]
pub fn vdup_n_f64(value: f64) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4h, {value:w}"]
pub fn vdup_n_p16(value: u16) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {value:x}"]
pub fn vdup_n_p64(value: u64) -> poly64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8b, {value:w}"]
pub fn vdup_n_p8(value: u8) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4h, {value:w}"]
pub fn vdup_n_s16(value: i16) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2s, {value:w}"]
pub fn vdup_n_s32(value: i32) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {value:x}"]
pub fn vdup_n_s64(value: i64) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8b, {value:w}"]
pub fn vdup_n_s8(value: i8) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4h, {value:w}"]
pub fn vdup_n_u16(value: u16) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2s, {value:w}"]
pub fn vdup_n_u32(value: u32) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {value:x}"]
pub fn vdup_n_u64(value: u64) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8b, {value:w}"]
pub fn vdup_n_u8(value: u8) -> uint8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umov {r:w}, {a:v}.b[{N:0..=7}]"]
pub fn vdupb_lane_p8<const N: i32>(a: poly8x8_t) -> u8;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smov {r:w}, {a:v}.b[{N:0..=7}]"]
pub fn vdupb_lane_s8<const N: i32>(a: int8x8_t) -> i8;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umov {r:w}, {a:v}.b[{N:0..=7}]"]
pub fn vdupb_lane_u8<const N: i32>(a: uint8x8_t) -> u8;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umov {r:w}, {a:v}.b[{N:0..=15}]"]
pub fn vdupb_laneq_p8<const N: i32>(a: poly8x16_t) -> u8;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smov {r:w}, {a:v}.b[{N:0..=15}]"]
pub fn vdupb_laneq_s8<const N: i32>(a: int8x16_t) -> i8;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umov {r:w}, {a:v}.b[{N:0..=15}]"]
pub fn vdupb_laneq_u8<const N: i32>(a: uint8x16_t) -> u8;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vdupd_lane_f64<const N: i32>(a: float64x1_t) -> f64;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:x}, {a:d} // {N:0..=0}"]
pub fn vdupd_lane_s64<const N: i32>(a: int64x1_t) -> i64;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:x}, {a:d} // {N:0..=0}"]
pub fn vdupd_lane_u64<const N: i32>(a: uint64x1_t) -> u64;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:d}, {a:v}.d[{N:0..=1}]"]
pub fn vdupd_laneq_f64<const N: i32>(a: float64x2_t) -> f64;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:x}, {a:v}.d[{N:0..=1}]"]
pub fn vdupd_laneq_s64<const N: i32>(a: int64x2_t) -> i64;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:x}, {a:v}.d[{N:0..=1}]"]
pub fn vdupd_laneq_u64<const N: i32>(a: uint64x2_t) -> u64;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umov {r:w}, {a:v}.h[{N:0..=3}]"]
pub fn vduph_lane_p16<const N: i32>(a: poly16x4_t) -> u16;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smov {r:w}, {a:v}.h[{N:0..=3}]"]
pub fn vduph_lane_s16<const N: i32>(a: int16x4_t) -> i16;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umov {r:w}, {a:v}.h[{N:0..=3}]"]
pub fn vduph_lane_u16<const N: i32>(a: uint16x4_t) -> u16;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umov {r:w}, {a:v}.h[{N:0..=7}]"]
pub fn vduph_laneq_p16<const N: i32>(a: poly16x8_t) -> u16;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smov {r:w}, {a:v}.h[{N:0..=7}]"]
pub fn vduph_laneq_s16<const N: i32>(a: int16x8_t) -> i16;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umov {r:w}, {a:v}.h[{N:0..=7}]"]
pub fn vduph_laneq_u16<const N: i32>(a: uint16x8_t) -> u16;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8h, {a:v}.h[{N:0..=3}]"]
pub fn vdupq_lane_f16<const N: i32>(a: float16x4_t) -> float16x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4s, {a:v}.s[{N:0..=1}]"]
pub fn vdupq_lane_f32<const N: i32>(a: float32x2_t) -> float32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2d, {a:v}.d[0] // {N:0..=0}"]
pub fn vdupq_lane_f64<const N: i32>(a: float64x1_t) -> float64x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8h, {a:v}.h[{N:0..=3}]"]
pub fn vdupq_lane_p16<const N: i32>(a: poly16x4_t) -> poly16x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2d, {a:v}.d[0] // {N:0..=0}"]
pub fn vdupq_lane_p64<const N: i32>(a: poly64x1_t) -> poly64x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.16b, {a:v}.b[{N:0..=7}]"]
pub fn vdupq_lane_p8<const N: i32>(a: poly8x8_t) -> poly8x16_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8h, {a:v}.h[{N:0..=3}]"]
pub fn vdupq_lane_s16<const N: i32>(a: int16x4_t) -> int16x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4s, {a:v}.s[{N:0..=1}]"]
pub fn vdupq_lane_s32<const N: i32>(a: int32x2_t) -> int32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2d, {a:v}.d[0] // {N:0..=0}"]
pub fn vdupq_lane_s64<const N: i32>(a: int64x1_t) -> int64x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.16b, {a:v}.b[{N:0..=7}]"]
pub fn vdupq_lane_s8<const N: i32>(a: int8x8_t) -> int8x16_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8h, {a:v}.h[{N:0..=3}]"]
pub fn vdupq_lane_u16<const N: i32>(a: uint16x4_t) -> uint16x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4s, {a:v}.s[{N:0..=1}]"]
pub fn vdupq_lane_u32<const N: i32>(a: uint32x2_t) -> uint32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2d, {a:v}.d[0] // {N:0..=0}"]
pub fn vdupq_lane_u64<const N: i32>(a: uint64x1_t) -> uint64x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.16b, {a:v}.b[{N:0..=7}]"]
pub fn vdupq_lane_u8<const N: i32>(a: uint8x8_t) -> uint8x16_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8h, {a:v}.h[{N:0..=7}]"]
pub fn vdupq_laneq_f16<const N: i32>(a: float16x8_t) -> float16x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4s, {a:v}.s[{N:0..=3}]"]
pub fn vdupq_laneq_f32<const N: i32>(a: float32x4_t) -> float32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2d, {a:v}.d[{N:0..=1}]"]
pub fn vdupq_laneq_f64<const N: i32>(a: float64x2_t) -> float64x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8h, {a:v}.h[{N:0..=7}]"]
pub fn vdupq_laneq_p16<const N: i32>(a: poly16x8_t) -> poly16x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2d, {a:v}.d[{N:0..=1}]"]
pub fn vdupq_laneq_p64<const N: i32>(a: poly64x2_t) -> poly64x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.16b, {a:v}.b[{N:0..=15}]"]
pub fn vdupq_laneq_p8<const N: i32>(a: poly8x16_t) -> poly8x16_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8h, {a:v}.h[{N:0..=7}]"]
pub fn vdupq_laneq_s16<const N: i32>(a: int16x8_t) -> int16x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4s, {a:v}.s[{N:0..=3}]"]
pub fn vdupq_laneq_s32<const N: i32>(a: int32x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2d, {a:v}.d[{N:0..=1}]"]
pub fn vdupq_laneq_s64<const N: i32>(a: int64x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.16b, {a:v}.b[{N:0..=15}]"]
pub fn vdupq_laneq_s8<const N: i32>(a: int8x16_t) -> int8x16_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8h, {a:v}.h[{N:0..=7}]"]
pub fn vdupq_laneq_u16<const N: i32>(a: uint16x8_t) -> uint16x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4s, {a:v}.s[{N:0..=3}]"]
pub fn vdupq_laneq_u32<const N: i32>(a: uint32x4_t) -> uint32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2d, {a:v}.d[{N:0..=1}]"]
pub fn vdupq_laneq_u64<const N: i32>(a: uint64x2_t) -> uint64x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.16b, {a:v}.b[{N:0..=15}]"]
pub fn vdupq_laneq_u8<const N: i32>(a: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4s, {value:v}.s[0]"]
pub fn vdupq_n_f32(value: f32) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2d, {value:v}.d[0]"]
pub fn vdupq_n_f64(value: f64) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8h, {value:w}"]
pub fn vdupq_n_p16(value: u16) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2d, {value:x}"]
pub fn vdupq_n_p64(value: u64) -> poly64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.16b, {value:w}"]
pub fn vdupq_n_p8(value: u8) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8h, {value:w}"]
pub fn vdupq_n_s16(value: i16) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4s, {value:w}"]
pub fn vdupq_n_s32(value: i32) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2d, {value:x}"]
pub fn vdupq_n_s64(value: i64) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.16b, {value:w}"]
pub fn vdupq_n_s8(value: i8) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8h, {value:w}"]
pub fn vdupq_n_u16(value: u16) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4s, {value:w}"]
pub fn vdupq_n_u32(value: u32) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2d, {value:x}"]
pub fn vdupq_n_u64(value: u64) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.16b, {value:w}"]
pub fn vdupq_n_u8(value: u8) -> uint8x16_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:s}, {a:v}.s[{N:0..=1}]"]
pub fn vdups_lane_f32<const N: i32>(a: float32x2_t) -> f32;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:w}, {a:v}.s[{N:0..=1}]"]
pub fn vdups_lane_s32<const N: i32>(a: int32x2_t) -> i32;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:w}, {a:v}.s[{N:0..=1}]"]
pub fn vdups_lane_u32<const N: i32>(a: uint32x2_t) -> u32;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:s}, {a:v}.s[{N:0..=3}]"]
pub fn vdups_laneq_f32<const N: i32>(a: float32x4_t) -> f32;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:w}, {a:v}.s[{N:0..=3}]"]
pub fn vdups_laneq_s32<const N: i32>(a: int32x4_t) -> i32;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:w}, {a:v}.s[{N:0..=3}]"]
pub fn vdups_laneq_u32<const N: i32>(a: uint32x4_t) -> u32;

#[target_feature(enable = "neon,sha3")]
#[rustc_intrinsic = "eor3 {r:v}.16b, {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn veor3q_s16(a: int16x8_t, b: int16x8_t, c: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon,sha3")]
#[rustc_intrinsic = "eor3 {r:v}.16b, {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn veor3q_s32(a: int32x4_t, b: int32x4_t, c: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon,sha3")]
#[rustc_intrinsic = "eor3 {r:v}.16b, {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn veor3q_s64(a: int64x2_t, b: int64x2_t, c: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon,sha3")]
#[rustc_intrinsic = "eor3 {r:v}.16b, {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn veor3q_s8(a: int8x16_t, b: int8x16_t, c: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon,sha3")]
#[rustc_intrinsic = "eor3 {r:v}.16b, {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn veor3q_u16(a: uint16x8_t, b: uint16x8_t, c: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon,sha3")]
#[rustc_intrinsic = "eor3 {r:v}.16b, {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn veor3q_u32(a: uint32x4_t, b: uint32x4_t, c: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon,sha3")]
#[rustc_intrinsic = "eor3 {r:v}.16b, {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn veor3q_u64(a: uint64x2_t, b: uint64x2_t, c: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon,sha3")]
#[rustc_intrinsic = "eor3 {r:v}.16b, {a:v}.16b, {b:v}.16b, {c:v}.16b"]
pub fn veor3q_u8(a: uint8x16_t, b: uint8x16_t, c: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "eor {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn veor_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "eor {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn veor_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "eor {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn veor_s64(a: int64x1_t, b: int64x1_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "eor {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn veor_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "eor {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn veor_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "eor {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn veor_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "eor {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn veor_u64(a: uint64x1_t, b: uint64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "eor {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn veor_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "eor {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn veorq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "eor {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn veorq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "eor {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn veorq_s64(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "eor {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn veorq_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "eor {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn veorq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "eor {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn veorq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "eor {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn veorq_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "eor {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn veorq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "ext {r:v}.8b, {a:v}.8b, {b:v}.8b, #{2 * N:0..=3}"]
pub fn vext_f16<const N: i32>(a: float16x4_t, b: float16x4_t) -> float16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ext {r:v}.8b, {a:v}.8b, {b:v}.8b, #{4 * N:0..=1}"]
pub fn vext_f32<const N: i32>(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {a:d} // {N:0..=0}"]
pub fn vext_f64<const N: i32>(a: float64x1_t, _b: float64x1_t) -> float64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ext {r:v}.8b, {a:v}.8b, {b:v}.8b, #{2 * N:0..=3}"]
pub fn vext_p16<const N: i32>(a: poly16x4_t, b: poly16x4_t) -> poly16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {a:d} // {N:0..=0}"]
pub fn vext_p64<const N: i32>(a: poly64x1_t, _b: poly64x1_t) -> poly64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ext {r:v}.8b, {a:v}.8b, {b:v}.8b, #{N:0..=7}"]
pub fn vext_p8<const N: i32>(a: poly8x8_t, b: poly8x8_t) -> poly8x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ext {r:v}.8b, {a:v}.8b, {b:v}.8b, #{2 * N:0..=3}"]
pub fn vext_s16<const N: i32>(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ext {r:v}.8b, {a:v}.8b, {b:v}.8b, #{4 * N:0..=1}"]
pub fn vext_s32<const N: i32>(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {a:d} // {N:0..=0}"]
pub unsafe fn vext_s64<const N: i32>(a: int64x1_t, _b: int64x1_t) -> int64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ext {r:v}.8b, {a:v}.8b, {b:v}.8b, #{N:0..=7}"]
pub fn vext_s8<const N: i32>(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ext {r:v}.8b, {a:v}.8b, {b:v}.8b, #{2 * N:0..=3}"]
pub fn vext_u16<const N: i32>(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ext {r:v}.8b, {a:v}.8b, {b:v}.8b, #{4 * N:0..=1}"]
pub fn vext_u32<const N: i32>(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {a:d} // {N:0..=0}"]
pub unsafe fn vext_u64<const N: i32>(a: uint64x1_t, _b: uint64x1_t) -> uint64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ext {r:v}.8b, {a:v}.8b, {b:v}.8b, #{N:0..=7}"]
pub fn vext_u8<const N: i32>(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "ext {r:v}.16b, {a:v}.16b, {b:v}.16b, #{2 * N:0..=7}"]
pub fn vextq_f16<const N: i32>(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ext {r:v}.16b, {a:v}.16b, {b:v}.16b, #{4 * N:0..=3}"]
pub fn vextq_f32<const N: i32>(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ext {r:v}.16b, {a:v}.16b, {b:v}.16b, #{8 * N:0..=1}"]
pub fn vextq_f64<const N: i32>(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ext {r:v}.16b, {a:v}.16b, {b:v}.16b, #{2 * N:0..=7}"]
pub fn vextq_p16<const N: i32>(a: poly16x8_t, b: poly16x8_t) -> poly16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ext {r:v}.16b, {a:v}.16b, {b:v}.16b, #{8 * N:0..=1}"]
pub fn vextq_p64<const N: i32>(a: poly64x2_t, b: poly64x2_t) -> poly64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ext {r:v}.16b, {a:v}.16b, {b:v}.16b, #{N:0..=15}"]
pub fn vextq_p8<const N: i32>(a: poly8x16_t, b: poly8x16_t) -> poly8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ext {r:v}.16b, {a:v}.16b, {b:v}.16b, #{2 * N:0..=7}"]
pub fn vextq_s16<const N: i32>(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ext {r:v}.16b, {a:v}.16b, {b:v}.16b, #{4 * N:0..=3}"]
pub fn vextq_s32<const N: i32>(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ext {r:v}.16b, {a:v}.16b, {b:v}.16b, #{8 * N:0..=1}"]
pub fn vextq_s64<const N: i32>(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ext {r:v}.16b, {a:v}.16b, {b:v}.16b, #{N:0..=15}"]
pub fn vextq_s8<const N: i32>(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ext {r:v}.16b, {a:v}.16b, {b:v}.16b, #{2 * N:0..=7}"]
pub fn vextq_u16<const N: i32>(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ext {r:v}.16b, {a:v}.16b, {b:v}.16b, #{4 * N:0..=3}"]
pub fn vextq_u32<const N: i32>(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ext {r:v}.16b, {a:v}.16b, {b:v}.16b, #{8 * N:0..=1}"]
pub fn vextq_u64<const N: i32>(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ext {r:v}.16b, {a:v}.16b, {b:v}.16b, #{N:0..=15}"]
pub fn vextq_u8<const N: i32>(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmla {a:v}.4h, {c:v}.4h, {b:v}.4h"]
pub fn vfma_f16(a: float16x4_t, b: float16x4_t, c: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmla {a:v}.2s, {c:v}.2s, {b:v}.2s"]
pub fn vfma_f32(a: float32x2_t, b: float32x2_t, c: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmadd {r:d}, {b:d}, {c:d}, {a:d}"]
pub fn vfma_f64(a: float64x1_t, b: float64x1_t, c: float64x1_t) -> float64x1_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmla {a:v}.4h, {b:v}.4h, {c:v}.h[{LANE:0..=3}]"]
pub fn vfma_lane_f16<const LANE: i32>(a: float16x4_t, b: float16x4_t, c: float16x4_t) -> float16x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmla {a:v}.2s, {b:v}.2s, {c:v}.s[{LANE:0..=1}]"]
pub fn vfma_lane_f32<const LANE: i32>(a: float32x2_t, b: float32x2_t, c: float32x2_t) -> float32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmadd {r:d}, {b:d}, {c:d}, {a:d} // {LANE:0..=0}"]
pub fn vfma_lane_f64<const LANE: i32>(a: float64x1_t, b: float64x1_t, c: float64x1_t) -> float64x1_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmla {a:v}.4h, {b:v}.4h, {c:v}.h[{LANE:0..=7}]"]
pub fn vfma_laneq_f16<const LANE: i32>(a: float16x4_t, b: float16x4_t, c: float16x8_t) -> float16x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmla {a:v}.2s, {b:v}.2s, {c:v}.s[{LANE:0..=3}]"]
pub fn vfma_laneq_f32<const LANE: i32>(a: float32x2_t, b: float32x2_t, c: float32x4_t) -> float32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
pub fn vfma_laneq_f64<const LANE: i32>(a: float64x1_t, b: float64x1_t, c: float64x2_t) -> float64x1_t {
    let r0: float64x1_t;
    unsafe { asm!("mov {v2:d}, {v2:v}.d[{n0}]", "fmadd {v0:d}, {v1:d}, {v2:d}, {v0:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, v2 = inlateout(vreg) c => _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmla {a:v}.2s, {b:v}.2s, {c:v}.s[0]"]
pub fn vfma_n_f32(a: float32x2_t, b: float32x2_t, c: f32) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmadd {r:d}, {b:d}, {c:d}, {a:d}"]
pub fn vfma_n_f64(a: float64x1_t, b: float64x1_t, c: f64) -> float64x1_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmadd {r:d}, {b:d}, {c:d}, {a:d} // {LANE:0..=0}"]
pub fn vfmad_lane_f64<const LANE: i32>(a: f64, b: f64, c: float64x1_t) -> f64;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmla {a:d}, {b:d}, {c:v}.d[{LANE:0..=1}]"]
pub fn vfmad_laneq_f64<const LANE: i32>(a: f64, b: f64, c: float64x2_t) -> f64;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmla {a:v}.8h, {c:v}.8h, {b:v}.8h"]
pub fn vfmaq_f16(a: float16x8_t, b: float16x8_t, c: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmla {a:v}.4s, {c:v}.4s, {b:v}.4s"]
pub fn vfmaq_f32(a: float32x4_t, b: float32x4_t, c: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmla {a:v}.2d, {c:v}.2d, {b:v}.2d"]
pub fn vfmaq_f64(a: float64x2_t, b: float64x2_t, c: float64x2_t) -> float64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmla {a:v}.8h, {b:v}.8h, {c:v}.h[{LANE:0..=3}]"]
pub fn vfmaq_lane_f16<const LANE: i32>(a: float16x8_t, b: float16x8_t, c: float16x4_t) -> float16x8_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmla {a:v}.4s, {b:v}.4s, {c:v}.s[{LANE:0..=1}]"]
pub fn vfmaq_lane_f32<const LANE: i32>(a: float32x4_t, b: float32x4_t, c: float32x2_t) -> float32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmla {a:v}.2d, {b:v}.2d, {c:v}.d[0] // {LANE:0..=0}"]
pub fn vfmaq_lane_f64<const LANE: i32>(a: float64x2_t, b: float64x2_t, c: float64x1_t) -> float64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmla {a:v}.8h, {b:v}.8h, {c:v}.h[{LANE:0..=7}]"]
pub fn vfmaq_laneq_f16<const LANE: i32>(a: float16x8_t, b: float16x8_t, c: float16x8_t) -> float16x8_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmla {a:v}.4s, {b:v}.4s, {c:v}.s[{LANE:0..=3}]"]
pub fn vfmaq_laneq_f32<const LANE: i32>(a: float32x4_t, b: float32x4_t, c: float32x4_t) -> float32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmla {a:v}.2d, {b:v}.2d, {c:v}.d[{LANE:0..=1}]"]
pub fn vfmaq_laneq_f64<const LANE: i32>(a: float64x2_t, b: float64x2_t, c: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmla {a:v}.4s, {b:v}.4s, {c:v}.s[0]"]
pub fn vfmaq_n_f32(a: float32x4_t, b: float32x4_t, c: f32) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmla {a:v}.2d, {b:v}.2d, {c:v}.d[0]"]
pub fn vfmaq_n_f64(a: float64x2_t, b: float64x2_t, c: f64) -> float64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmla {a:s}, {b:s}, {c:v}.s[{LANE:0..=1}]"]
pub fn vfmas_lane_f32<const LANE: i32>(a: f32, b: f32, c: float32x2_t) -> f32;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmla {a:s}, {b:s}, {c:v}.s[{LANE:0..=3}]"]
pub fn vfmas_laneq_f32<const LANE: i32>(a: f32, b: f32, c: float32x4_t) -> f32;

#[target_feature(enable = "neon,fp16,fhm")]
#[rustc_intrinsic = "fmlal2 {r:v}.2s, {a:v}.2h, {b:v}.2h"]
pub fn vfmlal_high_f16(r: float32x2_t, a: float16x4_t, b: float16x4_t) -> float32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,fp16,fhm")]
#[rustc_intrinsic = "fmlal2 {r:v}.2s, {a:v}.2h, {b:v}.h[{LANE:0..=3}]"]
pub fn vfmlal_lane_high_f16<const LANE: i32>(r: float32x2_t, a: float16x4_t, b: float16x4_t) -> float32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,fp16,fhm")]
#[rustc_intrinsic = "fmlal {r:v}.2s, {a:v}.2h, {b:v}.h[{LANE:0..=3}]"]
pub fn vfmlal_lane_low_f16<const LANE: i32>(r: float32x2_t, a: float16x4_t, b: float16x4_t) -> float32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,fp16,fhm")]
#[rustc_intrinsic = "fmlal2 {r:v}.2s, {a:v}.2h, {b:v}.h[{LANE:0..=7}]"]
pub fn vfmlal_laneq_high_f16<const LANE: i32>(r: float32x2_t, a: float16x4_t, b: float16x8_t) -> float32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,fp16,fhm")]
#[rustc_intrinsic = "fmlal {r:v}.2s, {a:v}.2h, {b:v}.h[{LANE:0..=7}]"]
pub fn vfmlal_laneq_low_f16<const LANE: i32>(r: float32x2_t, a: float16x4_t, b: float16x8_t) -> float32x2_t;

#[target_feature(enable = "neon,fp16,fhm")]
#[rustc_intrinsic = "fmlal {r:v}.2s, {a:v}.2h, {b:v}.2h"]
pub fn vfmlal_low_f16(r: float32x2_t, a: float16x4_t, b: float16x4_t) -> float32x2_t;

#[target_feature(enable = "neon,fp16,fhm")]
#[rustc_intrinsic = "fmlal2 {r:v}.4s, {a:v}.4h, {b:v}.4h"]
pub fn vfmlalq_high_f16(r: float32x4_t, a: float16x8_t, b: float16x8_t) -> float32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,fp16,fhm")]
#[rustc_intrinsic = "fmlal2 {r:v}.4s, {a:v}.4h, {b:v}.h[{LANE:0..=3}]"]
pub fn vfmlalq_lane_high_f16<const LANE: i32>(r: float32x4_t, a: float16x8_t, b: float16x4_t) -> float32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,fp16,fhm")]
#[rustc_intrinsic = "fmlal {r:v}.4s, {a:v}.4h, {b:v}.h[{LANE:0..=3}]"]
pub fn vfmlalq_lane_low_f16<const LANE: i32>(r: float32x4_t, a: float16x8_t, b: float16x4_t) -> float32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,fp16,fhm")]
#[rustc_intrinsic = "fmlal2 {r:v}.4s, {a:v}.4h, {b:v}.h[{LANE:0..=7}]"]
pub fn vfmlalq_laneq_high_f16<const LANE: i32>(r: float32x4_t, a: float16x8_t, b: float16x8_t) -> float32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,fp16,fhm")]
#[rustc_intrinsic = "fmlal {r:v}.4s, {a:v}.4h, {b:v}.h[{LANE:0..=7}]"]
pub fn vfmlalq_laneq_low_f16<const LANE: i32>(r: float32x4_t, a: float16x8_t, b: float16x8_t) -> float32x4_t;

#[target_feature(enable = "neon,fp16,fhm")]
#[rustc_intrinsic = "fmlal {r:v}.4s, {a:v}.4h, {b:v}.4h"]
pub fn vfmlalq_low_f16(r: float32x4_t, a: float16x8_t, b: float16x8_t) -> float32x4_t;

#[target_feature(enable = "neon,fp16,fhm")]
#[rustc_intrinsic = "fmlsl2 {r:v}.2s, {a:v}.2h, {b:v}.2h"]
pub fn vfmlsl_high_f16(r: float32x2_t, a: float16x4_t, b: float16x4_t) -> float32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,fp16,fhm")]
#[rustc_intrinsic = "fmlsl2 {r:v}.2s, {a:v}.2h, {b:v}.h[{LANE:0..=3}]"]
pub fn vfmlsl_lane_high_f16<const LANE: i32>(r: float32x2_t, a: float16x4_t, b: float16x4_t) -> float32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,fp16,fhm")]
#[rustc_intrinsic = "fmlsl {r:v}.2s, {a:v}.2h, {b:v}.h[{LANE:0..=3}]"]
pub fn vfmlsl_lane_low_f16<const LANE: i32>(r: float32x2_t, a: float16x4_t, b: float16x4_t) -> float32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,fp16,fhm")]
#[rustc_intrinsic = "fmlsl2 {r:v}.2s, {a:v}.2h, {b:v}.h[{LANE:0..=7}]"]
pub fn vfmlsl_laneq_high_f16<const LANE: i32>(r: float32x2_t, a: float16x4_t, b: float16x8_t) -> float32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,fp16,fhm")]
#[rustc_intrinsic = "fmlsl {r:v}.2s, {a:v}.2h, {b:v}.h[{LANE:0..=7}]"]
pub fn vfmlsl_laneq_low_f16<const LANE: i32>(r: float32x2_t, a: float16x4_t, b: float16x8_t) -> float32x2_t;

#[target_feature(enable = "neon,fp16,fhm")]
#[rustc_intrinsic = "fmlsl {r:v}.2s, {a:v}.2h, {b:v}.2h"]
pub fn vfmlsl_low_f16(r: float32x2_t, a: float16x4_t, b: float16x4_t) -> float32x2_t;

#[target_feature(enable = "neon,fp16,fhm")]
#[rustc_intrinsic = "fmlsl2 {r:v}.4s, {a:v}.4h, {b:v}.4h"]
pub fn vfmlslq_high_f16(r: float32x4_t, a: float16x8_t, b: float16x8_t) -> float32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,fp16,fhm")]
#[rustc_intrinsic = "fmlsl2 {r:v}.4s, {a:v}.4h, {b:v}.h[{LANE:0..=3}]"]
pub fn vfmlslq_lane_high_f16<const LANE: i32>(r: float32x4_t, a: float16x8_t, b: float16x4_t) -> float32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,fp16,fhm")]
#[rustc_intrinsic = "fmlsl {r:v}.4s, {a:v}.4h, {b:v}.h[{LANE:0..=3}]"]
pub fn vfmlslq_lane_low_f16<const LANE: i32>(r: float32x4_t, a: float16x8_t, b: float16x4_t) -> float32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,fp16,fhm")]
#[rustc_intrinsic = "fmlsl2 {r:v}.4s, {a:v}.4h, {b:v}.h[{LANE:0..=7}]"]
pub fn vfmlslq_laneq_high_f16<const LANE: i32>(r: float32x4_t, a: float16x8_t, b: float16x8_t) -> float32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,fp16,fhm")]
#[rustc_intrinsic = "fmlsl {r:v}.4s, {a:v}.4h, {b:v}.h[{LANE:0..=7}]"]
pub fn vfmlslq_laneq_low_f16<const LANE: i32>(r: float32x4_t, a: float16x8_t, b: float16x8_t) -> float32x4_t;

#[target_feature(enable = "neon,fp16,fhm")]
#[rustc_intrinsic = "fmlsl {r:v}.4s, {a:v}.4h, {b:v}.4h"]
pub fn vfmlslq_low_f16(r: float32x4_t, a: float16x8_t, b: float16x8_t) -> float32x4_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmls {a:v}.4h, {c:v}.4h, {b:v}.4h"]
pub fn vfms_f16(a: float16x4_t, b: float16x4_t, c: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmls {a:v}.2s, {c:v}.2s, {b:v}.2s"]
pub fn vfms_f32(a: float32x2_t, b: float32x2_t, c: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmsub {r:d}, {b:d}, {c:d}, {a:d}"]
pub fn vfms_f64(a: float64x1_t, b: float64x1_t, c: float64x1_t) -> float64x1_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmls {a:v}.4h, {b:v}.4h, {c:v}.h[{LANE:0..=3}]"]
pub fn vfms_lane_f16<const LANE: i32>(a: float16x4_t, b: float16x4_t, c: float16x4_t) -> float16x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmls {a:v}.2s, {b:v}.2s, {c:v}.s[{LANE:0..=1}]"]
pub fn vfms_lane_f32<const LANE: i32>(a: float32x2_t, b: float32x2_t, c: float32x2_t) -> float32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmsub {r:d}, {b:d}, {c:d}, {a:d} // {LANE:0..=0}"]
pub fn vfms_lane_f64<const LANE: i32>(a: float64x1_t, b: float64x1_t, c: float64x1_t) -> float64x1_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmls {a:v}.4h, {b:v}.4h, {c:v}.h[{LANE:0..=7}]"]
pub fn vfms_laneq_f16<const LANE: i32>(a: float16x4_t, b: float16x4_t, c: float16x8_t) -> float16x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmls {a:v}.2s, {b:v}.2s, {c:v}.s[{LANE:0..=3}]"]
pub fn vfms_laneq_f32<const LANE: i32>(a: float32x2_t, b: float32x2_t, c: float32x4_t) -> float32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
pub fn vfms_laneq_f64<const LANE: i32>(a: float64x1_t, b: float64x1_t, c: float64x2_t) -> float64x1_t {
    let r0: float64x1_t;
    unsafe { asm!("mov {v2:d}, {v2:v}.d[{n0}]", "fmsub {v0:d}, {v1:d}, {v2:d}, {v0:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, v2 = inlateout(vreg) c => _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmls {a:v}.2s, {b:v}.2s, {c:v}.s[0]"]
pub fn vfms_n_f32(a: float32x2_t, b: float32x2_t, c: f32) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmsub {r:d}, {b:d}, {c:d}, {a:d}"]
pub fn vfms_n_f64(a: float64x1_t, b: float64x1_t, c: f64) -> float64x1_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmsub {r:d}, {b:d}, {c:d}, {a:d} // {LANE:0..=0}"]
pub fn vfmsd_lane_f64<const LANE: i32>(a: f64, b: f64, c: float64x1_t) -> f64;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmls {a:d}, {b:d}, {c:v}.d[{LANE:0..=1}]"]
pub fn vfmsd_laneq_f64<const LANE: i32>(a: f64, b: f64, c: float64x2_t) -> f64;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmls {a:v}.8h, {c:v}.8h, {b:v}.8h"]
pub fn vfmsq_f16(a: float16x8_t, b: float16x8_t, c: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmls {a:v}.4s, {c:v}.4s, {b:v}.4s"]
pub fn vfmsq_f32(a: float32x4_t, b: float32x4_t, c: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmls {a:v}.2d, {c:v}.2d, {b:v}.2d"]
pub fn vfmsq_f64(a: float64x2_t, b: float64x2_t, c: float64x2_t) -> float64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmls {a:v}.8h, {b:v}.8h, {c:v}.h[{LANE:0..=3}]"]
pub fn vfmsq_lane_f16<const LANE: i32>(a: float16x8_t, b: float16x8_t, c: float16x4_t) -> float16x8_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmls {a:v}.4s, {b:v}.4s, {c:v}.s[{LANE:0..=1}]"]
pub fn vfmsq_lane_f32<const LANE: i32>(a: float32x4_t, b: float32x4_t, c: float32x2_t) -> float32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmls {a:v}.2d, {b:v}.2d, {c:v}.d[0] // {LANE:0..=0}"]
pub fn vfmsq_lane_f64<const LANE: i32>(a: float64x2_t, b: float64x2_t, c: float64x1_t) -> float64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmls {a:v}.8h, {b:v}.8h, {c:v}.h[{LANE:0..=7}]"]
pub fn vfmsq_laneq_f16<const LANE: i32>(a: float16x8_t, b: float16x8_t, c: float16x8_t) -> float16x8_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmls {a:v}.4s, {b:v}.4s, {c:v}.s[{LANE:0..=3}]"]
pub fn vfmsq_laneq_f32<const LANE: i32>(a: float32x4_t, b: float32x4_t, c: float32x4_t) -> float32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmls {a:v}.2d, {b:v}.2d, {c:v}.d[{LANE:0..=1}]"]
pub fn vfmsq_laneq_f64<const LANE: i32>(a: float64x2_t, b: float64x2_t, c: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmls {a:v}.4s, {b:v}.4s, {c:v}.s[0]"]
pub fn vfmsq_n_f32(a: float32x4_t, b: float32x4_t, c: f32) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmls {a:v}.2d, {b:v}.2d, {c:v}.d[0]"]
pub fn vfmsq_n_f64(a: float64x2_t, b: float64x2_t, c: f64) -> float64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmls {a:s}, {b:s}, {c:v}.s[{LANE:0..=1}]"]
pub fn vfmss_lane_f32<const LANE: i32>(a: f32, b: f32, c: float32x2_t) -> f32;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmls {a:s}, {b:s}, {c:v}.s[{LANE:0..=3}]"]
pub fn vfmss_laneq_f32<const LANE: i32>(a: f32, b: f32, c: float32x4_t) -> f32;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:d}, {a:v}.d[1]"]
pub fn vget_high_f16(a: float16x8_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:d}, {a:v}.d[1]"]
pub fn vget_high_f32(a: float32x4_t) -> float32x2_t;

#[target_feature(enable = "neon")]
pub fn vget_high_f64(a: float64x2_t) -> float64x1_t {
    let r0: float64x1_t;
    unsafe { asm!("mov x8, v0.d[1]", "fmov d0, x8", in("v0") a, lateout("v0") r0, out("x8") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:d}, {a:v}.d[1]"]
pub fn vget_high_p16(a: poly16x8_t) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:d}, {a:v}.d[1]"]
pub fn vget_high_p64(a: poly64x2_t) -> poly64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:d}, {a:v}.d[1]"]
pub fn vget_high_p8(a: poly8x16_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:d}, {a:v}.d[1]"]
pub fn vget_high_s16(a: int16x8_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:d}, {a:v}.d[1]"]
pub fn vget_high_s32(a: int32x4_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:d}, {a:v}.d[1]"]
pub fn vget_high_s64(a: int64x2_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:d}, {a:v}.d[1]"]
pub fn vget_high_s8(a: int8x16_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:d}, {a:v}.d[1]"]
pub fn vget_high_u16(a: uint16x8_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:d}, {a:v}.d[1]"]
pub fn vget_high_u32(a: uint32x4_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:d}, {a:v}.d[1]"]
pub fn vget_high_u64(a: uint64x2_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:d}, {a:v}.d[1]"]
pub fn vget_high_u8(a: uint8x16_t) -> uint8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:s}, {v:v}.s[{IMM5:0..=1}]"]
pub fn vget_lane_f32<const IMM5: i32>(v: float32x2_t) -> f32;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{v}"]
pub fn vget_lane_f64<const IMM5: i32>(v: float64x1_t) -> f64;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umov {r:w}, {v:v}.h[{IMM5:0..=3}]"]
pub fn vget_lane_p16<const IMM5: i32>(v: poly16x4_t) -> u16;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:x}, {v:d} // {IMM5:0..=0}"]
pub fn vget_lane_p64<const IMM5: i32>(v: poly64x1_t) -> u64;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umov {r:w}, {v:v}.b[{IMM5:0..=7}]"]
pub fn vget_lane_p8<const IMM5: i32>(v: poly8x8_t) -> u8;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smov {r:w}, {v:v}.h[{IMM5:0..=3}]"]
pub fn vget_lane_s16<const IMM5: i32>(v: int16x4_t) -> i16;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:w}, {v:v}.s[{IMM5:0..=1}]"]
pub fn vget_lane_s32<const IMM5: i32>(v: int32x2_t) -> i32;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:x}, {v:d} // {IMM5:0..=0}"]
pub fn vget_lane_s64<const IMM5: i32>(v: int64x1_t) -> i64;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smov {r:w}, {v:v}.b[{IMM5:0..=7}]"]
pub fn vget_lane_s8<const IMM5: i32>(v: int8x8_t) -> i8;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umov {r:w}, {v:v}.h[{IMM5:0..=3}]"]
pub fn vget_lane_u16<const IMM5: i32>(v: uint16x4_t) -> u16;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:w}, {v:v}.s[{IMM5:0..=1}]"]
pub fn vget_lane_u32<const IMM5: i32>(v: uint32x2_t) -> u32;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:x}, {v:d} // {IMM5:0..=0}"]
pub fn vget_lane_u64<const IMM5: i32>(v: uint64x1_t) -> u64;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umov {r:w}, {v:v}.b[{IMM5:0..=7}]"]
pub fn vget_lane_u8<const IMM5: i32>(v: uint8x8_t) -> u8;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vget_low_f16(a: float16x8_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vget_low_f32(a: float32x4_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vget_low_f64(a: float64x2_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vget_low_p16(a: poly16x8_t) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vget_low_p64(a: poly64x2_t) -> poly64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vget_low_p8(a: poly8x16_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vget_low_s16(a: int16x8_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vget_low_s32(a: int32x4_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vget_low_s64(a: int64x2_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vget_low_s8(a: int8x16_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vget_low_u16(a: uint16x8_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vget_low_u32(a: uint32x4_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vget_low_u64(a: uint64x2_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vget_low_u8(a: uint8x16_t) -> uint8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:s}, {v:v}.s[{IMM5:0..=3}]"]
pub fn vgetq_lane_f32<const IMM5: i32>(v: float32x4_t) -> f32;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:d}, {a:v}.d[{IMM5:0..=1}]"]
pub fn vgetq_lane_f64<const IMM5: i32>(a: float64x2_t) -> f64;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umov {r:w}, {v:v}.h[{IMM5:0..=7}]"]
pub fn vgetq_lane_p16<const IMM5: i32>(v: poly16x8_t) -> u16;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:x}, {v:v}.d[{IMM5:0..=1}]"]
pub fn vgetq_lane_p64<const IMM5: i32>(v: poly64x2_t) -> u64;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umov {r:w}, {v:v}.b[{IMM5:0..=15}]"]
pub fn vgetq_lane_p8<const IMM5: i32>(v: poly8x16_t) -> u8;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smov {r:w}, {v:v}.h[{IMM5:0..=7}]"]
pub fn vgetq_lane_s16<const IMM5: i32>(v: int16x8_t) -> i16;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:w}, {v:v}.s[{IMM5:0..=3}]"]
pub fn vgetq_lane_s32<const IMM5: i32>(v: int32x4_t) -> i32;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:x}, {v:v}.d[{IMM5:0..=1}]"]
pub fn vgetq_lane_s64<const IMM5: i32>(v: int64x2_t) -> i64;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smov {r:w}, {v:v}.b[{IMM5:0..=15}]"]
pub fn vgetq_lane_s8<const IMM5: i32>(v: int8x16_t) -> i8;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umov {r:w}, {v:v}.h[{IMM5:0..=7}]"]
pub fn vgetq_lane_u16<const IMM5: i32>(v: uint16x8_t) -> u16;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:w}, {v:v}.s[{IMM5:0..=3}]"]
pub fn vgetq_lane_u32<const IMM5: i32>(v: uint32x4_t) -> u32;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {r:x}, {v:v}.d[{IMM5:0..=1}]"]
pub fn vgetq_lane_u64<const IMM5: i32>(v: uint64x2_t) -> u64;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umov {r:w}, {v:v}.b[{IMM5:0..=15}]"]
pub fn vgetq_lane_u8<const IMM5: i32>(v: uint8x16_t) -> u8;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shadd {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vhadd_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shadd {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vhadd_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shadd {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vhadd_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uhadd {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vhadd_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uhadd {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vhadd_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uhadd {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vhadd_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shadd {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vhaddq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shadd {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vhaddq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shadd {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vhaddq_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uhadd {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vhaddq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uhadd {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vhaddq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uhadd {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vhaddq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shsub {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vhsub_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shsub {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vhsub_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shsub {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vhsub_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uhsub {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vhsub_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uhsub {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vhsub_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uhsub {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vhsub_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shsub {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vhsubq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shsub {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vhsubq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shsub {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vhsubq_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uhsub {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vhsubq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uhsub {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vhsubq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uhsub {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vhsubq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1r {{ {r:v}.2s }}, [{ptr:x}]"]
pub unsafe fn vld1_dup_f32(ptr: *const f32) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:d}, [{ptr:x}]"]
pub unsafe fn vld1_dup_f64(ptr: *const f64) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1r {{ {r:v}.4h }}, [{ptr:x}]"]
pub unsafe fn vld1_dup_p16(ptr: *const u16) -> poly16x4_t;

#[target_feature(enable = "neon,aes")]
#[rustc_intrinsic = "ldr {r:d}, [{ptr:x}]"]
pub unsafe fn vld1_dup_p64(ptr: *const u64) -> poly64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1r {{ {r:v}.8b }}, [{ptr:x}]"]
pub unsafe fn vld1_dup_p8(ptr: *const u8) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1r {{ {r:v}.4h }}, [{ptr:x}]"]
pub unsafe fn vld1_dup_s16(ptr: *const i16) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1r {{ {r:v}.2s }}, [{ptr:x}]"]
pub unsafe fn vld1_dup_s32(ptr: *const i32) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:d}, [{ptr:x}]"]
pub unsafe fn vld1_dup_s64(ptr: *const i64) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1r {{ {r:v}.8b }}, [{ptr:x}]"]
pub unsafe fn vld1_dup_s8(ptr: *const i8) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1r {{ {r:v}.4h }}, [{ptr:x}]"]
pub unsafe fn vld1_dup_u16(ptr: *const u16) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1r {{ {r:v}.2s }}, [{ptr:x}]"]
pub unsafe fn vld1_dup_u32(ptr: *const u32) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:d}, [{ptr:x}]"]
pub unsafe fn vld1_dup_u64(ptr: *const u64) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1r {{ {r:v}.8b }}, [{ptr:x}]"]
pub unsafe fn vld1_dup_u8(ptr: *const u8) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:d}, [{ptr:x}]"]
pub unsafe fn vld1_f32(ptr: *const f32) -> float32x2_t;

#[target_feature(enable = "neon")]
pub unsafe fn vld1_f32_x2(a: *const f32) -> float32x2x2_t {
    let r0: float32x2_t;
    let r1: float32x2_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    float32x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1_f32_x3(a: *const f32) -> float32x2x3_t {
    let r0: float32x2_t;
    let r1: float32x2_t;
    let r2: float32x2_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldr {v2:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    float32x2x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1_f32_x4(a: *const f32) -> float32x2x4_t {
    let r0: float32x2_t;
    let r1: float32x2_t;
    let r2: float32x2_t;
    let r3: float32x2_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldp {v2:d}, {v3:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    float32x2x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:d}, [{ptr:x}]"]
pub unsafe fn vld1_f64(ptr: *const f64) -> float64x1_t;

#[target_feature(enable = "neon")]
pub unsafe fn vld1_f64_x2(ptr: *const f64) -> float64x1x2_t {
    let r0: float64x1_t;
    let r1: float64x1_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", x0 = inlateout(reg) ptr => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    float64x1x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1_f64_x3(ptr: *const f64) -> float64x1x3_t {
    let r0: float64x1_t;
    let r1: float64x1_t;
    let r2: float64x1_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldr {v2:d}, [{x0:x}, #16]", x0 = inlateout(reg) ptr => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    float64x1x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1_f64_x4(ptr: *const f64) -> float64x1x4_t {
    let r0: float64x1_t;
    let r1: float64x1_t;
    let r2: float64x1_t;
    let r3: float64x1_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldp {v2:d}, {v3:d}, [{x0:x}, #16]", x0 = inlateout(reg) ptr => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    float64x1x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1 {{ {src:v}.s }}[{LANE:0..=1}], [{ptr:x}]"]
pub unsafe fn vld1_lane_f32<const LANE: i32>(ptr: *const f32, src: float32x2_t) -> float32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:d}, [{ptr:x}] // {LANE:0..=0}"]
pub unsafe fn vld1_lane_f64<const LANE: i32>(ptr: *const f64, src: float64x1_t) -> float64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1 {{ {src:v}.h }}[{LANE:0..=3}], [{ptr:x}]"]
pub unsafe fn vld1_lane_p16<const LANE: i32>(ptr: *const u16, src: poly16x4_t) -> poly16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,aes")]
#[rustc_intrinsic = "ldr {r:d}, [{ptr:x}] // {LANE:0..=0}"]
pub unsafe fn vld1_lane_p64<const LANE: i32>(ptr: *const u64, src: poly64x1_t) -> poly64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1 {{ {src:v}.b }}[{LANE:0..=7}], [{ptr:x}]"]
pub unsafe fn vld1_lane_p8<const LANE: i32>(ptr: *const u8, src: poly8x8_t) -> poly8x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1 {{ {src:v}.h }}[{LANE:0..=3}], [{ptr:x}]"]
pub unsafe fn vld1_lane_s16<const LANE: i32>(ptr: *const i16, src: int16x4_t) -> int16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1 {{ {src:v}.s }}[{LANE:0..=1}], [{ptr:x}]"]
pub unsafe fn vld1_lane_s32<const LANE: i32>(ptr: *const i32, src: int32x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:d}, [{ptr:x}] // {LANE:0..=0}"]
pub unsafe fn vld1_lane_s64<const LANE: i32>(ptr: *const i64, src: int64x1_t) -> int64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1 {{ {src:v}.b }}[{LANE:0..=7}], [{ptr:x}]"]
pub unsafe fn vld1_lane_s8<const LANE: i32>(ptr: *const i8, src: int8x8_t) -> int8x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1 {{ {src:v}.h }}[{LANE:0..=3}], [{ptr:x}]"]
pub unsafe fn vld1_lane_u16<const LANE: i32>(ptr: *const u16, src: uint16x4_t) -> uint16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1 {{ {src:v}.s }}[{LANE:0..=1}], [{ptr:x}]"]
pub unsafe fn vld1_lane_u32<const LANE: i32>(ptr: *const u32, src: uint32x2_t) -> uint32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:d}, [{ptr:x}] // {LANE:0..=0}"]
pub unsafe fn vld1_lane_u64<const LANE: i32>(ptr: *const u64, src: uint64x1_t) -> uint64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1 {{ {src:v}.b }}[{LANE:0..=7}], [{ptr:x}]"]
pub unsafe fn vld1_lane_u8<const LANE: i32>(ptr: *const u8, src: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:d}, [{ptr:x}]"]
pub unsafe fn vld1_p16(ptr: *const u16) -> poly16x4_t;

#[target_feature(enable = "neon")]
pub unsafe fn vld1_p16_x2(a: *const u16) -> poly16x4x2_t {
    let r0: poly16x4_t;
    let r1: poly16x4_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    poly16x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1_p16_x3(a: *const u16) -> poly16x4x3_t {
    let r0: poly16x4_t;
    let r1: poly16x4_t;
    let r2: poly16x4_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldr {v2:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    poly16x4x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1_p16_x4(a: *const u16) -> poly16x4x4_t {
    let r0: poly16x4_t;
    let r1: poly16x4_t;
    let r2: poly16x4_t;
    let r3: poly16x4_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldp {v2:d}, {v3:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    poly16x4x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon,aes")]
#[rustc_intrinsic = "ldr {r:d}, [{ptr:x}]"]
pub unsafe fn vld1_p64(ptr: *const u64) -> poly64x1_t;

#[target_feature(enable = "neon,aes")]
pub unsafe fn vld1_p64_x2(a: *const u64) -> poly64x1x2_t {
    let r0: poly64x1_t;
    let r1: poly64x1_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    poly64x1x2_t(r0, r1)
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vld1_p64_x3(a: *const u64) -> poly64x1x3_t {
    let r0: poly64x1_t;
    let r1: poly64x1_t;
    let r2: poly64x1_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldr {v2:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    poly64x1x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vld1_p64_x4(a: *const u64) -> poly64x1x4_t {
    let r0: poly64x1_t;
    let r1: poly64x1_t;
    let r2: poly64x1_t;
    let r3: poly64x1_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldp {v2:d}, {v3:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    poly64x1x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:d}, [{ptr:x}]"]
pub unsafe fn vld1_p8(ptr: *const u8) -> poly8x8_t;

#[target_feature(enable = "neon")]
pub unsafe fn vld1_p8_x2(a: *const u8) -> poly8x8x2_t {
    let r0: poly8x8_t;
    let r1: poly8x8_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    poly8x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1_p8_x3(a: *const u8) -> poly8x8x3_t {
    let r0: poly8x8_t;
    let r1: poly8x8_t;
    let r2: poly8x8_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldr {v2:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    poly8x8x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1_p8_x4(a: *const u8) -> poly8x8x4_t {
    let r0: poly8x8_t;
    let r1: poly8x8_t;
    let r2: poly8x8_t;
    let r3: poly8x8_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldp {v2:d}, {v3:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    poly8x8x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:d}, [{ptr:x}]"]
pub unsafe fn vld1_s16(ptr: *const i16) -> int16x4_t;

#[target_feature(enable = "neon")]
pub unsafe fn vld1_s16_x2(a: *const i16) -> int16x4x2_t {
    let r0: int16x4_t;
    let r1: int16x4_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    int16x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1_s16_x3(a: *const i16) -> int16x4x3_t {
    let r0: int16x4_t;
    let r1: int16x4_t;
    let r2: int16x4_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldr {v2:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    int16x4x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1_s16_x4(a: *const i16) -> int16x4x4_t {
    let r0: int16x4_t;
    let r1: int16x4_t;
    let r2: int16x4_t;
    let r3: int16x4_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldp {v2:d}, {v3:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    int16x4x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:d}, [{ptr:x}]"]
pub unsafe fn vld1_s32(ptr: *const i32) -> int32x2_t;

#[target_feature(enable = "neon")]
pub unsafe fn vld1_s32_x2(a: *const i32) -> int32x2x2_t {
    let r0: int32x2_t;
    let r1: int32x2_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    int32x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1_s32_x3(a: *const i32) -> int32x2x3_t {
    let r0: int32x2_t;
    let r1: int32x2_t;
    let r2: int32x2_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldr {v2:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    int32x2x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1_s32_x4(a: *const i32) -> int32x2x4_t {
    let r0: int32x2_t;
    let r1: int32x2_t;
    let r2: int32x2_t;
    let r3: int32x2_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldp {v2:d}, {v3:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    int32x2x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:d}, [{ptr:x}]"]
pub unsafe fn vld1_s64(ptr: *const i64) -> int64x1_t;

#[target_feature(enable = "neon")]
pub unsafe fn vld1_s64_x2(a: *const i64) -> int64x1x2_t {
    let r0: int64x1_t;
    let r1: int64x1_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    int64x1x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1_s64_x3(a: *const i64) -> int64x1x3_t {
    let r0: int64x1_t;
    let r1: int64x1_t;
    let r2: int64x1_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldr {v2:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    int64x1x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1_s64_x4(a: *const i64) -> int64x1x4_t {
    let r0: int64x1_t;
    let r1: int64x1_t;
    let r2: int64x1_t;
    let r3: int64x1_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldp {v2:d}, {v3:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    int64x1x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:d}, [{ptr:x}]"]
pub unsafe fn vld1_s8(ptr: *const i8) -> int8x8_t;

#[target_feature(enable = "neon")]
pub unsafe fn vld1_s8_x2(a: *const i8) -> int8x8x2_t {
    let r0: int8x8_t;
    let r1: int8x8_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    int8x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1_s8_x3(a: *const i8) -> int8x8x3_t {
    let r0: int8x8_t;
    let r1: int8x8_t;
    let r2: int8x8_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldr {v2:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    int8x8x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1_s8_x4(a: *const i8) -> int8x8x4_t {
    let r0: int8x8_t;
    let r1: int8x8_t;
    let r2: int8x8_t;
    let r3: int8x8_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldp {v2:d}, {v3:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    int8x8x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:d}, [{ptr:x}]"]
pub unsafe fn vld1_u16(ptr: *const u16) -> uint16x4_t;

#[target_feature(enable = "neon")]
pub unsafe fn vld1_u16_x2(a: *const u16) -> uint16x4x2_t {
    let r0: uint16x4_t;
    let r1: uint16x4_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    uint16x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1_u16_x3(a: *const u16) -> uint16x4x3_t {
    let r0: uint16x4_t;
    let r1: uint16x4_t;
    let r2: uint16x4_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldr {v2:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    uint16x4x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1_u16_x4(a: *const u16) -> uint16x4x4_t {
    let r0: uint16x4_t;
    let r1: uint16x4_t;
    let r2: uint16x4_t;
    let r3: uint16x4_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldp {v2:d}, {v3:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    uint16x4x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:d}, [{ptr:x}]"]
pub unsafe fn vld1_u32(ptr: *const u32) -> uint32x2_t;

#[target_feature(enable = "neon")]
pub unsafe fn vld1_u32_x2(a: *const u32) -> uint32x2x2_t {
    let r0: uint32x2_t;
    let r1: uint32x2_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    uint32x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1_u32_x3(a: *const u32) -> uint32x2x3_t {
    let r0: uint32x2_t;
    let r1: uint32x2_t;
    let r2: uint32x2_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldr {v2:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    uint32x2x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1_u32_x4(a: *const u32) -> uint32x2x4_t {
    let r0: uint32x2_t;
    let r1: uint32x2_t;
    let r2: uint32x2_t;
    let r3: uint32x2_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldp {v2:d}, {v3:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    uint32x2x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:d}, [{ptr:x}]"]
pub unsafe fn vld1_u64(ptr: *const u64) -> uint64x1_t;

#[target_feature(enable = "neon")]
pub unsafe fn vld1_u64_x2(a: *const u64) -> uint64x1x2_t {
    let r0: uint64x1_t;
    let r1: uint64x1_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    uint64x1x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1_u64_x3(a: *const u64) -> uint64x1x3_t {
    let r0: uint64x1_t;
    let r1: uint64x1_t;
    let r2: uint64x1_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldr {v2:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    uint64x1x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1_u64_x4(a: *const u64) -> uint64x1x4_t {
    let r0: uint64x1_t;
    let r1: uint64x1_t;
    let r2: uint64x1_t;
    let r3: uint64x1_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldp {v2:d}, {v3:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    uint64x1x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:d}, [{ptr:x}]"]
pub unsafe fn vld1_u8(ptr: *const u8) -> uint8x8_t;

#[target_feature(enable = "neon")]
pub unsafe fn vld1_u8_x2(a: *const u8) -> uint8x8x2_t {
    let r0: uint8x8_t;
    let r1: uint8x8_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    uint8x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1_u8_x3(a: *const u8) -> uint8x8x3_t {
    let r0: uint8x8_t;
    let r1: uint8x8_t;
    let r2: uint8x8_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldr {v2:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    uint8x8x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1_u8_x4(a: *const u8) -> uint8x8x4_t {
    let r0: uint8x8_t;
    let r1: uint8x8_t;
    let r2: uint8x8_t;
    let r3: uint8x8_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldp {v2:d}, {v3:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    uint8x8x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1r {{ {r:v}.4s }}, [{ptr:x}]"]
pub unsafe fn vld1q_dup_f32(ptr: *const f32) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1r {{ {r:v}.2d }}, [{ptr:x}]"]
pub unsafe fn vld1q_dup_f64(ptr: *const f64) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1r {{ {r:v}.8h }}, [{ptr:x}]"]
pub unsafe fn vld1q_dup_p16(ptr: *const u16) -> poly16x8_t;

#[target_feature(enable = "neon,aes")]
#[rustc_intrinsic = "ld1r {{ {r:v}.2d }}, [{ptr:x}]"]
pub unsafe fn vld1q_dup_p64(ptr: *const u64) -> poly64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1r {{ {r:v}.16b }}, [{ptr:x}]"]
pub unsafe fn vld1q_dup_p8(ptr: *const u8) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1r {{ {r:v}.8h }}, [{ptr:x}]"]
pub unsafe fn vld1q_dup_s16(ptr: *const i16) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1r {{ {r:v}.4s }}, [{ptr:x}]"]
pub unsafe fn vld1q_dup_s32(ptr: *const i32) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1r {{ {r:v}.2d }}, [{ptr:x}]"]
pub unsafe fn vld1q_dup_s64(ptr: *const i64) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1r {{ {r:v}.16b }}, [{ptr:x}]"]
pub unsafe fn vld1q_dup_s8(ptr: *const i8) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1r {{ {r:v}.8h }}, [{ptr:x}]"]
pub unsafe fn vld1q_dup_u16(ptr: *const u16) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1r {{ {r:v}.4s }}, [{ptr:x}]"]
pub unsafe fn vld1q_dup_u32(ptr: *const u32) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1r {{ {r:v}.2d }}, [{ptr:x}]"]
pub unsafe fn vld1q_dup_u64(ptr: *const u64) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1r {{ {r:v}.16b }}, [{ptr:x}]"]
pub unsafe fn vld1q_dup_u8(ptr: *const u8) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:q}, [{ptr:x}]"]
pub unsafe fn vld1q_f32(ptr: *const f32) -> float32x4_t;

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_f32_x2(a: *const f32) -> float32x4x2_t {
    let r0: float32x4_t;
    let r1: float32x4_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    float32x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_f32_x3(a: *const f32) -> float32x4x3_t {
    let r0: float32x4_t;
    let r1: float32x4_t;
    let r2: float32x4_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldr {v2:q}, [{x0:x}, #32]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    float32x4x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_f32_x4(a: *const f32) -> float32x4x4_t {
    let r0: float32x4_t;
    let r1: float32x4_t;
    let r2: float32x4_t;
    let r3: float32x4_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldp {v2:q}, {v3:q}, [{x0:x}, #32]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    float32x4x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:q}, [{ptr:x}]"]
pub unsafe fn vld1q_f64(ptr: *const f64) -> float64x2_t;

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_f64_x2(ptr: *const f64) -> float64x2x2_t {
    let r0: float64x2_t;
    let r1: float64x2_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", x0 = inlateout(reg) ptr => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    float64x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_f64_x3(ptr: *const f64) -> float64x2x3_t {
    let r0: float64x2_t;
    let r1: float64x2_t;
    let r2: float64x2_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldr {v2:q}, [{x0:x}, #32]", x0 = inlateout(reg) ptr => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    float64x2x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_f64_x4(ptr: *const f64) -> float64x2x4_t {
    let r0: float64x2_t;
    let r1: float64x2_t;
    let r2: float64x2_t;
    let r3: float64x2_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldp {v2:q}, {v3:q}, [{x0:x}, #32]", x0 = inlateout(reg) ptr => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    float64x2x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1 {{ {src:v}.s }}[{LANE:0..=3}], [{ptr:x}]"]
pub unsafe fn vld1q_lane_f32<const LANE: i32>(ptr: *const f32, src: float32x4_t) -> float32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1 {{ {src:v}.d }}[{LANE:0..=1}], [{ptr:x}]"]
pub unsafe fn vld1q_lane_f64<const LANE: i32>(ptr: *const f64, src: float64x2_t) -> float64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1 {{ {src:v}.h }}[{LANE:0..=7}], [{ptr:x}]"]
pub unsafe fn vld1q_lane_p16<const LANE: i32>(ptr: *const u16, src: poly16x8_t) -> poly16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,aes")]
#[rustc_intrinsic = "ld1 {{ {src:v}.d }}[{LANE:0..=1}], [{ptr:x}]"]
pub unsafe fn vld1q_lane_p64<const LANE: i32>(ptr: *const u64, src: poly64x2_t) -> poly64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1 {{ {src:v}.b }}[{LANE:0..=15}], [{ptr:x}]"]
pub unsafe fn vld1q_lane_p8<const LANE: i32>(ptr: *const u8, src: poly8x16_t) -> poly8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1 {{ {src:v}.h }}[{LANE:0..=7}], [{ptr:x}]"]
pub unsafe fn vld1q_lane_s16<const LANE: i32>(ptr: *const i16, src: int16x8_t) -> int16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1 {{ {src:v}.s }}[{LANE:0..=3}], [{ptr:x}]"]
pub unsafe fn vld1q_lane_s32<const LANE: i32>(ptr: *const i32, src: int32x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1 {{ {src:v}.d }}[{LANE:0..=1}], [{ptr:x}]"]
pub unsafe fn vld1q_lane_s64<const LANE: i32>(ptr: *const i64, src: int64x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1 {{ {src:v}.b }}[{LANE:0..=15}], [{ptr:x}]"]
pub unsafe fn vld1q_lane_s8<const LANE: i32>(ptr: *const i8, src: int8x16_t) -> int8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1 {{ {src:v}.h }}[{LANE:0..=7}], [{ptr:x}]"]
pub unsafe fn vld1q_lane_u16<const LANE: i32>(ptr: *const u16, src: uint16x8_t) -> uint16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1 {{ {src:v}.s }}[{LANE:0..=3}], [{ptr:x}]"]
pub unsafe fn vld1q_lane_u32<const LANE: i32>(ptr: *const u32, src: uint32x4_t) -> uint32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1 {{ {src:v}.d }}[{LANE:0..=1}], [{ptr:x}]"]
pub unsafe fn vld1q_lane_u64<const LANE: i32>(ptr: *const u64, src: uint64x2_t) -> uint64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ld1 {{ {src:v}.b }}[{LANE:0..=15}], [{ptr:x}]"]
pub unsafe fn vld1q_lane_u8<const LANE: i32>(ptr: *const u8, src: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:q}, [{ptr:x}]"]
pub unsafe fn vld1q_p16(ptr: *const u16) -> poly16x8_t;

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_p16_x2(a: *const u16) -> poly16x8x2_t {
    let r0: poly16x8_t;
    let r1: poly16x8_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    poly16x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_p16_x3(a: *const u16) -> poly16x8x3_t {
    let r0: poly16x8_t;
    let r1: poly16x8_t;
    let r2: poly16x8_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldr {v2:q}, [{x0:x}, #32]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    poly16x8x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_p16_x4(a: *const u16) -> poly16x8x4_t {
    let r0: poly16x8_t;
    let r1: poly16x8_t;
    let r2: poly16x8_t;
    let r3: poly16x8_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldp {v2:q}, {v3:q}, [{x0:x}, #32]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    poly16x8x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon,aes")]
#[rustc_intrinsic = "ldr {r:q}, [{ptr:x}]"]
pub unsafe fn vld1q_p64(ptr: *const u64) -> poly64x2_t;

#[target_feature(enable = "neon,aes")]
pub unsafe fn vld1q_p64_x2(a: *const u64) -> poly64x2x2_t {
    let r0: poly64x2_t;
    let r1: poly64x2_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    poly64x2x2_t(r0, r1)
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vld1q_p64_x3(a: *const u64) -> poly64x2x3_t {
    let r0: poly64x2_t;
    let r1: poly64x2_t;
    let r2: poly64x2_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldr {v2:q}, [{x0:x}, #32]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    poly64x2x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vld1q_p64_x4(a: *const u64) -> poly64x2x4_t {
    let r0: poly64x2_t;
    let r1: poly64x2_t;
    let r2: poly64x2_t;
    let r3: poly64x2_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldp {v2:q}, {v3:q}, [{x0:x}, #32]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    poly64x2x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:q}, [{ptr:x}]"]
pub unsafe fn vld1q_p8(ptr: *const u8) -> poly8x16_t;

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_p8_x2(a: *const u8) -> poly8x16x2_t {
    let r0: poly8x16_t;
    let r1: poly8x16_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    poly8x16x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_p8_x3(a: *const u8) -> poly8x16x3_t {
    let r0: poly8x16_t;
    let r1: poly8x16_t;
    let r2: poly8x16_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldr {v2:q}, [{x0:x}, #32]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    poly8x16x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_p8_x4(a: *const u8) -> poly8x16x4_t {
    let r0: poly8x16_t;
    let r1: poly8x16_t;
    let r2: poly8x16_t;
    let r3: poly8x16_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldp {v2:q}, {v3:q}, [{x0:x}, #32]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    poly8x16x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:q}, [{ptr:x}]"]
pub unsafe fn vld1q_s16(ptr: *const i16) -> int16x8_t;

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_s16_x2(a: *const i16) -> int16x8x2_t {
    let r0: int16x8_t;
    let r1: int16x8_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    int16x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_s16_x3(a: *const i16) -> int16x8x3_t {
    let r0: int16x8_t;
    let r1: int16x8_t;
    let r2: int16x8_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldr {v2:q}, [{x0:x}, #32]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    int16x8x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_s16_x4(a: *const i16) -> int16x8x4_t {
    let r0: int16x8_t;
    let r1: int16x8_t;
    let r2: int16x8_t;
    let r3: int16x8_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldp {v2:q}, {v3:q}, [{x0:x}, #32]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    int16x8x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:q}, [{ptr:x}]"]
pub unsafe fn vld1q_s32(ptr: *const i32) -> int32x4_t;

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_s32_x2(a: *const i32) -> int32x4x2_t {
    let r0: int32x4_t;
    let r1: int32x4_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    int32x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_s32_x3(a: *const i32) -> int32x4x3_t {
    let r0: int32x4_t;
    let r1: int32x4_t;
    let r2: int32x4_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldr {v2:q}, [{x0:x}, #32]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    int32x4x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_s32_x4(a: *const i32) -> int32x4x4_t {
    let r0: int32x4_t;
    let r1: int32x4_t;
    let r2: int32x4_t;
    let r3: int32x4_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldp {v2:q}, {v3:q}, [{x0:x}, #32]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    int32x4x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:q}, [{ptr:x}]"]
pub unsafe fn vld1q_s64(ptr: *const i64) -> int64x2_t;

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_s64_x2(a: *const i64) -> int64x2x2_t {
    let r0: int64x2_t;
    let r1: int64x2_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    int64x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_s64_x3(a: *const i64) -> int64x2x3_t {
    let r0: int64x2_t;
    let r1: int64x2_t;
    let r2: int64x2_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldr {v2:q}, [{x0:x}, #32]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    int64x2x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_s64_x4(a: *const i64) -> int64x2x4_t {
    let r0: int64x2_t;
    let r1: int64x2_t;
    let r2: int64x2_t;
    let r3: int64x2_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldp {v2:q}, {v3:q}, [{x0:x}, #32]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    int64x2x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:q}, [{ptr:x}]"]
pub unsafe fn vld1q_s8(ptr: *const i8) -> int8x16_t;

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_s8_x2(a: *const i8) -> int8x16x2_t {
    let r0: int8x16_t;
    let r1: int8x16_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    int8x16x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_s8_x3(a: *const i8) -> int8x16x3_t {
    let r0: int8x16_t;
    let r1: int8x16_t;
    let r2: int8x16_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldr {v2:q}, [{x0:x}, #32]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    int8x16x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_s8_x4(a: *const i8) -> int8x16x4_t {
    let r0: int8x16_t;
    let r1: int8x16_t;
    let r2: int8x16_t;
    let r3: int8x16_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldp {v2:q}, {v3:q}, [{x0:x}, #32]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    int8x16x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:q}, [{ptr:x}]"]
pub unsafe fn vld1q_u16(ptr: *const u16) -> uint16x8_t;

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_u16_x2(a: *const u16) -> uint16x8x2_t {
    let r0: uint16x8_t;
    let r1: uint16x8_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    uint16x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_u16_x3(a: *const u16) -> uint16x8x3_t {
    let r0: uint16x8_t;
    let r1: uint16x8_t;
    let r2: uint16x8_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldr {v2:q}, [{x0:x}, #32]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    uint16x8x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_u16_x4(a: *const u16) -> uint16x8x4_t {
    let r0: uint16x8_t;
    let r1: uint16x8_t;
    let r2: uint16x8_t;
    let r3: uint16x8_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldp {v2:q}, {v3:q}, [{x0:x}, #32]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    uint16x8x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:q}, [{ptr:x}]"]
pub unsafe fn vld1q_u32(ptr: *const u32) -> uint32x4_t;

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_u32_x2(a: *const u32) -> uint32x4x2_t {
    let r0: uint32x4_t;
    let r1: uint32x4_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    uint32x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_u32_x3(a: *const u32) -> uint32x4x3_t {
    let r0: uint32x4_t;
    let r1: uint32x4_t;
    let r2: uint32x4_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldr {v2:q}, [{x0:x}, #32]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    uint32x4x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_u32_x4(a: *const u32) -> uint32x4x4_t {
    let r0: uint32x4_t;
    let r1: uint32x4_t;
    let r2: uint32x4_t;
    let r3: uint32x4_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldp {v2:q}, {v3:q}, [{x0:x}, #32]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    uint32x4x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:q}, [{ptr:x}]"]
pub unsafe fn vld1q_u64(ptr: *const u64) -> uint64x2_t;

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_u64_x2(a: *const u64) -> uint64x2x2_t {
    let r0: uint64x2_t;
    let r1: uint64x2_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    uint64x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_u64_x3(a: *const u64) -> uint64x2x3_t {
    let r0: uint64x2_t;
    let r1: uint64x2_t;
    let r2: uint64x2_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldr {v2:q}, [{x0:x}, #32]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    uint64x2x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_u64_x4(a: *const u64) -> uint64x2x4_t {
    let r0: uint64x2_t;
    let r1: uint64x2_t;
    let r2: uint64x2_t;
    let r3: uint64x2_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldp {v2:q}, {v3:q}, [{x0:x}, #32]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    uint64x2x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ldr {r:q}, [{ptr:x}]"]
pub unsafe fn vld1q_u8(ptr: *const u8) -> uint8x16_t;

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_u8_x2(a: *const u8) -> uint8x16x2_t {
    let r0: uint8x16_t;
    let r1: uint8x16_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    uint8x16x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_u8_x3(a: *const u8) -> uint8x16x3_t {
    let r0: uint8x16_t;
    let r1: uint8x16_t;
    let r2: uint8x16_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldr {v2:q}, [{x0:x}, #32]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    uint8x16x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld1q_u8_x4(a: *const u8) -> uint8x16x4_t {
    let r0: uint8x16_t;
    let r1: uint8x16_t;
    let r2: uint8x16_t;
    let r3: uint8x16_t;
    unsafe { asm!("ldp {v0:q}, {v1:q}, [{x0:x}]", "ldp {v2:q}, {v3:q}, [{x0:x}, #32]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    uint8x16x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2_dup_f32(a: *const f32) -> float32x2x2_t {
    let r0: float32x2_t;
    let r1: float32x2_t;
    unsafe { asm!("ld2r {{ v0.2s, v1.2s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    float32x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2_dup_f64(a: *const f64) -> float64x1x2_t {
    let r0: float64x1_t;
    let r1: float64x1_t;
    unsafe { asm!("ld2r {{ v0.1d, v1.1d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    float64x1x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2_dup_p16(a: *const u16) -> poly16x4x2_t {
    let r0: poly16x4_t;
    let r1: poly16x4_t;
    unsafe { asm!("ld2r {{ v0.4h, v1.4h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    poly16x4x2_t(r0, r1)
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vld2_dup_p64(a: *const u64) -> poly64x1x2_t {
    let r0: poly64x1_t;
    let r1: poly64x1_t;
    unsafe { asm!("ld2r {{ v0.1d, v1.1d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    poly64x1x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2_dup_p8(a: *const u8) -> poly8x8x2_t {
    let r0: poly8x8_t;
    let r1: poly8x8_t;
    unsafe { asm!("ld2r {{ v0.8b, v1.8b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    poly8x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2_dup_s16(a: *const i16) -> int16x4x2_t {
    let r0: int16x4_t;
    let r1: int16x4_t;
    unsafe { asm!("ld2r {{ v0.4h, v1.4h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    int16x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2_dup_s32(a: *const i32) -> int32x2x2_t {
    let r0: int32x2_t;
    let r1: int32x2_t;
    unsafe { asm!("ld2r {{ v0.2s, v1.2s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    int32x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2_dup_s64(a: *const i64) -> int64x1x2_t {
    let r0: int64x1_t;
    let r1: int64x1_t;
    unsafe { asm!("ld2r {{ v0.1d, v1.1d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    int64x1x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2_dup_s8(a: *const i8) -> int8x8x2_t {
    let r0: int8x8_t;
    let r1: int8x8_t;
    unsafe { asm!("ld2r {{ v0.8b, v1.8b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    int8x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2_dup_u16(a: *const u16) -> uint16x4x2_t {
    let r0: uint16x4_t;
    let r1: uint16x4_t;
    unsafe { asm!("ld2r {{ v0.4h, v1.4h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    uint16x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2_dup_u32(a: *const u32) -> uint32x2x2_t {
    let r0: uint32x2_t;
    let r1: uint32x2_t;
    unsafe { asm!("ld2r {{ v0.2s, v1.2s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    uint32x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2_dup_u64(a: *const u64) -> uint64x1x2_t {
    let r0: uint64x1_t;
    let r1: uint64x1_t;
    unsafe { asm!("ld2r {{ v0.1d, v1.1d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    uint64x1x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2_dup_u8(a: *const u8) -> uint8x8x2_t {
    let r0: uint8x8_t;
    let r1: uint8x8_t;
    unsafe { asm!("ld2r {{ v0.8b, v1.8b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    uint8x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2_f32(a: *const f32) -> float32x2x2_t {
    let r0: float32x2_t;
    let r1: float32x2_t;
    unsafe { asm!("ld2 {{ v0.2s, v1.2s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    float32x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2_f64(a: *const f64) -> float64x1x2_t {
    let r0: float64x1_t;
    let r1: float64x1_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, options(readonly, nostack, preserves_flags)) };
    float64x1x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld2_lane_f32<const LANE: i32>(a: *const f32, b: float32x2x2_t) -> float32x2x2_t {
    let r0: float32x2_t;
    let r1: float32x2_t;
    unsafe { asm!("ld2 {{ v0.s, v1.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    float32x2x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld2_lane_f64<const LANE: i32>(a: *const f64, b: float64x1x2_t) -> float64x1x2_t {
    const { assert!(LANE >= 0 && LANE <= 0, "LANE must be in 0..=0") };
    let r0: float64x1_t;
    let r1: float64x1_t;
    unsafe { asm!("ld2 {{ v0.d, v1.d }}[0], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, options(readonly, nostack, preserves_flags)) };
    float64x1x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld2_lane_p16<const LANE: i32>(a: *const u16, b: poly16x4x2_t) -> poly16x4x2_t {
    const { assert!(LANE >= 0 && LANE <= 3, "LANE must be in 0..=3") };
    let r0: poly16x4_t;
    let r1: poly16x4_t;
    unsafe { asm!("ld2 {{ v0.h, v1.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    poly16x4x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,aes")]
pub unsafe fn vld2_lane_p64<const LANE: i32>(a: *const u64, b: poly64x1x2_t) -> poly64x1x2_t {
    const { assert!(LANE >= 0 && LANE <= 0, "LANE must be in 0..=0") };
    let r0: poly64x1_t;
    let r1: poly64x1_t;
    unsafe { asm!("ld2 {{ v0.d, v1.d }}[0], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, options(readonly, nostack, preserves_flags)) };
    poly64x1x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld2_lane_p8<const LANE: i32>(a: *const u8, b: poly8x8x2_t) -> poly8x8x2_t {
    const { assert!(LANE >= 0 && LANE <= 7, "LANE must be in 0..=7") };
    let r0: poly8x8_t;
    let r1: poly8x8_t;
    unsafe { asm!("ld2 {{ v0.b, v1.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    poly8x8x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld2_lane_s16<const LANE: i32>(a: *const i16, b: int16x4x2_t) -> int16x4x2_t {
    const { assert!(LANE >= 0 && LANE <= 3, "LANE must be in 0..=3") };
    let r0: int16x4_t;
    let r1: int16x4_t;
    unsafe { asm!("ld2 {{ v0.h, v1.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    int16x4x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld2_lane_s32<const LANE: i32>(a: *const i32, b: int32x2x2_t) -> int32x2x2_t {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    let r0: int32x2_t;
    let r1: int32x2_t;
    unsafe { asm!("ld2 {{ v0.s, v1.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    int32x2x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld2_lane_s64<const LANE: i32>(a: *const i64, b: int64x1x2_t) -> int64x1x2_t {
    const { assert!(LANE >= 0 && LANE <= 0, "LANE must be in 0..=0") };
    let r0: int64x1_t;
    let r1: int64x1_t;
    unsafe { asm!("ld2 {{ v0.d, v1.d }}[0], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, options(readonly, nostack, preserves_flags)) };
    int64x1x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld2_lane_s8<const LANE: i32>(a: *const i8, b: int8x8x2_t) -> int8x8x2_t {
    const { assert!(LANE >= 0 && LANE <= 7, "LANE must be in 0..=7") };
    let r0: int8x8_t;
    let r1: int8x8_t;
    unsafe { asm!("ld2 {{ v0.b, v1.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    int8x8x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld2_lane_u16<const LANE: i32>(a: *const u16, b: uint16x4x2_t) -> uint16x4x2_t {
    const { assert!(LANE >= 0 && LANE <= 3, "LANE must be in 0..=3") };
    let r0: uint16x4_t;
    let r1: uint16x4_t;
    unsafe { asm!("ld2 {{ v0.h, v1.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    uint16x4x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld2_lane_u32<const LANE: i32>(a: *const u32, b: uint32x2x2_t) -> uint32x2x2_t {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    let r0: uint32x2_t;
    let r1: uint32x2_t;
    unsafe { asm!("ld2 {{ v0.s, v1.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    uint32x2x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld2_lane_u64<const LANE: i32>(a: *const u64, b: uint64x1x2_t) -> uint64x1x2_t {
    const { assert!(LANE >= 0 && LANE <= 0, "LANE must be in 0..=0") };
    let r0: uint64x1_t;
    let r1: uint64x1_t;
    unsafe { asm!("ld2 {{ v0.d, v1.d }}[0], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, options(readonly, nostack, preserves_flags)) };
    uint64x1x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld2_lane_u8<const LANE: i32>(a: *const u8, b: uint8x8x2_t) -> uint8x8x2_t {
    const { assert!(LANE >= 0 && LANE <= 7, "LANE must be in 0..=7") };
    let r0: uint8x8_t;
    let r1: uint8x8_t;
    unsafe { asm!("ld2 {{ v0.b, v1.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    uint8x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2_p16(a: *const u16) -> poly16x4x2_t {
    let r0: poly16x4_t;
    let r1: poly16x4_t;
    unsafe { asm!("ld2 {{ v0.4h, v1.4h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    poly16x4x2_t(r0, r1)
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vld2_p64(a: *const u64) -> poly64x1x2_t {
    let r0: poly64x1_t;
    let r1: poly64x1_t;
    unsafe { asm!("ld1 {{ v0.1d, v1.1d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    poly64x1x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2_p8(a: *const u8) -> poly8x8x2_t {
    let r0: poly8x8_t;
    let r1: poly8x8_t;
    unsafe { asm!("ld2 {{ v0.8b, v1.8b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    poly8x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2_s16(a: *const i16) -> int16x4x2_t {
    let r0: int16x4_t;
    let r1: int16x4_t;
    unsafe { asm!("ld2 {{ v0.4h, v1.4h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    int16x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2_s32(a: *const i32) -> int32x2x2_t {
    let r0: int32x2_t;
    let r1: int32x2_t;
    unsafe { asm!("ld2 {{ v0.2s, v1.2s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    int32x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2_s64(a: *const i64) -> int64x1x2_t {
    let r0: int64x1_t;
    let r1: int64x1_t;
    unsafe { asm!("ld1 {{ v0.1d, v1.1d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    int64x1x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2_s8(a: *const i8) -> int8x8x2_t {
    let r0: int8x8_t;
    let r1: int8x8_t;
    unsafe { asm!("ld2 {{ v0.8b, v1.8b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    int8x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2_u16(a: *const u16) -> uint16x4x2_t {
    let r0: uint16x4_t;
    let r1: uint16x4_t;
    unsafe { asm!("ld2 {{ v0.4h, v1.4h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    uint16x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2_u32(a: *const u32) -> uint32x2x2_t {
    let r0: uint32x2_t;
    let r1: uint32x2_t;
    unsafe { asm!("ld2 {{ v0.2s, v1.2s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    uint32x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2_u64(a: *const u64) -> uint64x1x2_t {
    let r0: uint64x1_t;
    let r1: uint64x1_t;
    unsafe { asm!("ld1 {{ v0.1d, v1.1d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    uint64x1x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2_u8(a: *const u8) -> uint8x8x2_t {
    let r0: uint8x8_t;
    let r1: uint8x8_t;
    unsafe { asm!("ld2 {{ v0.8b, v1.8b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    uint8x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2q_dup_f32(a: *const f32) -> float32x4x2_t {
    let r0: float32x4_t;
    let r1: float32x4_t;
    unsafe { asm!("ld2r {{ v0.4s, v1.4s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    float32x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2q_dup_f64(a: *const f64) -> float64x2x2_t {
    let r0: float64x2_t;
    let r1: float64x2_t;
    unsafe { asm!("ld2r {{ v0.2d, v1.2d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    float64x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2q_dup_p16(a: *const u16) -> poly16x8x2_t {
    let r0: poly16x8_t;
    let r1: poly16x8_t;
    unsafe { asm!("ld2r {{ v0.8h, v1.8h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    poly16x8x2_t(r0, r1)
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vld2q_dup_p64(a: *const u64) -> poly64x2x2_t {
    let r0: poly64x2_t;
    let r1: poly64x2_t;
    unsafe { asm!("ld2r {{ v0.2d, v1.2d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    poly64x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2q_dup_p8(a: *const u8) -> poly8x16x2_t {
    let r0: poly8x16_t;
    let r1: poly8x16_t;
    unsafe { asm!("ld2r {{ v0.16b, v1.16b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    poly8x16x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2q_dup_s16(a: *const i16) -> int16x8x2_t {
    let r0: int16x8_t;
    let r1: int16x8_t;
    unsafe { asm!("ld2r {{ v0.8h, v1.8h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    int16x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2q_dup_s32(a: *const i32) -> int32x4x2_t {
    let r0: int32x4_t;
    let r1: int32x4_t;
    unsafe { asm!("ld2r {{ v0.4s, v1.4s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    int32x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2q_dup_s64(a: *const i64) -> int64x2x2_t {
    let r0: int64x2_t;
    let r1: int64x2_t;
    unsafe { asm!("ld2r {{ v0.2d, v1.2d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    int64x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2q_dup_s8(a: *const i8) -> int8x16x2_t {
    let r0: int8x16_t;
    let r1: int8x16_t;
    unsafe { asm!("ld2r {{ v0.16b, v1.16b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    int8x16x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2q_dup_u16(a: *const u16) -> uint16x8x2_t {
    let r0: uint16x8_t;
    let r1: uint16x8_t;
    unsafe { asm!("ld2r {{ v0.8h, v1.8h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    uint16x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2q_dup_u32(a: *const u32) -> uint32x4x2_t {
    let r0: uint32x4_t;
    let r1: uint32x4_t;
    unsafe { asm!("ld2r {{ v0.4s, v1.4s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    uint32x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2q_dup_u64(a: *const u64) -> uint64x2x2_t {
    let r0: uint64x2_t;
    let r1: uint64x2_t;
    unsafe { asm!("ld2r {{ v0.2d, v1.2d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    uint64x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2q_dup_u8(a: *const u8) -> uint8x16x2_t {
    let r0: uint8x16_t;
    let r1: uint8x16_t;
    unsafe { asm!("ld2r {{ v0.16b, v1.16b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    uint8x16x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2q_f32(a: *const f32) -> float32x4x2_t {
    let r0: float32x4_t;
    let r1: float32x4_t;
    unsafe { asm!("ld2 {{ v0.4s, v1.4s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    float32x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2q_f64(a: *const f64) -> float64x2x2_t {
    let r0: float64x2_t;
    let r1: float64x2_t;
    unsafe { asm!("ld2 {{ v0.2d, v1.2d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    float64x2x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld2q_lane_f32<const LANE: i32>(a: *const f32, b: float32x4x2_t) -> float32x4x2_t {
    let r0: float32x4_t;
    let r1: float32x4_t;
    unsafe { asm!("ld2 {{ v0.s, v1.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    float32x4x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld2q_lane_f64<const LANE: i32>(a: *const f64, b: float64x2x2_t) -> float64x2x2_t {
    let r0: float64x2_t;
    let r1: float64x2_t;
    unsafe { asm!("ld2 {{ v0.d, v1.d }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    float64x2x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld2q_lane_p16<const LANE: i32>(a: *const u16, b: poly16x8x2_t) -> poly16x8x2_t {
    let r0: poly16x8_t;
    let r1: poly16x8_t;
    unsafe { asm!("ld2 {{ v0.h, v1.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    poly16x8x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,aes")]
pub unsafe fn vld2q_lane_p64<const LANE: i32>(a: *const u64, b: poly64x2x2_t) -> poly64x2x2_t {
    let r0: poly64x2_t;
    let r1: poly64x2_t;
    unsafe { asm!("ld2 {{ v0.d, v1.d }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    poly64x2x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld2q_lane_p8<const LANE: i32>(a: *const u8, b: poly8x16x2_t) -> poly8x16x2_t {
    let r0: poly8x16_t;
    let r1: poly8x16_t;
    unsafe { asm!("ld2 {{ v0.b, v1.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    poly8x16x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld2q_lane_s16<const LANE: i32>(a: *const i16, b: int16x8x2_t) -> int16x8x2_t {
    let r0: int16x8_t;
    let r1: int16x8_t;
    unsafe { asm!("ld2 {{ v0.h, v1.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    int16x8x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld2q_lane_s32<const LANE: i32>(a: *const i32, b: int32x4x2_t) -> int32x4x2_t {
    let r0: int32x4_t;
    let r1: int32x4_t;
    unsafe { asm!("ld2 {{ v0.s, v1.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    int32x4x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld2q_lane_s64<const LANE: i32>(a: *const i64, b: int64x2x2_t) -> int64x2x2_t {
    let r0: int64x2_t;
    let r1: int64x2_t;
    unsafe { asm!("ld2 {{ v0.d, v1.d }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    int64x2x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld2q_lane_s8<const LANE: i32>(a: *const i8, b: int8x16x2_t) -> int8x16x2_t {
    let r0: int8x16_t;
    let r1: int8x16_t;
    unsafe { asm!("ld2 {{ v0.b, v1.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    int8x16x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld2q_lane_u16<const LANE: i32>(a: *const u16, b: uint16x8x2_t) -> uint16x8x2_t {
    let r0: uint16x8_t;
    let r1: uint16x8_t;
    unsafe { asm!("ld2 {{ v0.h, v1.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    uint16x8x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld2q_lane_u32<const LANE: i32>(a: *const u32, b: uint32x4x2_t) -> uint32x4x2_t {
    let r0: uint32x4_t;
    let r1: uint32x4_t;
    unsafe { asm!("ld2 {{ v0.s, v1.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    uint32x4x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld2q_lane_u64<const LANE: i32>(a: *const u64, b: uint64x2x2_t) -> uint64x2x2_t {
    let r0: uint64x2_t;
    let r1: uint64x2_t;
    unsafe { asm!("ld2 {{ v0.d, v1.d }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    uint64x2x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld2q_lane_u8<const LANE: i32>(a: *const u8, b: uint8x16x2_t) -> uint8x16x2_t {
    let r0: uint8x16_t;
    let r1: uint8x16_t;
    unsafe { asm!("ld2 {{ v0.b, v1.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    uint8x16x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2q_p16(a: *const u16) -> poly16x8x2_t {
    let r0: poly16x8_t;
    let r1: poly16x8_t;
    unsafe { asm!("ld2 {{ v0.8h, v1.8h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    poly16x8x2_t(r0, r1)
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vld2q_p64(a: *const u64) -> poly64x2x2_t {
    let r0: poly64x2_t;
    let r1: poly64x2_t;
    unsafe { asm!("ld2 {{ v0.2d, v1.2d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    poly64x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2q_p8(a: *const u8) -> poly8x16x2_t {
    let r0: poly8x16_t;
    let r1: poly8x16_t;
    unsafe { asm!("ld2 {{ v0.16b, v1.16b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    poly8x16x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2q_s16(a: *const i16) -> int16x8x2_t {
    let r0: int16x8_t;
    let r1: int16x8_t;
    unsafe { asm!("ld2 {{ v0.8h, v1.8h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    int16x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2q_s32(a: *const i32) -> int32x4x2_t {
    let r0: int32x4_t;
    let r1: int32x4_t;
    unsafe { asm!("ld2 {{ v0.4s, v1.4s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    int32x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2q_s64(a: *const i64) -> int64x2x2_t {
    let r0: int64x2_t;
    let r1: int64x2_t;
    unsafe { asm!("ld2 {{ v0.2d, v1.2d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    int64x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2q_s8(a: *const i8) -> int8x16x2_t {
    let r0: int8x16_t;
    let r1: int8x16_t;
    unsafe { asm!("ld2 {{ v0.16b, v1.16b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    int8x16x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2q_u16(a: *const u16) -> uint16x8x2_t {
    let r0: uint16x8_t;
    let r1: uint16x8_t;
    unsafe { asm!("ld2 {{ v0.8h, v1.8h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    uint16x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2q_u32(a: *const u32) -> uint32x4x2_t {
    let r0: uint32x4_t;
    let r1: uint32x4_t;
    unsafe { asm!("ld2 {{ v0.4s, v1.4s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    uint32x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2q_u64(a: *const u64) -> uint64x2x2_t {
    let r0: uint64x2_t;
    let r1: uint64x2_t;
    unsafe { asm!("ld2 {{ v0.2d, v1.2d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    uint64x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld2q_u8(a: *const u8) -> uint8x16x2_t {
    let r0: uint8x16_t;
    let r1: uint8x16_t;
    unsafe { asm!("ld2 {{ v0.16b, v1.16b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, options(readonly, nostack, preserves_flags)) };
    uint8x16x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3_dup_f32(a: *const f32) -> float32x2x3_t {
    let r0: float32x2_t;
    let r1: float32x2_t;
    let r2: float32x2_t;
    unsafe { asm!("ld3r {{ v0.2s, v1.2s, v2.2s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    float32x2x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3_dup_f64(a: *const f64) -> float64x1x3_t {
    let r0: float64x1_t;
    let r1: float64x1_t;
    let r2: float64x1_t;
    unsafe { asm!("ld3r {{ v0.1d, v1.1d, v2.1d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    float64x1x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3_dup_p16(a: *const u16) -> poly16x4x3_t {
    let r0: poly16x4_t;
    let r1: poly16x4_t;
    let r2: poly16x4_t;
    unsafe { asm!("ld3r {{ v0.4h, v1.4h, v2.4h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    poly16x4x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vld3_dup_p64(a: *const u64) -> poly64x1x3_t {
    let r0: poly64x1_t;
    let r1: poly64x1_t;
    let r2: poly64x1_t;
    unsafe { asm!("ld3r {{ v0.1d, v1.1d, v2.1d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    poly64x1x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3_dup_p8(a: *const u8) -> poly8x8x3_t {
    let r0: poly8x8_t;
    let r1: poly8x8_t;
    let r2: poly8x8_t;
    unsafe { asm!("ld3r {{ v0.8b, v1.8b, v2.8b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    poly8x8x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3_dup_s16(a: *const i16) -> int16x4x3_t {
    let r0: int16x4_t;
    let r1: int16x4_t;
    let r2: int16x4_t;
    unsafe { asm!("ld3r {{ v0.4h, v1.4h, v2.4h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    int16x4x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3_dup_s32(a: *const i32) -> int32x2x3_t {
    let r0: int32x2_t;
    let r1: int32x2_t;
    let r2: int32x2_t;
    unsafe { asm!("ld3r {{ v0.2s, v1.2s, v2.2s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    int32x2x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3_dup_s64(a: *const i64) -> int64x1x3_t {
    let r0: int64x1_t;
    let r1: int64x1_t;
    let r2: int64x1_t;
    unsafe { asm!("ld3r {{ v0.1d, v1.1d, v2.1d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    int64x1x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3_dup_s8(a: *const i8) -> int8x8x3_t {
    let r0: int8x8_t;
    let r1: int8x8_t;
    let r2: int8x8_t;
    unsafe { asm!("ld3r {{ v0.8b, v1.8b, v2.8b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    int8x8x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3_dup_u16(a: *const u16) -> uint16x4x3_t {
    let r0: uint16x4_t;
    let r1: uint16x4_t;
    let r2: uint16x4_t;
    unsafe { asm!("ld3r {{ v0.4h, v1.4h, v2.4h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    uint16x4x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3_dup_u32(a: *const u32) -> uint32x2x3_t {
    let r0: uint32x2_t;
    let r1: uint32x2_t;
    let r2: uint32x2_t;
    unsafe { asm!("ld3r {{ v0.2s, v1.2s, v2.2s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    uint32x2x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3_dup_u64(a: *const u64) -> uint64x1x3_t {
    let r0: uint64x1_t;
    let r1: uint64x1_t;
    let r2: uint64x1_t;
    unsafe { asm!("ld3r {{ v0.1d, v1.1d, v2.1d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    uint64x1x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3_dup_u8(a: *const u8) -> uint8x8x3_t {
    let r0: uint8x8_t;
    let r1: uint8x8_t;
    let r2: uint8x8_t;
    unsafe { asm!("ld3r {{ v0.8b, v1.8b, v2.8b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    uint8x8x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3_f32(a: *const f32) -> float32x2x3_t {
    let r0: float32x2_t;
    let r1: float32x2_t;
    let r2: float32x2_t;
    unsafe { asm!("ld3 {{ v0.2s, v1.2s, v2.2s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    float32x2x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3_f64(a: *const f64) -> float64x1x3_t {
    let r0: float64x1_t;
    let r1: float64x1_t;
    let r2: float64x1_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldr {v2:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    float64x1x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld3_lane_f32<const LANE: i32>(a: *const f32, b: float32x2x3_t) -> float32x2x3_t {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    let r0: float32x2_t;
    let r1: float32x2_t;
    let r2: float32x2_t;
    unsafe { asm!("ld3 {{ v0.s, v1.s, v2.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    float32x2x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld3_lane_f64<const LANE: i32>(a: *const f64, b: float64x1x3_t) -> float64x1x3_t {
    const { assert!(LANE >= 0 && LANE <= 0, "LANE must be in 0..=0") };
    let r0: float64x1_t;
    let r1: float64x1_t;
    let r2: float64x1_t;
    unsafe { asm!("ld3 {{ v0.d, v1.d, v2.d }}[0], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, options(readonly, nostack, preserves_flags)) };
    float64x1x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld3_lane_p16<const LANE: i32>(a: *const u16, b: poly16x4x3_t) -> poly16x4x3_t {
    const { assert!(LANE >= 0 && LANE <= 3, "LANE must be in 0..=3") };
    let r0: poly16x4_t;
    let r1: poly16x4_t;
    let r2: poly16x4_t;
    unsafe { asm!("ld3 {{ v0.h, v1.h, v2.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    poly16x4x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,aes")]
pub unsafe fn vld3_lane_p64<const LANE: i32>(a: *const u64, b: poly64x1x3_t) -> poly64x1x3_t {
    const { assert!(LANE >= 0 && LANE <= 0, "LANE must be in 0..=0") };
    let r0: poly64x1_t;
    let r1: poly64x1_t;
    let r2: poly64x1_t;
    unsafe { asm!("ld3 {{ v0.d, v1.d, v2.d }}[0], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, options(readonly, nostack, preserves_flags)) };
    poly64x1x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld3_lane_p8<const LANE: i32>(a: *const u8, b: poly8x8x3_t) -> poly8x8x3_t {
    const { assert!(LANE >= 0 && LANE <= 7, "LANE must be in 0..=7") };
    let r0: poly8x8_t;
    let r1: poly8x8_t;
    let r2: poly8x8_t;
    unsafe { asm!("ld3 {{ v0.b, v1.b, v2.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    poly8x8x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld3_lane_s16<const LANE: i32>(a: *const i16, b: int16x4x3_t) -> int16x4x3_t {
    const { assert!(LANE >= 0 && LANE <= 3, "LANE must be in 0..=3") };
    let r0: int16x4_t;
    let r1: int16x4_t;
    let r2: int16x4_t;
    unsafe { asm!("ld3 {{ v0.h, v1.h, v2.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    int16x4x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld3_lane_s32<const LANE: i32>(a: *const i32, b: int32x2x3_t) -> int32x2x3_t {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    let r0: int32x2_t;
    let r1: int32x2_t;
    let r2: int32x2_t;
    unsafe { asm!("ld3 {{ v0.s, v1.s, v2.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    int32x2x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld3_lane_s64<const LANE: i32>(a: *const i64, b: int64x1x3_t) -> int64x1x3_t {
    const { assert!(LANE >= 0 && LANE <= 0, "LANE must be in 0..=0") };
    let r0: int64x1_t;
    let r1: int64x1_t;
    let r2: int64x1_t;
    unsafe { asm!("ld3 {{ v0.d, v1.d, v2.d }}[0], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, options(readonly, nostack, preserves_flags)) };
    int64x1x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld3_lane_s8<const LANE: i32>(a: *const i8, b: int8x8x3_t) -> int8x8x3_t {
    const { assert!(LANE >= 0 && LANE <= 7, "LANE must be in 0..=7") };
    let r0: int8x8_t;
    let r1: int8x8_t;
    let r2: int8x8_t;
    unsafe { asm!("ld3 {{ v0.b, v1.b, v2.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    int8x8x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld3_lane_u16<const LANE: i32>(a: *const u16, b: uint16x4x3_t) -> uint16x4x3_t {
    const { assert!(LANE >= 0 && LANE <= 3, "LANE must be in 0..=3") };
    let r0: uint16x4_t;
    let r1: uint16x4_t;
    let r2: uint16x4_t;
    unsafe { asm!("ld3 {{ v0.h, v1.h, v2.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    uint16x4x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld3_lane_u32<const LANE: i32>(a: *const u32, b: uint32x2x3_t) -> uint32x2x3_t {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    let r0: uint32x2_t;
    let r1: uint32x2_t;
    let r2: uint32x2_t;
    unsafe { asm!("ld3 {{ v0.s, v1.s, v2.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    uint32x2x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld3_lane_u64<const LANE: i32>(a: *const u64, b: uint64x1x3_t) -> uint64x1x3_t {
    const { assert!(LANE >= 0 && LANE <= 0, "LANE must be in 0..=0") };
    let r0: uint64x1_t;
    let r1: uint64x1_t;
    let r2: uint64x1_t;
    unsafe { asm!("ld3 {{ v0.d, v1.d, v2.d }}[0], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, options(readonly, nostack, preserves_flags)) };
    uint64x1x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld3_lane_u8<const LANE: i32>(a: *const u8, b: uint8x8x3_t) -> uint8x8x3_t {
    const { assert!(LANE >= 0 && LANE <= 7, "LANE must be in 0..=7") };
    let r0: uint8x8_t;
    let r1: uint8x8_t;
    let r2: uint8x8_t;
    unsafe { asm!("ld3 {{ v0.b, v1.b, v2.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    uint8x8x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3_p16(a: *const u16) -> poly16x4x3_t {
    let r0: poly16x4_t;
    let r1: poly16x4_t;
    let r2: poly16x4_t;
    unsafe { asm!("ld3 {{ v0.4h, v1.4h, v2.4h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    poly16x4x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vld3_p64(a: *const u64) -> poly64x1x3_t {
    let r0: poly64x1_t;
    let r1: poly64x1_t;
    let r2: poly64x1_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldr {v2:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    poly64x1x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3_p8(a: *const u8) -> poly8x8x3_t {
    let r0: poly8x8_t;
    let r1: poly8x8_t;
    let r2: poly8x8_t;
    unsafe { asm!("ld3 {{ v0.8b, v1.8b, v2.8b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    poly8x8x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3_s16(a: *const i16) -> int16x4x3_t {
    let r0: int16x4_t;
    let r1: int16x4_t;
    let r2: int16x4_t;
    unsafe { asm!("ld3 {{ v0.4h, v1.4h, v2.4h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    int16x4x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3_s32(a: *const i32) -> int32x2x3_t {
    let r0: int32x2_t;
    let r1: int32x2_t;
    let r2: int32x2_t;
    unsafe { asm!("ld3 {{ v0.2s, v1.2s, v2.2s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    int32x2x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3_s64(a: *const i64) -> int64x1x3_t {
    let r0: int64x1_t;
    let r1: int64x1_t;
    let r2: int64x1_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldr {v2:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    int64x1x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3_s8(a: *const i8) -> int8x8x3_t {
    let r0: int8x8_t;
    let r1: int8x8_t;
    let r2: int8x8_t;
    unsafe { asm!("ld3 {{ v0.8b, v1.8b, v2.8b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    int8x8x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3_u16(a: *const u16) -> uint16x4x3_t {
    let r0: uint16x4_t;
    let r1: uint16x4_t;
    let r2: uint16x4_t;
    unsafe { asm!("ld3 {{ v0.4h, v1.4h, v2.4h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    uint16x4x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3_u32(a: *const u32) -> uint32x2x3_t {
    let r0: uint32x2_t;
    let r1: uint32x2_t;
    let r2: uint32x2_t;
    unsafe { asm!("ld3 {{ v0.2s, v1.2s, v2.2s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    uint32x2x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3_u64(a: *const u64) -> uint64x1x3_t {
    let r0: uint64x1_t;
    let r1: uint64x1_t;
    let r2: uint64x1_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldr {v2:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, options(readonly, nostack, preserves_flags)) };
    uint64x1x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3_u8(a: *const u8) -> uint8x8x3_t {
    let r0: uint8x8_t;
    let r1: uint8x8_t;
    let r2: uint8x8_t;
    unsafe { asm!("ld3 {{ v0.8b, v1.8b, v2.8b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    uint8x8x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3q_dup_f32(a: *const f32) -> float32x4x3_t {
    let r0: float32x4_t;
    let r1: float32x4_t;
    let r2: float32x4_t;
    unsafe { asm!("ld3r {{ v0.4s, v1.4s, v2.4s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    float32x4x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3q_dup_f64(a: *const f64) -> float64x2x3_t {
    let r0: float64x2_t;
    let r1: float64x2_t;
    let r2: float64x2_t;
    unsafe { asm!("ld3r {{ v0.2d, v1.2d, v2.2d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    float64x2x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3q_dup_p16(a: *const u16) -> poly16x8x3_t {
    let r0: poly16x8_t;
    let r1: poly16x8_t;
    let r2: poly16x8_t;
    unsafe { asm!("ld3r {{ v0.8h, v1.8h, v2.8h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    poly16x8x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vld3q_dup_p64(a: *const u64) -> poly64x2x3_t {
    let r0: poly64x2_t;
    let r1: poly64x2_t;
    let r2: poly64x2_t;
    unsafe { asm!("ld3r {{ v0.2d, v1.2d, v2.2d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    poly64x2x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3q_dup_p8(a: *const u8) -> poly8x16x3_t {
    let r0: poly8x16_t;
    let r1: poly8x16_t;
    let r2: poly8x16_t;
    unsafe { asm!("ld3r {{ v0.16b, v1.16b, v2.16b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    poly8x16x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3q_dup_s16(a: *const i16) -> int16x8x3_t {
    let r0: int16x8_t;
    let r1: int16x8_t;
    let r2: int16x8_t;
    unsafe { asm!("ld3r {{ v0.8h, v1.8h, v2.8h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    int16x8x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3q_dup_s32(a: *const i32) -> int32x4x3_t {
    let r0: int32x4_t;
    let r1: int32x4_t;
    let r2: int32x4_t;
    unsafe { asm!("ld3r {{ v0.4s, v1.4s, v2.4s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    int32x4x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3q_dup_s64(a: *const i64) -> int64x2x3_t {
    let r0: int64x2_t;
    let r1: int64x2_t;
    let r2: int64x2_t;
    unsafe { asm!("ld3r {{ v0.2d, v1.2d, v2.2d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    int64x2x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3q_dup_s8(a: *const i8) -> int8x16x3_t {
    let r0: int8x16_t;
    let r1: int8x16_t;
    let r2: int8x16_t;
    unsafe { asm!("ld3r {{ v0.16b, v1.16b, v2.16b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    int8x16x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3q_dup_u16(a: *const u16) -> uint16x8x3_t {
    let r0: uint16x8_t;
    let r1: uint16x8_t;
    let r2: uint16x8_t;
    unsafe { asm!("ld3r {{ v0.8h, v1.8h, v2.8h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    uint16x8x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3q_dup_u32(a: *const u32) -> uint32x4x3_t {
    let r0: uint32x4_t;
    let r1: uint32x4_t;
    let r2: uint32x4_t;
    unsafe { asm!("ld3r {{ v0.4s, v1.4s, v2.4s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    uint32x4x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3q_dup_u64(a: *const u64) -> uint64x2x3_t {
    let r0: uint64x2_t;
    let r1: uint64x2_t;
    let r2: uint64x2_t;
    unsafe { asm!("ld3r {{ v0.2d, v1.2d, v2.2d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    uint64x2x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3q_dup_u8(a: *const u8) -> uint8x16x3_t {
    let r0: uint8x16_t;
    let r1: uint8x16_t;
    let r2: uint8x16_t;
    unsafe { asm!("ld3r {{ v0.16b, v1.16b, v2.16b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    uint8x16x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3q_f32(a: *const f32) -> float32x4x3_t {
    let r0: float32x4_t;
    let r1: float32x4_t;
    let r2: float32x4_t;
    unsafe { asm!("ld3 {{ v0.4s, v1.4s, v2.4s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    float32x4x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3q_f64(a: *const f64) -> float64x2x3_t {
    let r0: float64x2_t;
    let r1: float64x2_t;
    let r2: float64x2_t;
    unsafe { asm!("ld3 {{ v0.2d, v1.2d, v2.2d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    float64x2x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld3q_lane_f32<const LANE: i32>(a: *const f32, b: float32x4x3_t) -> float32x4x3_t {
    let r0: float32x4_t;
    let r1: float32x4_t;
    let r2: float32x4_t;
    unsafe { asm!("ld3 {{ v0.s, v1.s, v2.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    float32x4x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld3q_lane_f64<const LANE: i32>(a: *const f64, b: float64x2x3_t) -> float64x2x3_t {
    let r0: float64x2_t;
    let r1: float64x2_t;
    let r2: float64x2_t;
    unsafe { asm!("ld3 {{ v0.d, v1.d, v2.d }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    float64x2x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld3q_lane_p16<const LANE: i32>(a: *const u16, b: poly16x8x3_t) -> poly16x8x3_t {
    let r0: poly16x8_t;
    let r1: poly16x8_t;
    let r2: poly16x8_t;
    unsafe { asm!("ld3 {{ v0.h, v1.h, v2.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    poly16x8x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,aes")]
pub unsafe fn vld3q_lane_p64<const LANE: i32>(a: *const u64, b: poly64x2x3_t) -> poly64x2x3_t {
    let r0: poly64x2_t;
    let r1: poly64x2_t;
    let r2: poly64x2_t;
    unsafe { asm!("ld3 {{ v0.d, v1.d, v2.d }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    poly64x2x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld3q_lane_p8<const LANE: i32>(a: *const u8, b: poly8x16x3_t) -> poly8x16x3_t {
    let r0: poly8x16_t;
    let r1: poly8x16_t;
    let r2: poly8x16_t;
    unsafe { asm!("ld3 {{ v0.b, v1.b, v2.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    poly8x16x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld3q_lane_s16<const LANE: i32>(a: *const i16, b: int16x8x3_t) -> int16x8x3_t {
    let r0: int16x8_t;
    let r1: int16x8_t;
    let r2: int16x8_t;
    unsafe { asm!("ld3 {{ v0.h, v1.h, v2.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    int16x8x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld3q_lane_s32<const LANE: i32>(a: *const i32, b: int32x4x3_t) -> int32x4x3_t {
    let r0: int32x4_t;
    let r1: int32x4_t;
    let r2: int32x4_t;
    unsafe { asm!("ld3 {{ v0.s, v1.s, v2.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    int32x4x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld3q_lane_s64<const LANE: i32>(a: *const i64, b: int64x2x3_t) -> int64x2x3_t {
    let r0: int64x2_t;
    let r1: int64x2_t;
    let r2: int64x2_t;
    unsafe { asm!("ld3 {{ v0.d, v1.d, v2.d }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    int64x2x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld3q_lane_s8<const LANE: i32>(a: *const i8, b: int8x16x3_t) -> int8x16x3_t {
    let r0: int8x16_t;
    let r1: int8x16_t;
    let r2: int8x16_t;
    unsafe { asm!("ld3 {{ v0.b, v1.b, v2.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    int8x16x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld3q_lane_u16<const LANE: i32>(a: *const u16, b: uint16x8x3_t) -> uint16x8x3_t {
    let r0: uint16x8_t;
    let r1: uint16x8_t;
    let r2: uint16x8_t;
    unsafe { asm!("ld3 {{ v0.h, v1.h, v2.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    uint16x8x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld3q_lane_u32<const LANE: i32>(a: *const u32, b: uint32x4x3_t) -> uint32x4x3_t {
    let r0: uint32x4_t;
    let r1: uint32x4_t;
    let r2: uint32x4_t;
    unsafe { asm!("ld3 {{ v0.s, v1.s, v2.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    uint32x4x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld3q_lane_u64<const LANE: i32>(a: *const u64, b: uint64x2x3_t) -> uint64x2x3_t {
    let r0: uint64x2_t;
    let r1: uint64x2_t;
    let r2: uint64x2_t;
    unsafe { asm!("ld3 {{ v0.d, v1.d, v2.d }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    uint64x2x3_t(r0, r1, r2)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld3q_lane_u8<const LANE: i32>(a: *const u8, b: uint8x16x3_t) -> uint8x16x3_t {
    let r0: uint8x16_t;
    let r1: uint8x16_t;
    let r2: uint8x16_t;
    unsafe { asm!("ld3 {{ v0.b, v1.b, v2.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    uint8x16x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3q_p16(a: *const u16) -> poly16x8x3_t {
    let r0: poly16x8_t;
    let r1: poly16x8_t;
    let r2: poly16x8_t;
    unsafe { asm!("ld3 {{ v0.8h, v1.8h, v2.8h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    poly16x8x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vld3q_p64(a: *const u64) -> poly64x2x3_t {
    let r0: poly64x2_t;
    let r1: poly64x2_t;
    let r2: poly64x2_t;
    unsafe { asm!("ld3 {{ v0.2d, v1.2d, v2.2d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    poly64x2x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3q_p8(a: *const u8) -> poly8x16x3_t {
    let r0: poly8x16_t;
    let r1: poly8x16_t;
    let r2: poly8x16_t;
    unsafe { asm!("ld3 {{ v0.16b, v1.16b, v2.16b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    poly8x16x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3q_s16(a: *const i16) -> int16x8x3_t {
    let r0: int16x8_t;
    let r1: int16x8_t;
    let r2: int16x8_t;
    unsafe { asm!("ld3 {{ v0.8h, v1.8h, v2.8h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    int16x8x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3q_s32(a: *const i32) -> int32x4x3_t {
    let r0: int32x4_t;
    let r1: int32x4_t;
    let r2: int32x4_t;
    unsafe { asm!("ld3 {{ v0.4s, v1.4s, v2.4s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    int32x4x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3q_s64(a: *const i64) -> int64x2x3_t {
    let r0: int64x2_t;
    let r1: int64x2_t;
    let r2: int64x2_t;
    unsafe { asm!("ld3 {{ v0.2d, v1.2d, v2.2d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    int64x2x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3q_s8(a: *const i8) -> int8x16x3_t {
    let r0: int8x16_t;
    let r1: int8x16_t;
    let r2: int8x16_t;
    unsafe { asm!("ld3 {{ v0.16b, v1.16b, v2.16b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    int8x16x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3q_u16(a: *const u16) -> uint16x8x3_t {
    let r0: uint16x8_t;
    let r1: uint16x8_t;
    let r2: uint16x8_t;
    unsafe { asm!("ld3 {{ v0.8h, v1.8h, v2.8h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    uint16x8x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3q_u32(a: *const u32) -> uint32x4x3_t {
    let r0: uint32x4_t;
    let r1: uint32x4_t;
    let r2: uint32x4_t;
    unsafe { asm!("ld3 {{ v0.4s, v1.4s, v2.4s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    uint32x4x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3q_u64(a: *const u64) -> uint64x2x3_t {
    let r0: uint64x2_t;
    let r1: uint64x2_t;
    let r2: uint64x2_t;
    unsafe { asm!("ld3 {{ v0.2d, v1.2d, v2.2d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    uint64x2x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld3q_u8(a: *const u8) -> uint8x16x3_t {
    let r0: uint8x16_t;
    let r1: uint8x16_t;
    let r2: uint8x16_t;
    unsafe { asm!("ld3 {{ v0.16b, v1.16b, v2.16b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, options(readonly, nostack, preserves_flags)) };
    uint8x16x3_t(r0, r1, r2)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4_dup_f32(a: *const f32) -> float32x2x4_t {
    let r0: float32x2_t;
    let r1: float32x2_t;
    let r2: float32x2_t;
    let r3: float32x2_t;
    unsafe { asm!("ld4r {{ v0.2s, v1.2s, v2.2s, v3.2s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    float32x2x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4_dup_f64(a: *const f64) -> float64x1x4_t {
    let r0: float64x1_t;
    let r1: float64x1_t;
    let r2: float64x1_t;
    let r3: float64x1_t;
    unsafe { asm!("ld4r {{ v0.1d, v1.1d, v2.1d, v3.1d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    float64x1x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4_dup_p16(a: *const u16) -> poly16x4x4_t {
    let r0: poly16x4_t;
    let r1: poly16x4_t;
    let r2: poly16x4_t;
    let r3: poly16x4_t;
    unsafe { asm!("ld4r {{ v0.4h, v1.4h, v2.4h, v3.4h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    poly16x4x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vld4_dup_p64(a: *const u64) -> poly64x1x4_t {
    let r0: poly64x1_t;
    let r1: poly64x1_t;
    let r2: poly64x1_t;
    let r3: poly64x1_t;
    unsafe { asm!("ld4r {{ v0.1d, v1.1d, v2.1d, v3.1d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    poly64x1x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4_dup_p8(a: *const u8) -> poly8x8x4_t {
    let r0: poly8x8_t;
    let r1: poly8x8_t;
    let r2: poly8x8_t;
    let r3: poly8x8_t;
    unsafe { asm!("ld4r {{ v0.8b, v1.8b, v2.8b, v3.8b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    poly8x8x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4_dup_s16(a: *const i16) -> int16x4x4_t {
    let r0: int16x4_t;
    let r1: int16x4_t;
    let r2: int16x4_t;
    let r3: int16x4_t;
    unsafe { asm!("ld4r {{ v0.4h, v1.4h, v2.4h, v3.4h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    int16x4x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4_dup_s32(a: *const i32) -> int32x2x4_t {
    let r0: int32x2_t;
    let r1: int32x2_t;
    let r2: int32x2_t;
    let r3: int32x2_t;
    unsafe { asm!("ld4r {{ v0.2s, v1.2s, v2.2s, v3.2s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    int32x2x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4_dup_s64(a: *const i64) -> int64x1x4_t {
    let r0: int64x1_t;
    let r1: int64x1_t;
    let r2: int64x1_t;
    let r3: int64x1_t;
    unsafe { asm!("ld4r {{ v0.1d, v1.1d, v2.1d, v3.1d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    int64x1x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4_dup_s8(a: *const i8) -> int8x8x4_t {
    let r0: int8x8_t;
    let r1: int8x8_t;
    let r2: int8x8_t;
    let r3: int8x8_t;
    unsafe { asm!("ld4r {{ v0.8b, v1.8b, v2.8b, v3.8b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    int8x8x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4_dup_u16(a: *const u16) -> uint16x4x4_t {
    let r0: uint16x4_t;
    let r1: uint16x4_t;
    let r2: uint16x4_t;
    let r3: uint16x4_t;
    unsafe { asm!("ld4r {{ v0.4h, v1.4h, v2.4h, v3.4h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    uint16x4x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4_dup_u32(a: *const u32) -> uint32x2x4_t {
    let r0: uint32x2_t;
    let r1: uint32x2_t;
    let r2: uint32x2_t;
    let r3: uint32x2_t;
    unsafe { asm!("ld4r {{ v0.2s, v1.2s, v2.2s, v3.2s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    uint32x2x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4_dup_u64(a: *const u64) -> uint64x1x4_t {
    let r0: uint64x1_t;
    let r1: uint64x1_t;
    let r2: uint64x1_t;
    let r3: uint64x1_t;
    unsafe { asm!("ld4r {{ v0.1d, v1.1d, v2.1d, v3.1d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    uint64x1x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4_dup_u8(a: *const u8) -> uint8x8x4_t {
    let r0: uint8x8_t;
    let r1: uint8x8_t;
    let r2: uint8x8_t;
    let r3: uint8x8_t;
    unsafe { asm!("ld4r {{ v0.8b, v1.8b, v2.8b, v3.8b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    uint8x8x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4_f32(a: *const f32) -> float32x2x4_t {
    let r0: float32x2_t;
    let r1: float32x2_t;
    let r2: float32x2_t;
    let r3: float32x2_t;
    unsafe { asm!("ld4 {{ v0.2s, v1.2s, v2.2s, v3.2s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    float32x2x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4_f64(a: *const f64) -> float64x1x4_t {
    let r0: float64x1_t;
    let r1: float64x1_t;
    let r2: float64x1_t;
    let r3: float64x1_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldp {v2:d}, {v3:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    float64x1x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld4_lane_f32<const LANE: i32>(a: *const f32, b: float32x2x4_t) -> float32x2x4_t {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    let r0: float32x2_t;
    let r1: float32x2_t;
    let r2: float32x2_t;
    let r3: float32x2_t;
    unsafe { asm!("ld4 {{ v0.s, v1.s, v2.s, v3.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    float32x2x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld4_lane_f64<const LANE: i32>(a: *const f64, b: float64x1x4_t) -> float64x1x4_t {
    const { assert!(LANE >= 0 && LANE <= 0, "LANE must be in 0..=0") };
    let r0: float64x1_t;
    let r1: float64x1_t;
    let r2: float64x1_t;
    let r3: float64x1_t;
    unsafe { asm!("ld4 {{ v0.d, v1.d, v2.d, v3.d }}[0], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, options(readonly, nostack, preserves_flags)) };
    float64x1x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld4_lane_p16<const LANE: i32>(a: *const u16, b: poly16x4x4_t) -> poly16x4x4_t {
    const { assert!(LANE >= 0 && LANE <= 3, "LANE must be in 0..=3") };
    let r0: poly16x4_t;
    let r1: poly16x4_t;
    let r2: poly16x4_t;
    let r3: poly16x4_t;
    unsafe { asm!("ld4 {{ v0.h, v1.h, v2.h, v3.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    poly16x4x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,aes")]
pub unsafe fn vld4_lane_p64<const LANE: i32>(a: *const u64, b: poly64x1x4_t) -> poly64x1x4_t {
    const { assert!(LANE >= 0 && LANE <= 0, "LANE must be in 0..=0") };
    let r0: poly64x1_t;
    let r1: poly64x1_t;
    let r2: poly64x1_t;
    let r3: poly64x1_t;
    unsafe { asm!("ld4 {{ v0.d, v1.d, v2.d, v3.d }}[0], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, options(readonly, nostack, preserves_flags)) };
    poly64x1x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld4_lane_p8<const LANE: i32>(a: *const u8, b: poly8x8x4_t) -> poly8x8x4_t {
    const { assert!(LANE >= 0 && LANE <= 7, "LANE must be in 0..=7") };
    let r0: poly8x8_t;
    let r1: poly8x8_t;
    let r2: poly8x8_t;
    let r3: poly8x8_t;
    unsafe { asm!("ld4 {{ v0.b, v1.b, v2.b, v3.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    poly8x8x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld4_lane_s16<const LANE: i32>(a: *const i16, b: int16x4x4_t) -> int16x4x4_t {
    const { assert!(LANE >= 0 && LANE <= 3, "LANE must be in 0..=3") };
    let r0: int16x4_t;
    let r1: int16x4_t;
    let r2: int16x4_t;
    let r3: int16x4_t;
    unsafe { asm!("ld4 {{ v0.h, v1.h, v2.h, v3.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    int16x4x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld4_lane_s32<const LANE: i32>(a: *const i32, b: int32x2x4_t) -> int32x2x4_t {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    let r0: int32x2_t;
    let r1: int32x2_t;
    let r2: int32x2_t;
    let r3: int32x2_t;
    unsafe { asm!("ld4 {{ v0.s, v1.s, v2.s, v3.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    int32x2x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld4_lane_s64<const LANE: i32>(a: *const i64, b: int64x1x4_t) -> int64x1x4_t {
    const { assert!(LANE >= 0 && LANE <= 0, "LANE must be in 0..=0") };
    let r0: int64x1_t;
    let r1: int64x1_t;
    let r2: int64x1_t;
    let r3: int64x1_t;
    unsafe { asm!("ld4 {{ v0.d, v1.d, v2.d, v3.d }}[0], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, options(readonly, nostack, preserves_flags)) };
    int64x1x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld4_lane_s8<const LANE: i32>(a: *const i8, b: int8x8x4_t) -> int8x8x4_t {
    const { assert!(LANE >= 0 && LANE <= 7, "LANE must be in 0..=7") };
    let r0: int8x8_t;
    let r1: int8x8_t;
    let r2: int8x8_t;
    let r3: int8x8_t;
    unsafe { asm!("ld4 {{ v0.b, v1.b, v2.b, v3.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    int8x8x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld4_lane_u16<const LANE: i32>(a: *const u16, b: uint16x4x4_t) -> uint16x4x4_t {
    const { assert!(LANE >= 0 && LANE <= 3, "LANE must be in 0..=3") };
    let r0: uint16x4_t;
    let r1: uint16x4_t;
    let r2: uint16x4_t;
    let r3: uint16x4_t;
    unsafe { asm!("ld4 {{ v0.h, v1.h, v2.h, v3.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    uint16x4x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld4_lane_u32<const LANE: i32>(a: *const u32, b: uint32x2x4_t) -> uint32x2x4_t {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    let r0: uint32x2_t;
    let r1: uint32x2_t;
    let r2: uint32x2_t;
    let r3: uint32x2_t;
    unsafe { asm!("ld4 {{ v0.s, v1.s, v2.s, v3.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    uint32x2x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld4_lane_u64<const LANE: i32>(a: *const u64, b: uint64x1x4_t) -> uint64x1x4_t {
    const { assert!(LANE >= 0 && LANE <= 0, "LANE must be in 0..=0") };
    let r0: uint64x1_t;
    let r1: uint64x1_t;
    let r2: uint64x1_t;
    let r3: uint64x1_t;
    unsafe { asm!("ld4 {{ v0.d, v1.d, v2.d, v3.d }}[0], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, options(readonly, nostack, preserves_flags)) };
    uint64x1x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld4_lane_u8<const LANE: i32>(a: *const u8, b: uint8x8x4_t) -> uint8x8x4_t {
    const { assert!(LANE >= 0 && LANE <= 7, "LANE must be in 0..=7") };
    let r0: uint8x8_t;
    let r1: uint8x8_t;
    let r2: uint8x8_t;
    let r3: uint8x8_t;
    unsafe { asm!("ld4 {{ v0.b, v1.b, v2.b, v3.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    uint8x8x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4_p16(a: *const u16) -> poly16x4x4_t {
    let r0: poly16x4_t;
    let r1: poly16x4_t;
    let r2: poly16x4_t;
    let r3: poly16x4_t;
    unsafe { asm!("ld4 {{ v0.4h, v1.4h, v2.4h, v3.4h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    poly16x4x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vld4_p64(a: *const u64) -> poly64x1x4_t {
    let r0: poly64x1_t;
    let r1: poly64x1_t;
    let r2: poly64x1_t;
    let r3: poly64x1_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldp {v2:d}, {v3:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    poly64x1x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4_p8(a: *const u8) -> poly8x8x4_t {
    let r0: poly8x8_t;
    let r1: poly8x8_t;
    let r2: poly8x8_t;
    let r3: poly8x8_t;
    unsafe { asm!("ld4 {{ v0.8b, v1.8b, v2.8b, v3.8b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    poly8x8x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4_s16(a: *const i16) -> int16x4x4_t {
    let r0: int16x4_t;
    let r1: int16x4_t;
    let r2: int16x4_t;
    let r3: int16x4_t;
    unsafe { asm!("ld4 {{ v0.4h, v1.4h, v2.4h, v3.4h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    int16x4x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4_s32(a: *const i32) -> int32x2x4_t {
    let r0: int32x2_t;
    let r1: int32x2_t;
    let r2: int32x2_t;
    let r3: int32x2_t;
    unsafe { asm!("ld4 {{ v0.2s, v1.2s, v2.2s, v3.2s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    int32x2x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4_s64(a: *const i64) -> int64x1x4_t {
    let r0: int64x1_t;
    let r1: int64x1_t;
    let r2: int64x1_t;
    let r3: int64x1_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldp {v2:d}, {v3:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    int64x1x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4_s8(a: *const i8) -> int8x8x4_t {
    let r0: int8x8_t;
    let r1: int8x8_t;
    let r2: int8x8_t;
    let r3: int8x8_t;
    unsafe { asm!("ld4 {{ v0.8b, v1.8b, v2.8b, v3.8b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    int8x8x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4_u16(a: *const u16) -> uint16x4x4_t {
    let r0: uint16x4_t;
    let r1: uint16x4_t;
    let r2: uint16x4_t;
    let r3: uint16x4_t;
    unsafe { asm!("ld4 {{ v0.4h, v1.4h, v2.4h, v3.4h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    uint16x4x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4_u32(a: *const u32) -> uint32x2x4_t {
    let r0: uint32x2_t;
    let r1: uint32x2_t;
    let r2: uint32x2_t;
    let r3: uint32x2_t;
    unsafe { asm!("ld4 {{ v0.2s, v1.2s, v2.2s, v3.2s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    uint32x2x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4_u64(a: *const u64) -> uint64x1x4_t {
    let r0: uint64x1_t;
    let r1: uint64x1_t;
    let r2: uint64x1_t;
    let r3: uint64x1_t;
    unsafe { asm!("ldp {v0:d}, {v1:d}, [{x0:x}]", "ldp {v2:d}, {v3:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = lateout(vreg) r0, v1 = lateout(vreg) r1, v2 = lateout(vreg) r2, v3 = lateout(vreg) r3, options(readonly, nostack, preserves_flags)) };
    uint64x1x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4_u8(a: *const u8) -> uint8x8x4_t {
    let r0: uint8x8_t;
    let r1: uint8x8_t;
    let r2: uint8x8_t;
    let r3: uint8x8_t;
    unsafe { asm!("ld4 {{ v0.8b, v1.8b, v2.8b, v3.8b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    uint8x8x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4q_dup_f32(a: *const f32) -> float32x4x4_t {
    let r0: float32x4_t;
    let r1: float32x4_t;
    let r2: float32x4_t;
    let r3: float32x4_t;
    unsafe { asm!("ld4r {{ v0.4s, v1.4s, v2.4s, v3.4s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    float32x4x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4q_dup_f64(a: *const f64) -> float64x2x4_t {
    let r0: float64x2_t;
    let r1: float64x2_t;
    let r2: float64x2_t;
    let r3: float64x2_t;
    unsafe { asm!("ld4r {{ v0.2d, v1.2d, v2.2d, v3.2d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    float64x2x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4q_dup_p16(a: *const u16) -> poly16x8x4_t {
    let r0: poly16x8_t;
    let r1: poly16x8_t;
    let r2: poly16x8_t;
    let r3: poly16x8_t;
    unsafe { asm!("ld4r {{ v0.8h, v1.8h, v2.8h, v3.8h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    poly16x8x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vld4q_dup_p64(a: *const u64) -> poly64x2x4_t {
    let r0: poly64x2_t;
    let r1: poly64x2_t;
    let r2: poly64x2_t;
    let r3: poly64x2_t;
    unsafe { asm!("ld4r {{ v0.2d, v1.2d, v2.2d, v3.2d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    poly64x2x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4q_dup_p8(a: *const u8) -> poly8x16x4_t {
    let r0: poly8x16_t;
    let r1: poly8x16_t;
    let r2: poly8x16_t;
    let r3: poly8x16_t;
    unsafe { asm!("ld4r {{ v0.16b, v1.16b, v2.16b, v3.16b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    poly8x16x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4q_dup_s16(a: *const i16) -> int16x8x4_t {
    let r0: int16x8_t;
    let r1: int16x8_t;
    let r2: int16x8_t;
    let r3: int16x8_t;
    unsafe { asm!("ld4r {{ v0.8h, v1.8h, v2.8h, v3.8h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    int16x8x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4q_dup_s32(a: *const i32) -> int32x4x4_t {
    let r0: int32x4_t;
    let r1: int32x4_t;
    let r2: int32x4_t;
    let r3: int32x4_t;
    unsafe { asm!("ld4r {{ v0.4s, v1.4s, v2.4s, v3.4s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    int32x4x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4q_dup_s64(a: *const i64) -> int64x2x4_t {
    let r0: int64x2_t;
    let r1: int64x2_t;
    let r2: int64x2_t;
    let r3: int64x2_t;
    unsafe { asm!("ld4r {{ v0.2d, v1.2d, v2.2d, v3.2d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    int64x2x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4q_dup_s8(a: *const i8) -> int8x16x4_t {
    let r0: int8x16_t;
    let r1: int8x16_t;
    let r2: int8x16_t;
    let r3: int8x16_t;
    unsafe { asm!("ld4r {{ v0.16b, v1.16b, v2.16b, v3.16b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    int8x16x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4q_dup_u16(a: *const u16) -> uint16x8x4_t {
    let r0: uint16x8_t;
    let r1: uint16x8_t;
    let r2: uint16x8_t;
    let r3: uint16x8_t;
    unsafe { asm!("ld4r {{ v0.8h, v1.8h, v2.8h, v3.8h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    uint16x8x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4q_dup_u32(a: *const u32) -> uint32x4x4_t {
    let r0: uint32x4_t;
    let r1: uint32x4_t;
    let r2: uint32x4_t;
    let r3: uint32x4_t;
    unsafe { asm!("ld4r {{ v0.4s, v1.4s, v2.4s, v3.4s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    uint32x4x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4q_dup_u64(a: *const u64) -> uint64x2x4_t {
    let r0: uint64x2_t;
    let r1: uint64x2_t;
    let r2: uint64x2_t;
    let r3: uint64x2_t;
    unsafe { asm!("ld4r {{ v0.2d, v1.2d, v2.2d, v3.2d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    uint64x2x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4q_dup_u8(a: *const u8) -> uint8x16x4_t {
    let r0: uint8x16_t;
    let r1: uint8x16_t;
    let r2: uint8x16_t;
    let r3: uint8x16_t;
    unsafe { asm!("ld4r {{ v0.16b, v1.16b, v2.16b, v3.16b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    uint8x16x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4q_f32(a: *const f32) -> float32x4x4_t {
    let r0: float32x4_t;
    let r1: float32x4_t;
    let r2: float32x4_t;
    let r3: float32x4_t;
    unsafe { asm!("ld4 {{ v0.4s, v1.4s, v2.4s, v3.4s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    float32x4x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4q_f64(a: *const f64) -> float64x2x4_t {
    let r0: float64x2_t;
    let r1: float64x2_t;
    let r2: float64x2_t;
    let r3: float64x2_t;
    unsafe { asm!("ld4 {{ v0.2d, v1.2d, v2.2d, v3.2d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    float64x2x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld4q_lane_f32<const LANE: i32>(a: *const f32, b: float32x4x4_t) -> float32x4x4_t {
    let r0: float32x4_t;
    let r1: float32x4_t;
    let r2: float32x4_t;
    let r3: float32x4_t;
    unsafe { asm!("ld4 {{ v0.s, v1.s, v2.s, v3.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    float32x4x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld4q_lane_f64<const LANE: i32>(a: *const f64, b: float64x2x4_t) -> float64x2x4_t {
    let r0: float64x2_t;
    let r1: float64x2_t;
    let r2: float64x2_t;
    let r3: float64x2_t;
    unsafe { asm!("ld4 {{ v0.d, v1.d, v2.d, v3.d }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    float64x2x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld4q_lane_p16<const LANE: i32>(a: *const u16, b: poly16x8x4_t) -> poly16x8x4_t {
    let r0: poly16x8_t;
    let r1: poly16x8_t;
    let r2: poly16x8_t;
    let r3: poly16x8_t;
    unsafe { asm!("ld4 {{ v0.h, v1.h, v2.h, v3.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    poly16x8x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,aes")]
pub unsafe fn vld4q_lane_p64<const LANE: i32>(a: *const u64, b: poly64x2x4_t) -> poly64x2x4_t {
    let r0: poly64x2_t;
    let r1: poly64x2_t;
    let r2: poly64x2_t;
    let r3: poly64x2_t;
    unsafe { asm!("ld4 {{ v0.d, v1.d, v2.d, v3.d }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    poly64x2x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld4q_lane_p8<const LANE: i32>(a: *const u8, b: poly8x16x4_t) -> poly8x16x4_t {
    let r0: poly8x16_t;
    let r1: poly8x16_t;
    let r2: poly8x16_t;
    let r3: poly8x16_t;
    unsafe { asm!("ld4 {{ v0.b, v1.b, v2.b, v3.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    poly8x16x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld4q_lane_s16<const LANE: i32>(a: *const i16, b: int16x8x4_t) -> int16x8x4_t {
    let r0: int16x8_t;
    let r1: int16x8_t;
    let r2: int16x8_t;
    let r3: int16x8_t;
    unsafe { asm!("ld4 {{ v0.h, v1.h, v2.h, v3.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    int16x8x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld4q_lane_s32<const LANE: i32>(a: *const i32, b: int32x4x4_t) -> int32x4x4_t {
    let r0: int32x4_t;
    let r1: int32x4_t;
    let r2: int32x4_t;
    let r3: int32x4_t;
    unsafe { asm!("ld4 {{ v0.s, v1.s, v2.s, v3.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    int32x4x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld4q_lane_s64<const LANE: i32>(a: *const i64, b: int64x2x4_t) -> int64x2x4_t {
    let r0: int64x2_t;
    let r1: int64x2_t;
    let r2: int64x2_t;
    let r3: int64x2_t;
    unsafe { asm!("ld4 {{ v0.d, v1.d, v2.d, v3.d }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    int64x2x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld4q_lane_s8<const LANE: i32>(a: *const i8, b: int8x16x4_t) -> int8x16x4_t {
    let r0: int8x16_t;
    let r1: int8x16_t;
    let r2: int8x16_t;
    let r3: int8x16_t;
    unsafe { asm!("ld4 {{ v0.b, v1.b, v2.b, v3.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    int8x16x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld4q_lane_u16<const LANE: i32>(a: *const u16, b: uint16x8x4_t) -> uint16x8x4_t {
    let r0: uint16x8_t;
    let r1: uint16x8_t;
    let r2: uint16x8_t;
    let r3: uint16x8_t;
    unsafe { asm!("ld4 {{ v0.h, v1.h, v2.h, v3.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    uint16x8x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld4q_lane_u32<const LANE: i32>(a: *const u32, b: uint32x4x4_t) -> uint32x4x4_t {
    let r0: uint32x4_t;
    let r1: uint32x4_t;
    let r2: uint32x4_t;
    let r3: uint32x4_t;
    unsafe { asm!("ld4 {{ v0.s, v1.s, v2.s, v3.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    uint32x4x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld4q_lane_u64<const LANE: i32>(a: *const u64, b: uint64x2x4_t) -> uint64x2x4_t {
    let r0: uint64x2_t;
    let r1: uint64x2_t;
    let r2: uint64x2_t;
    let r3: uint64x2_t;
    unsafe { asm!("ld4 {{ v0.d, v1.d, v2.d, v3.d }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    uint64x2x4_t(r0, r1, r2, r3)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vld4q_lane_u8<const LANE: i32>(a: *const u8, b: uint8x16x4_t) -> uint8x16x4_t {
    let r0: uint8x16_t;
    let r1: uint8x16_t;
    let r2: uint8x16_t;
    let r3: uint8x16_t;
    unsafe { asm!("ld4 {{ v0.b, v1.b, v2.b, v3.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => r0, inlateout("v1") b.1 => r1, inlateout("v2") b.2 => r2, inlateout("v3") b.3 => r3, n0 = const LANE, options(readonly, nostack, preserves_flags)) };
    uint8x16x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4q_p16(a: *const u16) -> poly16x8x4_t {
    let r0: poly16x8_t;
    let r1: poly16x8_t;
    let r2: poly16x8_t;
    let r3: poly16x8_t;
    unsafe { asm!("ld4 {{ v0.8h, v1.8h, v2.8h, v3.8h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    poly16x8x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vld4q_p64(a: *const u64) -> poly64x2x4_t {
    let r0: poly64x2_t;
    let r1: poly64x2_t;
    let r2: poly64x2_t;
    let r3: poly64x2_t;
    unsafe { asm!("ld4 {{ v0.2d, v1.2d, v2.2d, v3.2d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    poly64x2x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4q_p8(a: *const u8) -> poly8x16x4_t {
    let r0: poly8x16_t;
    let r1: poly8x16_t;
    let r2: poly8x16_t;
    let r3: poly8x16_t;
    unsafe { asm!("ld4 {{ v0.16b, v1.16b, v2.16b, v3.16b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    poly8x16x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4q_s16(a: *const i16) -> int16x8x4_t {
    let r0: int16x8_t;
    let r1: int16x8_t;
    let r2: int16x8_t;
    let r3: int16x8_t;
    unsafe { asm!("ld4 {{ v0.8h, v1.8h, v2.8h, v3.8h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    int16x8x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4q_s32(a: *const i32) -> int32x4x4_t {
    let r0: int32x4_t;
    let r1: int32x4_t;
    let r2: int32x4_t;
    let r3: int32x4_t;
    unsafe { asm!("ld4 {{ v0.4s, v1.4s, v2.4s, v3.4s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    int32x4x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4q_s64(a: *const i64) -> int64x2x4_t {
    let r0: int64x2_t;
    let r1: int64x2_t;
    let r2: int64x2_t;
    let r3: int64x2_t;
    unsafe { asm!("ld4 {{ v0.2d, v1.2d, v2.2d, v3.2d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    int64x2x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4q_s8(a: *const i8) -> int8x16x4_t {
    let r0: int8x16_t;
    let r1: int8x16_t;
    let r2: int8x16_t;
    let r3: int8x16_t;
    unsafe { asm!("ld4 {{ v0.16b, v1.16b, v2.16b, v3.16b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    int8x16x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4q_u16(a: *const u16) -> uint16x8x4_t {
    let r0: uint16x8_t;
    let r1: uint16x8_t;
    let r2: uint16x8_t;
    let r3: uint16x8_t;
    unsafe { asm!("ld4 {{ v0.8h, v1.8h, v2.8h, v3.8h }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    uint16x8x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4q_u32(a: *const u32) -> uint32x4x4_t {
    let r0: uint32x4_t;
    let r1: uint32x4_t;
    let r2: uint32x4_t;
    let r3: uint32x4_t;
    unsafe { asm!("ld4 {{ v0.4s, v1.4s, v2.4s, v3.4s }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    uint32x4x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4q_u64(a: *const u64) -> uint64x2x4_t {
    let r0: uint64x2_t;
    let r1: uint64x2_t;
    let r2: uint64x2_t;
    let r3: uint64x2_t;
    unsafe { asm!("ld4 {{ v0.2d, v1.2d, v2.2d, v3.2d }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    uint64x2x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vld4q_u8(a: *const u8) -> uint8x16x4_t {
    let r0: uint8x16_t;
    let r1: uint8x16_t;
    let r2: uint8x16_t;
    let r3: uint8x16_t;
    unsafe { asm!("ld4 {{ v0.16b, v1.16b, v2.16b, v3.16b }}, [x0]", inlateout("x0") a => _, lateout("v0") r0, lateout("v1") r1, lateout("v2") r2, lateout("v3") r3, options(readonly, nostack, preserves_flags)) };
    uint8x16x4_t(r0, r1, r2, r3)
}

#[target_feature(enable = "neon")]
pub unsafe fn vldrq_p128(a: *const u128) -> u128 {
    let r: uint8x16_t;
    unsafe { asm!("ldr {r:q}, [{a:x}]", r = lateout(vreg) r, a = in(reg) a, options(readonly, nostack, preserves_flags)) };
    unsafe { transmute(r) }
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmax {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vmax_f16(a: float16x4_t, b: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmax {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vmax_f32(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmax {r:d}, {a:d}, {b:d}"]
pub fn vmax_f64(a: float64x1_t, b: float64x1_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smax {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vmax_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smax {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vmax_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smax {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vmax_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umax {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vmax_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umax {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vmax_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umax {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vmax_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmaxnm {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vmaxnm_f16(a: float16x4_t, b: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmaxnm {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vmaxnm_f32(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmaxnm {r:d}, {a:d}, {b:d}"]
pub fn vmaxnm_f64(a: float64x1_t, b: float64x1_t) -> float64x1_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmaxnm {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vmaxnmq_f16(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmaxnm {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vmaxnmq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmaxnm {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vmaxnmq_f64(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmaxnmp {r:s}, {a:v}.2s"]
pub fn vmaxnmv_f32(a: float32x2_t) -> f32;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmaxnmv {r:s}, {a:v}.4s"]
pub fn vmaxnmvq_f32(a: float32x4_t) -> f32;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmaxnmp {r:d}, {a:v}.2d"]
pub fn vmaxnmvq_f64(a: float64x2_t) -> f64;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmax {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vmaxq_f16(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmax {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vmaxq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmax {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vmaxq_f64(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smax {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vmaxq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smax {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vmaxq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smax {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vmaxq_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umax {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vmaxq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umax {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vmaxq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umax {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vmaxq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmaxp {r:s}, {a:v}.2s"]
pub fn vmaxv_f32(a: float32x2_t) -> f32;

#[target_feature(enable = "neon")]
pub fn vmaxv_s16(a: int16x4_t) -> i16 {
    let r0: u32;
    unsafe { asm!("smaxv {v0:h}, {v0:v}.4h", "smov {x0:w}, {v0:v}.h[0]", v0 = inlateout(vreg_low16) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[target_feature(enable = "neon")]
pub fn vmaxv_s32(a: int32x2_t) -> i32 {
    let r0: i32;
    unsafe { asm!("smaxp {v0:v}.2s, {v0:v}.2s, {v0:v}.2s", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmaxv_s8(a: int8x8_t) -> i8 {
    let r0: u32;
    unsafe { asm!("smaxv {v0:b}, {v0:v}.8b", "smov {x0:w}, {v0:v}.b[0]", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i8
}

#[target_feature(enable = "neon")]
pub fn vmaxv_u16(a: uint16x4_t) -> u16 {
    let r0: u32;
    unsafe { asm!("umaxv {v0:h}, {v0:v}.4h", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u16
}

#[target_feature(enable = "neon")]
pub fn vmaxv_u32(a: uint32x2_t) -> u32 {
    let r0: u32;
    unsafe { asm!("umaxp {v0:v}.2s, {v0:v}.2s, {v0:v}.2s", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmaxv_u8(a: uint8x8_t) -> u8 {
    let r0: u32;
    unsafe { asm!("umaxv {v0:b}, {v0:v}.8b", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u8
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmaxv {r:s}, {a:v}.4s"]
pub fn vmaxvq_f32(a: float32x4_t) -> f32;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmaxp {r:d}, {a:v}.2d"]
pub fn vmaxvq_f64(a: float64x2_t) -> f64;

#[target_feature(enable = "neon")]
pub fn vmaxvq_s16(a: int16x8_t) -> i16 {
    let r0: u32;
    unsafe { asm!("smaxv {v0:h}, {v0:v}.8h", "smov {x0:w}, {v0:v}.h[0]", v0 = inlateout(vreg_low16) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[target_feature(enable = "neon")]
pub fn vmaxvq_s32(a: int32x4_t) -> i32 {
    let r0: i32;
    unsafe { asm!("smaxv {v0:s}, {v0:v}.4s", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmaxvq_s8(a: int8x16_t) -> i8 {
    let r0: u32;
    unsafe { asm!("smaxv {v0:b}, {v0:v}.16b", "smov {x0:w}, {v0:v}.b[0]", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i8
}

#[target_feature(enable = "neon")]
pub fn vmaxvq_u16(a: uint16x8_t) -> u16 {
    let r0: u32;
    unsafe { asm!("umaxv {v0:h}, {v0:v}.8h", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u16
}

#[target_feature(enable = "neon")]
pub fn vmaxvq_u32(a: uint32x4_t) -> u32 {
    let r0: u32;
    unsafe { asm!("umaxv {v0:s}, {v0:v}.4s", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmaxvq_u8(a: uint8x16_t) -> u8 {
    let r0: u32;
    unsafe { asm!("umaxv {v0:b}, {v0:v}.16b", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u8
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmin {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vmin_f16(a: float16x4_t, b: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmin {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vmin_f32(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmin {r:d}, {a:d}, {b:d}"]
pub fn vmin_f64(a: float64x1_t, b: float64x1_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smin {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vmin_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smin {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vmin_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smin {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vmin_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umin {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vmin_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umin {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vmin_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umin {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vmin_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fminnm {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vminnm_f16(a: float16x4_t, b: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fminnm {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vminnm_f32(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fminnm {r:d}, {a:d}, {b:d}"]
pub fn vminnm_f64(a: float64x1_t, b: float64x1_t) -> float64x1_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fminnm {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vminnmq_f16(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fminnm {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vminnmq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fminnm {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vminnmq_f64(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fminnmp {r:s}, {a:v}.2s"]
pub fn vminnmv_f32(a: float32x2_t) -> f32;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fminnmv {r:s}, {a:v}.4s"]
pub fn vminnmvq_f32(a: float32x4_t) -> f32;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fminnmp {r:d}, {a:v}.2d"]
pub fn vminnmvq_f64(a: float64x2_t) -> f64;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmin {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vminq_f16(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmin {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vminq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmin {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vminq_f64(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smin {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vminq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smin {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vminq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smin {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vminq_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umin {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vminq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umin {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vminq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umin {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vminq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fminp {r:s}, {a:v}.2s"]
pub fn vminv_f32(a: float32x2_t) -> f32;

#[target_feature(enable = "neon")]
pub fn vminv_s16(a: int16x4_t) -> i16 {
    let r0: u32;
    unsafe { asm!("sminv {v0:h}, {v0:v}.4h", "smov {x0:w}, {v0:v}.h[0]", v0 = inlateout(vreg_low16) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[target_feature(enable = "neon")]
pub fn vminv_s32(a: int32x2_t) -> i32 {
    let r0: i32;
    unsafe { asm!("sminp {v0:v}.2s, {v0:v}.2s, {v0:v}.2s", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vminv_s8(a: int8x8_t) -> i8 {
    let r0: u32;
    unsafe { asm!("sminv {v0:b}, {v0:v}.8b", "smov {x0:w}, {v0:v}.b[0]", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i8
}

#[target_feature(enable = "neon")]
pub fn vminv_u16(a: uint16x4_t) -> u16 {
    let r0: u32;
    unsafe { asm!("uminv {v0:h}, {v0:v}.4h", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u16
}

#[target_feature(enable = "neon")]
pub fn vminv_u32(a: uint32x2_t) -> u32 {
    let r0: u32;
    unsafe { asm!("uminp {v0:v}.2s, {v0:v}.2s, {v0:v}.2s", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vminv_u8(a: uint8x8_t) -> u8 {
    let r0: u32;
    unsafe { asm!("uminv {v0:b}, {v0:v}.8b", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u8
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fminv {r:s}, {a:v}.4s"]
pub fn vminvq_f32(a: float32x4_t) -> f32;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fminp {r:d}, {a:v}.2d"]
pub fn vminvq_f64(a: float64x2_t) -> f64;

#[target_feature(enable = "neon")]
pub fn vminvq_s16(a: int16x8_t) -> i16 {
    let r0: u32;
    unsafe { asm!("sminv {v0:h}, {v0:v}.8h", "smov {x0:w}, {v0:v}.h[0]", v0 = inlateout(vreg_low16) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[target_feature(enable = "neon")]
pub fn vminvq_s32(a: int32x4_t) -> i32 {
    let r0: i32;
    unsafe { asm!("sminv {v0:s}, {v0:v}.4s", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vminvq_s8(a: int8x16_t) -> i8 {
    let r0: u32;
    unsafe { asm!("sminv {v0:b}, {v0:v}.16b", "smov {x0:w}, {v0:v}.b[0]", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i8
}

#[target_feature(enable = "neon")]
pub fn vminvq_u16(a: uint16x8_t) -> u16 {
    let r0: u32;
    unsafe { asm!("uminv {v0:h}, {v0:v}.8h", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u16
}

#[target_feature(enable = "neon")]
pub fn vminvq_u32(a: uint32x4_t) -> u32 {
    let r0: u32;
    unsafe { asm!("uminv {v0:s}, {v0:v}.4s", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vminvq_u8(a: uint8x16_t) -> u8 {
    let r0: u32;
    unsafe { asm!("uminv {v0:b}, {v0:v}.16b", "fmov {x0:w}, {v0:s}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u8
}

#[target_feature(enable = "neon")]
pub fn vmla_f32(a: float32x2_t, b: float32x2_t, c: float32x2_t) -> float32x2_t {
    let r0: float32x2_t;
    unsafe { asm!("fmul {v1:v}.2s, {v1:v}.2s, {v2:v}.2s", "fadd {v0:v}.2s, {v0:v}.2s, {v1:v}.2s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, v2 = inlateout(vreg) c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmla_f64(a: float64x1_t, b: float64x1_t, c: float64x1_t) -> float64x1_t {
    let r0: float64x1_t;
    unsafe { asm!("fmul {v1:d}, {v1:d}, {v2:d}", "fadd {v0:d}, {v0:d}, {v1:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, v2 = inlateout(vreg) c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
pub fn vmla_lane_f32<const LANE: i32>(a: float32x2_t, b: float32x2_t, c: float32x2_t) -> float32x2_t {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    let r0: float32x2_t;
    unsafe { asm!("fmul {v1:v}.2s, {v1:v}.2s, {v2:v}.s[{n0}]", "fadd {v0:v}.2s, {v0:v}.2s, {v1:v}.2s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, v2 = inlateout(vreg) c => _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.4h, {b:v}.4h, {c:v}.h[{LANE:0..=3}]"]
pub fn vmla_lane_s16<const LANE: i32>(a: int16x4_t, b: int16x4_t, c: int16x4_t) -> int16x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.2s, {b:v}.2s, {c:v}.s[{LANE:0..=1}]"]
pub fn vmla_lane_s32<const LANE: i32>(a: int32x2_t, b: int32x2_t, c: int32x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.4h, {b:v}.4h, {c:v}.h[{LANE:0..=3}]"]
pub fn vmla_lane_u16<const LANE: i32>(a: uint16x4_t, b: uint16x4_t, c: uint16x4_t) -> uint16x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.2s, {b:v}.2s, {c:v}.s[{LANE:0..=1}]"]
pub fn vmla_lane_u32<const LANE: i32>(a: uint32x2_t, b: uint32x2_t, c: uint32x2_t) -> uint32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
pub fn vmla_laneq_f32<const LANE: i32>(a: float32x2_t, b: float32x2_t, c: float32x4_t) -> float32x2_t {
    let r0: float32x2_t;
    unsafe { asm!("fmul {v1:v}.2s, {v1:v}.2s, {v2:v}.s[{n0}]", "fadd {v0:v}.2s, {v0:v}.2s, {v1:v}.2s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, v2 = inlateout(vreg) c => _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.4h, {b:v}.4h, {c:v}.h[{LANE:0..=7}]"]
pub fn vmla_laneq_s16<const LANE: i32>(a: int16x4_t, b: int16x4_t, c: int16x8_t) -> int16x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.2s, {b:v}.2s, {c:v}.s[{LANE:0..=3}]"]
pub fn vmla_laneq_s32<const LANE: i32>(a: int32x2_t, b: int32x2_t, c: int32x4_t) -> int32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.4h, {b:v}.4h, {c:v}.h[{LANE:0..=7}]"]
pub fn vmla_laneq_u16<const LANE: i32>(a: uint16x4_t, b: uint16x4_t, c: uint16x8_t) -> uint16x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.2s, {b:v}.2s, {c:v}.s[{LANE:0..=3}]"]
pub fn vmla_laneq_u32<const LANE: i32>(a: uint32x2_t, b: uint32x2_t, c: uint32x4_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
pub fn vmla_n_f32(a: float32x2_t, b: float32x2_t, c: f32) -> float32x2_t {
    let r0: float32x2_t;
    unsafe { asm!("fmul {v1:v}.2s, {v1:v}.2s, {v2:v}.s[0]", "fadd {v0:v}.2s, {v0:v}.2s, {v1:v}.2s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, v2 = inlateout(vreg) c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmla_n_s16(a: int16x4_t, b: int16x4_t, c: i16) -> int16x4_t {
    let r0: int16x4_t;
    unsafe { asm!("dup {v2:v}.4h, {x0:w}", "mla {v0:v}.4h, {v2:v}.4h, {v1:v}.4h", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c as u32 => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmla_n_s32(a: int32x2_t, b: int32x2_t, c: i32) -> int32x2_t {
    let r0: int32x2_t;
    unsafe { asm!("dup {v2:v}.2s, {x0:w}", "mla {v0:v}.2s, {v2:v}.2s, {v1:v}.2s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmla_n_u16(a: uint16x4_t, b: uint16x4_t, c: u16) -> uint16x4_t {
    let r0: uint16x4_t;
    unsafe { asm!("dup {v2:v}.4h, {x0:w}", "mla {v0:v}.4h, {v2:v}.4h, {v1:v}.4h", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c as u32 => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmla_n_u32(a: uint32x2_t, b: uint32x2_t, c: u32) -> uint32x2_t {
    let r0: uint32x2_t;
    unsafe { asm!("dup {v2:v}.2s, {x0:w}", "mla {v0:v}.2s, {v2:v}.2s, {v1:v}.2s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.4h, {c:v}.4h, {b:v}.4h"]
pub fn vmla_s16(a: int16x4_t, b: int16x4_t, c: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.2s, {c:v}.2s, {b:v}.2s"]
pub fn vmla_s32(a: int32x2_t, b: int32x2_t, c: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.8b, {c:v}.8b, {b:v}.8b"]
pub fn vmla_s8(a: int8x8_t, b: int8x8_t, c: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.4h, {c:v}.4h, {b:v}.4h"]
pub fn vmla_u16(a: uint16x4_t, b: uint16x4_t, c: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.2s, {c:v}.2s, {b:v}.2s"]
pub fn vmla_u32(a: uint32x2_t, b: uint32x2_t, c: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.8b, {c:v}.8b, {b:v}.8b"]
pub fn vmla_u8(a: uint8x8_t, b: uint8x8_t, c: uint8x8_t) -> uint8x8_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlal2 {a:v}.4s, {b:v}.8h, {c:v}.h[{LANE:0..=3}]"]
pub fn vmlal_high_lane_s16<const LANE: i32>(a: int32x4_t, b: int16x8_t, c: int16x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlal2 {a:v}.2d, {b:v}.4s, {c:v}.s[{LANE:0..=1}]"]
pub fn vmlal_high_lane_s32<const LANE: i32>(a: int64x2_t, b: int32x4_t, c: int32x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlal2 {a:v}.4s, {b:v}.8h, {c:v}.h[{LANE:0..=3}]"]
pub fn vmlal_high_lane_u16<const LANE: i32>(a: uint32x4_t, b: uint16x8_t, c: uint16x4_t) -> uint32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlal2 {a:v}.2d, {b:v}.4s, {c:v}.s[{LANE:0..=1}]"]
pub fn vmlal_high_lane_u32<const LANE: i32>(a: uint64x2_t, b: uint32x4_t, c: uint32x2_t) -> uint64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlal2 {a:v}.4s, {b:v}.8h, {c:v}.h[{LANE:0..=7}]"]
pub fn vmlal_high_laneq_s16<const LANE: i32>(a: int32x4_t, b: int16x8_t, c: int16x8_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlal2 {a:v}.2d, {b:v}.4s, {c:v}.s[{LANE:0..=3}]"]
pub fn vmlal_high_laneq_s32<const LANE: i32>(a: int64x2_t, b: int32x4_t, c: int32x4_t) -> int64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlal2 {a:v}.4s, {b:v}.8h, {c:v}.h[{LANE:0..=7}]"]
pub fn vmlal_high_laneq_u16<const LANE: i32>(a: uint32x4_t, b: uint16x8_t, c: uint16x8_t) -> uint32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlal2 {a:v}.2d, {b:v}.4s, {c:v}.s[{LANE:0..=3}]"]
pub fn vmlal_high_laneq_u32<const LANE: i32>(a: uint64x2_t, b: uint32x4_t, c: uint32x4_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
pub fn vmlal_high_n_s16(a: int32x4_t, b: int16x8_t, c: i16) -> int32x4_t {
    let r0: int32x4_t;
    unsafe { asm!("dup {v2:v}.8h, {x0:w}", "smlal2 {v0:v}.4s, {v2:v}.8h, {v1:v}.8h", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c as u32 => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmlal_high_n_s32(a: int64x2_t, b: int32x4_t, c: i32) -> int64x2_t {
    let r0: int64x2_t;
    unsafe { asm!("dup {v2:v}.4s, {x0:w}", "smlal2 {v0:v}.2d, {v2:v}.4s, {v1:v}.4s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmlal_high_n_u16(a: uint32x4_t, b: uint16x8_t, c: u16) -> uint32x4_t {
    let r0: uint32x4_t;
    unsafe { asm!("dup {v2:v}.8h, {x0:w}", "umlal2 {v0:v}.4s, {v2:v}.8h, {v1:v}.8h", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c as u32 => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmlal_high_n_u32(a: uint64x2_t, b: uint32x4_t, c: u32) -> uint64x2_t {
    let r0: uint64x2_t;
    unsafe { asm!("dup {v2:v}.4s, {x0:w}", "umlal2 {v0:v}.2d, {v2:v}.4s, {v1:v}.4s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlal2 {a:v}.4s, {c:v}.8h, {b:v}.8h"]
pub fn vmlal_high_s16(a: int32x4_t, b: int16x8_t, c: int16x8_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlal2 {a:v}.2d, {c:v}.4s, {b:v}.4s"]
pub fn vmlal_high_s32(a: int64x2_t, b: int32x4_t, c: int32x4_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlal2 {a:v}.8h, {c:v}.16b, {b:v}.16b"]
pub fn vmlal_high_s8(a: int16x8_t, b: int8x16_t, c: int8x16_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlal2 {a:v}.4s, {c:v}.8h, {b:v}.8h"]
pub fn vmlal_high_u16(a: uint32x4_t, b: uint16x8_t, c: uint16x8_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlal2 {a:v}.2d, {c:v}.4s, {b:v}.4s"]
pub fn vmlal_high_u32(a: uint64x2_t, b: uint32x4_t, c: uint32x4_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlal2 {a:v}.8h, {c:v}.16b, {b:v}.16b"]
pub fn vmlal_high_u8(a: uint16x8_t, b: uint8x16_t, c: uint8x16_t) -> uint16x8_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlal {a:v}.4s, {b:v}.4h, {c:v}.h[{LANE:0..=3}]"]
pub fn vmlal_lane_s16<const LANE: i32>(a: int32x4_t, b: int16x4_t, c: int16x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlal {a:v}.2d, {b:v}.2s, {c:v}.s[{LANE:0..=1}]"]
pub fn vmlal_lane_s32<const LANE: i32>(a: int64x2_t, b: int32x2_t, c: int32x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlal {a:v}.4s, {b:v}.4h, {c:v}.h[{LANE:0..=3}]"]
pub fn vmlal_lane_u16<const LANE: i32>(a: uint32x4_t, b: uint16x4_t, c: uint16x4_t) -> uint32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlal {a:v}.2d, {b:v}.2s, {c:v}.s[{LANE:0..=1}]"]
pub fn vmlal_lane_u32<const LANE: i32>(a: uint64x2_t, b: uint32x2_t, c: uint32x2_t) -> uint64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlal {a:v}.4s, {b:v}.4h, {c:v}.h[{LANE:0..=7}]"]
pub fn vmlal_laneq_s16<const LANE: i32>(a: int32x4_t, b: int16x4_t, c: int16x8_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlal {a:v}.2d, {b:v}.2s, {c:v}.s[{LANE:0..=3}]"]
pub fn vmlal_laneq_s32<const LANE: i32>(a: int64x2_t, b: int32x2_t, c: int32x4_t) -> int64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlal {a:v}.4s, {b:v}.4h, {c:v}.h[{LANE:0..=7}]"]
pub fn vmlal_laneq_u16<const LANE: i32>(a: uint32x4_t, b: uint16x4_t, c: uint16x8_t) -> uint32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlal {a:v}.2d, {b:v}.2s, {c:v}.s[{LANE:0..=3}]"]
pub fn vmlal_laneq_u32<const LANE: i32>(a: uint64x2_t, b: uint32x2_t, c: uint32x4_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
pub fn vmlal_n_s16(a: int32x4_t, b: int16x4_t, c: i16) -> int32x4_t {
    let r0: int32x4_t;
    unsafe { asm!("dup {v2:v}.4h, {x0:w}", "smlal {v0:v}.4s, {v2:v}.4h, {v1:v}.4h", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c as u32 => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmlal_n_s32(a: int64x2_t, b: int32x2_t, c: i32) -> int64x2_t {
    let r0: int64x2_t;
    unsafe { asm!("dup {v2:v}.2s, {x0:w}", "smlal {v0:v}.2d, {v2:v}.2s, {v1:v}.2s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmlal_n_u16(a: uint32x4_t, b: uint16x4_t, c: u16) -> uint32x4_t {
    let r0: uint32x4_t;
    unsafe { asm!("dup {v2:v}.4h, {x0:w}", "umlal {v0:v}.4s, {v2:v}.4h, {v1:v}.4h", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c as u32 => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmlal_n_u32(a: uint64x2_t, b: uint32x2_t, c: u32) -> uint64x2_t {
    let r0: uint64x2_t;
    unsafe { asm!("dup {v2:v}.2s, {x0:w}", "umlal {v0:v}.2d, {v2:v}.2s, {v1:v}.2s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlal {a:v}.4s, {c:v}.4h, {b:v}.4h"]
pub fn vmlal_s16(a: int32x4_t, b: int16x4_t, c: int16x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlal {a:v}.2d, {c:v}.2s, {b:v}.2s"]
pub fn vmlal_s32(a: int64x2_t, b: int32x2_t, c: int32x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlal {a:v}.8h, {c:v}.8b, {b:v}.8b"]
pub fn vmlal_s8(a: int16x8_t, b: int8x8_t, c: int8x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlal {a:v}.4s, {c:v}.4h, {b:v}.4h"]
pub fn vmlal_u16(a: uint32x4_t, b: uint16x4_t, c: uint16x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlal {a:v}.2d, {c:v}.2s, {b:v}.2s"]
pub fn vmlal_u32(a: uint64x2_t, b: uint32x2_t, c: uint32x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlal {a:v}.8h, {c:v}.8b, {b:v}.8b"]
pub fn vmlal_u8(a: uint16x8_t, b: uint8x8_t, c: uint8x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
pub fn vmlaq_f32(a: float32x4_t, b: float32x4_t, c: float32x4_t) -> float32x4_t {
    let r0: float32x4_t;
    unsafe { asm!("fmul {v1:v}.4s, {v1:v}.4s, {v2:v}.4s", "fadd {v0:v}.4s, {v0:v}.4s, {v1:v}.4s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, v2 = inlateout(vreg) c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmlaq_f64(a: float64x2_t, b: float64x2_t, c: float64x2_t) -> float64x2_t {
    let r0: float64x2_t;
    unsafe { asm!("fmul {v1:v}.2d, {v1:v}.2d, {v2:v}.2d", "fadd {v0:v}.2d, {v0:v}.2d, {v1:v}.2d", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, v2 = inlateout(vreg) c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
pub fn vmlaq_lane_f32<const LANE: i32>(a: float32x4_t, b: float32x4_t, c: float32x2_t) -> float32x4_t {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    let r0: float32x4_t;
    unsafe { asm!("fmul {v1:v}.4s, {v1:v}.4s, {v2:v}.s[{n0}]", "fadd {v0:v}.4s, {v0:v}.4s, {v1:v}.4s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, v2 = inlateout(vreg) c => _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.8h, {b:v}.8h, {c:v}.h[{LANE:0..=3}]"]
pub fn vmlaq_lane_s16<const LANE: i32>(a: int16x8_t, b: int16x8_t, c: int16x4_t) -> int16x8_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.4s, {b:v}.4s, {c:v}.s[{LANE:0..=1}]"]
pub fn vmlaq_lane_s32<const LANE: i32>(a: int32x4_t, b: int32x4_t, c: int32x2_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.8h, {b:v}.8h, {c:v}.h[{LANE:0..=3}]"]
pub fn vmlaq_lane_u16<const LANE: i32>(a: uint16x8_t, b: uint16x8_t, c: uint16x4_t) -> uint16x8_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.4s, {b:v}.4s, {c:v}.s[{LANE:0..=1}]"]
pub fn vmlaq_lane_u32<const LANE: i32>(a: uint32x4_t, b: uint32x4_t, c: uint32x2_t) -> uint32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
pub fn vmlaq_laneq_f32<const LANE: i32>(a: float32x4_t, b: float32x4_t, c: float32x4_t) -> float32x4_t {
    let r0: float32x4_t;
    unsafe { asm!("fmul {v1:v}.4s, {v1:v}.4s, {v2:v}.s[{n0}]", "fadd {v0:v}.4s, {v0:v}.4s, {v1:v}.4s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, v2 = inlateout(vreg) c => _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.8h, {b:v}.8h, {c:v}.h[{LANE:0..=7}]"]
pub fn vmlaq_laneq_s16<const LANE: i32>(a: int16x8_t, b: int16x8_t, c: int16x8_t) -> int16x8_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.4s, {b:v}.4s, {c:v}.s[{LANE:0..=3}]"]
pub fn vmlaq_laneq_s32<const LANE: i32>(a: int32x4_t, b: int32x4_t, c: int32x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.8h, {b:v}.8h, {c:v}.h[{LANE:0..=7}]"]
pub fn vmlaq_laneq_u16<const LANE: i32>(a: uint16x8_t, b: uint16x8_t, c: uint16x8_t) -> uint16x8_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.4s, {b:v}.4s, {c:v}.s[{LANE:0..=3}]"]
pub fn vmlaq_laneq_u32<const LANE: i32>(a: uint32x4_t, b: uint32x4_t, c: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
pub fn vmlaq_n_f32(a: float32x4_t, b: float32x4_t, c: f32) -> float32x4_t {
    let r0: float32x4_t;
    unsafe { asm!("fmul {v1:v}.4s, {v1:v}.4s, {v2:v}.s[0]", "fadd {v0:v}.4s, {v0:v}.4s, {v1:v}.4s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, v2 = inlateout(vreg) c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmlaq_n_s16(a: int16x8_t, b: int16x8_t, c: i16) -> int16x8_t {
    let r0: int16x8_t;
    unsafe { asm!("dup {v2:v}.8h, {x0:w}", "mla {v0:v}.8h, {v2:v}.8h, {v1:v}.8h", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c as u32 => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmlaq_n_s32(a: int32x4_t, b: int32x4_t, c: i32) -> int32x4_t {
    let r0: int32x4_t;
    unsafe { asm!("dup {v2:v}.4s, {x0:w}", "mla {v0:v}.4s, {v2:v}.4s, {v1:v}.4s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmlaq_n_u16(a: uint16x8_t, b: uint16x8_t, c: u16) -> uint16x8_t {
    let r0: uint16x8_t;
    unsafe { asm!("dup {v2:v}.8h, {x0:w}", "mla {v0:v}.8h, {v2:v}.8h, {v1:v}.8h", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c as u32 => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmlaq_n_u32(a: uint32x4_t, b: uint32x4_t, c: u32) -> uint32x4_t {
    let r0: uint32x4_t;
    unsafe { asm!("dup {v2:v}.4s, {x0:w}", "mla {v0:v}.4s, {v2:v}.4s, {v1:v}.4s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.8h, {c:v}.8h, {b:v}.8h"]
pub fn vmlaq_s16(a: int16x8_t, b: int16x8_t, c: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.4s, {c:v}.4s, {b:v}.4s"]
pub fn vmlaq_s32(a: int32x4_t, b: int32x4_t, c: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.16b, {c:v}.16b, {b:v}.16b"]
pub fn vmlaq_s8(a: int8x16_t, b: int8x16_t, c: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.8h, {c:v}.8h, {b:v}.8h"]
pub fn vmlaq_u16(a: uint16x8_t, b: uint16x8_t, c: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.4s, {c:v}.4s, {b:v}.4s"]
pub fn vmlaq_u32(a: uint32x4_t, b: uint32x4_t, c: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mla {a:v}.16b, {c:v}.16b, {b:v}.16b"]
pub fn vmlaq_u8(a: uint8x16_t, b: uint8x16_t, c: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
pub fn vmls_f32(a: float32x2_t, b: float32x2_t, c: float32x2_t) -> float32x2_t {
    let r0: float32x2_t;
    unsafe { asm!("fmul {v1:v}.2s, {v1:v}.2s, {v2:v}.2s", "fsub {v0:v}.2s, {v0:v}.2s, {v1:v}.2s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, v2 = inlateout(vreg) c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmls_f64(a: float64x1_t, b: float64x1_t, c: float64x1_t) -> float64x1_t {
    let r0: float64x1_t;
    unsafe { asm!("fmul {v1:d}, {v1:d}, {v2:d}", "fsub {v0:d}, {v0:d}, {v1:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, v2 = inlateout(vreg) c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
pub fn vmls_lane_f32<const LANE: i32>(a: float32x2_t, b: float32x2_t, c: float32x2_t) -> float32x2_t {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    let r0: float32x2_t;
    unsafe { asm!("fmul {v1:v}.2s, {v1:v}.2s, {v2:v}.s[{n0}]", "fsub {v0:v}.2s, {v0:v}.2s, {v1:v}.2s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, v2 = inlateout(vreg) c => _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.4h, {b:v}.4h, {c:v}.h[{LANE:0..=3}]"]
pub fn vmls_lane_s16<const LANE: i32>(a: int16x4_t, b: int16x4_t, c: int16x4_t) -> int16x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.2s, {b:v}.2s, {c:v}.s[{LANE:0..=1}]"]
pub fn vmls_lane_s32<const LANE: i32>(a: int32x2_t, b: int32x2_t, c: int32x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.4h, {b:v}.4h, {c:v}.h[{LANE:0..=3}]"]
pub fn vmls_lane_u16<const LANE: i32>(a: uint16x4_t, b: uint16x4_t, c: uint16x4_t) -> uint16x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.2s, {b:v}.2s, {c:v}.s[{LANE:0..=1}]"]
pub fn vmls_lane_u32<const LANE: i32>(a: uint32x2_t, b: uint32x2_t, c: uint32x2_t) -> uint32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
pub fn vmls_laneq_f32<const LANE: i32>(a: float32x2_t, b: float32x2_t, c: float32x4_t) -> float32x2_t {
    let r0: float32x2_t;
    unsafe { asm!("fmul {v1:v}.2s, {v1:v}.2s, {v2:v}.s[{n0}]", "fsub {v0:v}.2s, {v0:v}.2s, {v1:v}.2s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, v2 = inlateout(vreg) c => _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.4h, {b:v}.4h, {c:v}.h[{LANE:0..=7}]"]
pub fn vmls_laneq_s16<const LANE: i32>(a: int16x4_t, b: int16x4_t, c: int16x8_t) -> int16x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.2s, {b:v}.2s, {c:v}.s[{LANE:0..=3}]"]
pub fn vmls_laneq_s32<const LANE: i32>(a: int32x2_t, b: int32x2_t, c: int32x4_t) -> int32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.4h, {b:v}.4h, {c:v}.h[{LANE:0..=7}]"]
pub fn vmls_laneq_u16<const LANE: i32>(a: uint16x4_t, b: uint16x4_t, c: uint16x8_t) -> uint16x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.2s, {b:v}.2s, {c:v}.s[{LANE:0..=3}]"]
pub fn vmls_laneq_u32<const LANE: i32>(a: uint32x2_t, b: uint32x2_t, c: uint32x4_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
pub fn vmls_n_f32(a: float32x2_t, b: float32x2_t, c: f32) -> float32x2_t {
    let r0: float32x2_t;
    unsafe { asm!("fmul {v1:v}.2s, {v1:v}.2s, {v2:v}.s[0]", "fsub {v0:v}.2s, {v0:v}.2s, {v1:v}.2s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, v2 = inlateout(vreg) c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmls_n_s16(a: int16x4_t, b: int16x4_t, c: i16) -> int16x4_t {
    let r0: int16x4_t;
    unsafe { asm!("dup {v2:v}.4h, {x0:w}", "mls {v0:v}.4h, {v2:v}.4h, {v1:v}.4h", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c as u32 => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmls_n_s32(a: int32x2_t, b: int32x2_t, c: i32) -> int32x2_t {
    let r0: int32x2_t;
    unsafe { asm!("dup {v2:v}.2s, {x0:w}", "mls {v0:v}.2s, {v2:v}.2s, {v1:v}.2s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmls_n_u16(a: uint16x4_t, b: uint16x4_t, c: u16) -> uint16x4_t {
    let r0: uint16x4_t;
    unsafe { asm!("dup {v2:v}.4h, {x0:w}", "mls {v0:v}.4h, {v2:v}.4h, {v1:v}.4h", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c as u32 => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmls_n_u32(a: uint32x2_t, b: uint32x2_t, c: u32) -> uint32x2_t {
    let r0: uint32x2_t;
    unsafe { asm!("dup {v2:v}.2s, {x0:w}", "mls {v0:v}.2s, {v2:v}.2s, {v1:v}.2s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.4h, {c:v}.4h, {b:v}.4h"]
pub fn vmls_s16(a: int16x4_t, b: int16x4_t, c: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.2s, {c:v}.2s, {b:v}.2s"]
pub fn vmls_s32(a: int32x2_t, b: int32x2_t, c: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.8b, {c:v}.8b, {b:v}.8b"]
pub fn vmls_s8(a: int8x8_t, b: int8x8_t, c: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.4h, {c:v}.4h, {b:v}.4h"]
pub fn vmls_u16(a: uint16x4_t, b: uint16x4_t, c: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.2s, {c:v}.2s, {b:v}.2s"]
pub fn vmls_u32(a: uint32x2_t, b: uint32x2_t, c: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.8b, {c:v}.8b, {b:v}.8b"]
pub fn vmls_u8(a: uint8x8_t, b: uint8x8_t, c: uint8x8_t) -> uint8x8_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlsl2 {a:v}.4s, {b:v}.8h, {c:v}.h[{LANE:0..=3}]"]
pub fn vmlsl_high_lane_s16<const LANE: i32>(a: int32x4_t, b: int16x8_t, c: int16x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlsl2 {a:v}.2d, {b:v}.4s, {c:v}.s[{LANE:0..=1}]"]
pub fn vmlsl_high_lane_s32<const LANE: i32>(a: int64x2_t, b: int32x4_t, c: int32x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlsl2 {a:v}.4s, {b:v}.8h, {c:v}.h[{LANE:0..=3}]"]
pub fn vmlsl_high_lane_u16<const LANE: i32>(a: uint32x4_t, b: uint16x8_t, c: uint16x4_t) -> uint32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlsl2 {a:v}.2d, {b:v}.4s, {c:v}.s[{LANE:0..=1}]"]
pub fn vmlsl_high_lane_u32<const LANE: i32>(a: uint64x2_t, b: uint32x4_t, c: uint32x2_t) -> uint64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlsl2 {a:v}.4s, {b:v}.8h, {c:v}.h[{LANE:0..=7}]"]
pub fn vmlsl_high_laneq_s16<const LANE: i32>(a: int32x4_t, b: int16x8_t, c: int16x8_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlsl2 {a:v}.2d, {b:v}.4s, {c:v}.s[{LANE:0..=3}]"]
pub fn vmlsl_high_laneq_s32<const LANE: i32>(a: int64x2_t, b: int32x4_t, c: int32x4_t) -> int64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlsl2 {a:v}.4s, {b:v}.8h, {c:v}.h[{LANE:0..=7}]"]
pub fn vmlsl_high_laneq_u16<const LANE: i32>(a: uint32x4_t, b: uint16x8_t, c: uint16x8_t) -> uint32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlsl2 {a:v}.2d, {b:v}.4s, {c:v}.s[{LANE:0..=3}]"]
pub fn vmlsl_high_laneq_u32<const LANE: i32>(a: uint64x2_t, b: uint32x4_t, c: uint32x4_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
pub fn vmlsl_high_n_s16(a: int32x4_t, b: int16x8_t, c: i16) -> int32x4_t {
    let r0: int32x4_t;
    unsafe { asm!("dup {v2:v}.8h, {x0:w}", "smlsl2 {v0:v}.4s, {v2:v}.8h, {v1:v}.8h", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c as u32 => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmlsl_high_n_s32(a: int64x2_t, b: int32x4_t, c: i32) -> int64x2_t {
    let r0: int64x2_t;
    unsafe { asm!("dup {v2:v}.4s, {x0:w}", "smlsl2 {v0:v}.2d, {v2:v}.4s, {v1:v}.4s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmlsl_high_n_u16(a: uint32x4_t, b: uint16x8_t, c: u16) -> uint32x4_t {
    let r0: uint32x4_t;
    unsafe { asm!("dup {v2:v}.8h, {x0:w}", "umlsl2 {v0:v}.4s, {v2:v}.8h, {v1:v}.8h", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c as u32 => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmlsl_high_n_u32(a: uint64x2_t, b: uint32x4_t, c: u32) -> uint64x2_t {
    let r0: uint64x2_t;
    unsafe { asm!("dup {v2:v}.4s, {x0:w}", "umlsl2 {v0:v}.2d, {v2:v}.4s, {v1:v}.4s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlsl2 {a:v}.4s, {c:v}.8h, {b:v}.8h"]
pub fn vmlsl_high_s16(a: int32x4_t, b: int16x8_t, c: int16x8_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlsl2 {a:v}.2d, {c:v}.4s, {b:v}.4s"]
pub fn vmlsl_high_s32(a: int64x2_t, b: int32x4_t, c: int32x4_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlsl2 {a:v}.8h, {c:v}.16b, {b:v}.16b"]
pub fn vmlsl_high_s8(a: int16x8_t, b: int8x16_t, c: int8x16_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlsl2 {a:v}.4s, {c:v}.8h, {b:v}.8h"]
pub fn vmlsl_high_u16(a: uint32x4_t, b: uint16x8_t, c: uint16x8_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlsl2 {a:v}.2d, {c:v}.4s, {b:v}.4s"]
pub fn vmlsl_high_u32(a: uint64x2_t, b: uint32x4_t, c: uint32x4_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlsl2 {a:v}.8h, {c:v}.16b, {b:v}.16b"]
pub fn vmlsl_high_u8(a: uint16x8_t, b: uint8x16_t, c: uint8x16_t) -> uint16x8_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlsl {a:v}.4s, {b:v}.4h, {c:v}.h[{LANE:0..=3}]"]
pub fn vmlsl_lane_s16<const LANE: i32>(a: int32x4_t, b: int16x4_t, c: int16x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlsl {a:v}.2d, {b:v}.2s, {c:v}.s[{LANE:0..=1}]"]
pub fn vmlsl_lane_s32<const LANE: i32>(a: int64x2_t, b: int32x2_t, c: int32x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlsl {a:v}.4s, {b:v}.4h, {c:v}.h[{LANE:0..=3}]"]
pub fn vmlsl_lane_u16<const LANE: i32>(a: uint32x4_t, b: uint16x4_t, c: uint16x4_t) -> uint32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlsl {a:v}.2d, {b:v}.2s, {c:v}.s[{LANE:0..=1}]"]
pub fn vmlsl_lane_u32<const LANE: i32>(a: uint64x2_t, b: uint32x2_t, c: uint32x2_t) -> uint64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlsl {a:v}.4s, {b:v}.4h, {c:v}.h[{LANE:0..=7}]"]
pub fn vmlsl_laneq_s16<const LANE: i32>(a: int32x4_t, b: int16x4_t, c: int16x8_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlsl {a:v}.2d, {b:v}.2s, {c:v}.s[{LANE:0..=3}]"]
pub fn vmlsl_laneq_s32<const LANE: i32>(a: int64x2_t, b: int32x2_t, c: int32x4_t) -> int64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlsl {a:v}.4s, {b:v}.4h, {c:v}.h[{LANE:0..=7}]"]
pub fn vmlsl_laneq_u16<const LANE: i32>(a: uint32x4_t, b: uint16x4_t, c: uint16x8_t) -> uint32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlsl {a:v}.2d, {b:v}.2s, {c:v}.s[{LANE:0..=3}]"]
pub fn vmlsl_laneq_u32<const LANE: i32>(a: uint64x2_t, b: uint32x2_t, c: uint32x4_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
pub fn vmlsl_n_s16(a: int32x4_t, b: int16x4_t, c: i16) -> int32x4_t {
    let r0: int32x4_t;
    unsafe { asm!("dup {v2:v}.4h, {x0:w}", "smlsl {v0:v}.4s, {v2:v}.4h, {v1:v}.4h", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c as u32 => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmlsl_n_s32(a: int64x2_t, b: int32x2_t, c: i32) -> int64x2_t {
    let r0: int64x2_t;
    unsafe { asm!("dup {v2:v}.2s, {x0:w}", "smlsl {v0:v}.2d, {v2:v}.2s, {v1:v}.2s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmlsl_n_u16(a: uint32x4_t, b: uint16x4_t, c: u16) -> uint32x4_t {
    let r0: uint32x4_t;
    unsafe { asm!("dup {v2:v}.4h, {x0:w}", "umlsl {v0:v}.4s, {v2:v}.4h, {v1:v}.4h", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c as u32 => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmlsl_n_u32(a: uint64x2_t, b: uint32x2_t, c: u32) -> uint64x2_t {
    let r0: uint64x2_t;
    unsafe { asm!("dup {v2:v}.2s, {x0:w}", "umlsl {v0:v}.2d, {v2:v}.2s, {v1:v}.2s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlsl {a:v}.4s, {c:v}.4h, {b:v}.4h"]
pub fn vmlsl_s16(a: int32x4_t, b: int16x4_t, c: int16x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlsl {a:v}.2d, {c:v}.2s, {b:v}.2s"]
pub fn vmlsl_s32(a: int64x2_t, b: int32x2_t, c: int32x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smlsl {a:v}.8h, {c:v}.8b, {b:v}.8b"]
pub fn vmlsl_s8(a: int16x8_t, b: int8x8_t, c: int8x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlsl {a:v}.4s, {c:v}.4h, {b:v}.4h"]
pub fn vmlsl_u16(a: uint32x4_t, b: uint16x4_t, c: uint16x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlsl {a:v}.2d, {c:v}.2s, {b:v}.2s"]
pub fn vmlsl_u32(a: uint64x2_t, b: uint32x2_t, c: uint32x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umlsl {a:v}.8h, {c:v}.8b, {b:v}.8b"]
pub fn vmlsl_u8(a: uint16x8_t, b: uint8x8_t, c: uint8x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
pub fn vmlsq_f32(a: float32x4_t, b: float32x4_t, c: float32x4_t) -> float32x4_t {
    let r0: float32x4_t;
    unsafe { asm!("fmul {v1:v}.4s, {v1:v}.4s, {v2:v}.4s", "fsub {v0:v}.4s, {v0:v}.4s, {v1:v}.4s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, v2 = inlateout(vreg) c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmlsq_f64(a: float64x2_t, b: float64x2_t, c: float64x2_t) -> float64x2_t {
    let r0: float64x2_t;
    unsafe { asm!("fmul {v1:v}.2d, {v1:v}.2d, {v2:v}.2d", "fsub {v0:v}.2d, {v0:v}.2d, {v1:v}.2d", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, v2 = inlateout(vreg) c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
pub fn vmlsq_lane_f32<const LANE: i32>(a: float32x4_t, b: float32x4_t, c: float32x2_t) -> float32x4_t {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    let r0: float32x4_t;
    unsafe { asm!("fmul {v1:v}.4s, {v1:v}.4s, {v2:v}.s[{n0}]", "fsub {v0:v}.4s, {v0:v}.4s, {v1:v}.4s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, v2 = inlateout(vreg) c => _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.8h, {b:v}.8h, {c:v}.h[{LANE:0..=3}]"]
pub fn vmlsq_lane_s16<const LANE: i32>(a: int16x8_t, b: int16x8_t, c: int16x4_t) -> int16x8_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.4s, {b:v}.4s, {c:v}.s[{LANE:0..=1}]"]
pub fn vmlsq_lane_s32<const LANE: i32>(a: int32x4_t, b: int32x4_t, c: int32x2_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.8h, {b:v}.8h, {c:v}.h[{LANE:0..=3}]"]
pub fn vmlsq_lane_u16<const LANE: i32>(a: uint16x8_t, b: uint16x8_t, c: uint16x4_t) -> uint16x8_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.4s, {b:v}.4s, {c:v}.s[{LANE:0..=1}]"]
pub fn vmlsq_lane_u32<const LANE: i32>(a: uint32x4_t, b: uint32x4_t, c: uint32x2_t) -> uint32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
pub fn vmlsq_laneq_f32<const LANE: i32>(a: float32x4_t, b: float32x4_t, c: float32x4_t) -> float32x4_t {
    let r0: float32x4_t;
    unsafe { asm!("fmul {v1:v}.4s, {v1:v}.4s, {v2:v}.s[{n0}]", "fsub {v0:v}.4s, {v0:v}.4s, {v1:v}.4s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, v2 = inlateout(vreg) c => _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.8h, {b:v}.8h, {c:v}.h[{LANE:0..=7}]"]
pub fn vmlsq_laneq_s16<const LANE: i32>(a: int16x8_t, b: int16x8_t, c: int16x8_t) -> int16x8_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.4s, {b:v}.4s, {c:v}.s[{LANE:0..=3}]"]
pub fn vmlsq_laneq_s32<const LANE: i32>(a: int32x4_t, b: int32x4_t, c: int32x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.8h, {b:v}.8h, {c:v}.h[{LANE:0..=7}]"]
pub fn vmlsq_laneq_u16<const LANE: i32>(a: uint16x8_t, b: uint16x8_t, c: uint16x8_t) -> uint16x8_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.4s, {b:v}.4s, {c:v}.s[{LANE:0..=3}]"]
pub fn vmlsq_laneq_u32<const LANE: i32>(a: uint32x4_t, b: uint32x4_t, c: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
pub fn vmlsq_n_f32(a: float32x4_t, b: float32x4_t, c: f32) -> float32x4_t {
    let r0: float32x4_t;
    unsafe { asm!("fmul {v1:v}.4s, {v1:v}.4s, {v2:v}.s[0]", "fsub {v0:v}.4s, {v0:v}.4s, {v1:v}.4s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, v2 = inlateout(vreg) c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmlsq_n_s16(a: int16x8_t, b: int16x8_t, c: i16) -> int16x8_t {
    let r0: int16x8_t;
    unsafe { asm!("dup {v2:v}.8h, {x0:w}", "mls {v0:v}.8h, {v2:v}.8h, {v1:v}.8h", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c as u32 => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmlsq_n_s32(a: int32x4_t, b: int32x4_t, c: i32) -> int32x4_t {
    let r0: int32x4_t;
    unsafe { asm!("dup {v2:v}.4s, {x0:w}", "mls {v0:v}.4s, {v2:v}.4s, {v1:v}.4s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmlsq_n_u16(a: uint16x8_t, b: uint16x8_t, c: u16) -> uint16x8_t {
    let r0: uint16x8_t;
    unsafe { asm!("dup {v2:v}.8h, {x0:w}", "mls {v0:v}.8h, {v2:v}.8h, {v1:v}.8h", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c as u32 => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmlsq_n_u32(a: uint32x4_t, b: uint32x4_t, c: u32) -> uint32x4_t {
    let r0: uint32x4_t;
    unsafe { asm!("dup {v2:v}.4s, {x0:w}", "mls {v0:v}.4s, {v2:v}.4s, {v1:v}.4s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.8h, {c:v}.8h, {b:v}.8h"]
pub fn vmlsq_s16(a: int16x8_t, b: int16x8_t, c: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.4s, {c:v}.4s, {b:v}.4s"]
pub fn vmlsq_s32(a: int32x4_t, b: int32x4_t, c: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.16b, {c:v}.16b, {b:v}.16b"]
pub fn vmlsq_s8(a: int8x16_t, b: int8x16_t, c: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.8h, {c:v}.8h, {b:v}.8h"]
pub fn vmlsq_u16(a: uint16x8_t, b: uint16x8_t, c: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.4s, {c:v}.4s, {b:v}.4s"]
pub fn vmlsq_u32(a: uint32x4_t, b: uint32x4_t, c: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mls {a:v}.16b, {c:v}.16b, {b:v}.16b"]
pub fn vmlsq_u8(a: uint8x16_t, b: uint8x16_t, c: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2s, {value:v}.s[0]"]
pub fn vmov_n_f32(value: f32) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{value}"]
pub fn vmov_n_f64(value: f64) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4h, {value:w}"]
pub fn vmov_n_p16(value: u16) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {value:x}"]
pub fn vmov_n_p64(value: u64) -> poly64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8b, {value:w}"]
pub fn vmov_n_p8(value: u8) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4h, {value:w}"]
pub fn vmov_n_s16(value: i16) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2s, {value:w}"]
pub fn vmov_n_s32(value: i32) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {value:x}"]
pub fn vmov_n_s64(value: i64) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8b, {value:w}"]
pub fn vmov_n_s8(value: i8) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4h, {value:w}"]
pub fn vmov_n_u16(value: u16) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2s, {value:w}"]
pub fn vmov_n_u32(value: u32) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {value:x}"]
pub fn vmov_n_u64(value: u64) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8b, {value:w}"]
pub fn vmov_n_u8(value: u8) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sshll2 {r:v}.4s, {a:v}.8h, #0"]
pub fn vmovl_high_s16(a: int16x8_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sshll2 {r:v}.2d, {a:v}.4s, #0"]
pub fn vmovl_high_s32(a: int32x4_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sshll2 {r:v}.8h, {a:v}.16b, #0"]
pub fn vmovl_high_s8(a: int8x16_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ushll2 {r:v}.4s, {a:v}.8h, #0"]
pub fn vmovl_high_u16(a: uint16x8_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ushll2 {r:v}.2d, {a:v}.4s, #0"]
pub fn vmovl_high_u32(a: uint32x4_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ushll2 {r:v}.8h, {a:v}.16b, #0"]
pub fn vmovl_high_u8(a: uint8x16_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sshll {r:v}.4s, {a:v}.4h, #0"]
pub fn vmovl_s16(a: int16x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sshll {r:v}.2d, {a:v}.2s, #0"]
pub fn vmovl_s32(a: int32x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sshll {r:v}.8h, {a:v}.8b, #0"]
pub fn vmovl_s8(a: int8x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ushll {r:v}.4s, {a:v}.4h, #0"]
pub fn vmovl_u16(a: uint16x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ushll {r:v}.2d, {a:v}.2s, #0"]
pub fn vmovl_u32(a: uint32x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ushll {r:v}.8h, {a:v}.8b, #0"]
pub fn vmovl_u8(a: uint8x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "xtn2 {a:v}.16b, {b:v}.8h"]
pub fn vmovn_high_s16(a: int8x8_t, b: int16x8_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "xtn2 {a:v}.8h, {b:v}.4s"]
pub fn vmovn_high_s32(a: int16x4_t, b: int32x4_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "xtn2 {a:v}.4s, {b:v}.2d"]
pub fn vmovn_high_s64(a: int32x2_t, b: int64x2_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "xtn2 {a:v}.16b, {b:v}.8h"]
pub fn vmovn_high_u16(a: uint8x8_t, b: uint16x8_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "xtn2 {a:v}.8h, {b:v}.4s"]
pub fn vmovn_high_u32(a: uint16x4_t, b: uint32x4_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "xtn2 {a:v}.4s, {b:v}.2d"]
pub fn vmovn_high_u64(a: uint32x2_t, b: uint64x2_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "xtn {r:v}.8b, {a:v}.8h"]
pub fn vmovn_s16(a: int16x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "xtn {r:v}.4h, {a:v}.4s"]
pub fn vmovn_s32(a: int32x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "xtn {r:v}.2s, {a:v}.2d"]
pub fn vmovn_s64(a: int64x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "xtn {r:v}.8b, {a:v}.8h"]
pub fn vmovn_u16(a: uint16x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "xtn {r:v}.4h, {a:v}.4s"]
pub fn vmovn_u32(a: uint32x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "xtn {r:v}.2s, {a:v}.2d"]
pub fn vmovn_u64(a: uint64x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4s, {value:v}.s[0]"]
pub fn vmovq_n_f32(value: f32) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2d, {value:v}.d[0]"]
pub fn vmovq_n_f64(value: f64) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8h, {value:w}"]
pub fn vmovq_n_p16(value: u16) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2d, {value:x}"]
pub fn vmovq_n_p64(value: u64) -> poly64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.16b, {value:w}"]
pub fn vmovq_n_p8(value: u8) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8h, {value:w}"]
pub fn vmovq_n_s16(value: i16) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4s, {value:w}"]
pub fn vmovq_n_s32(value: i32) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2d, {value:x}"]
pub fn vmovq_n_s64(value: i64) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.16b, {value:w}"]
pub fn vmovq_n_s8(value: i8) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.8h, {value:w}"]
pub fn vmovq_n_u16(value: u16) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.4s, {value:w}"]
pub fn vmovq_n_u32(value: u32) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.2d, {value:x}"]
pub fn vmovq_n_u64(value: u64) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "dup {r:v}.16b, {value:w}"]
pub fn vmovq_n_u8(value: u8) -> uint8x16_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmul {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vmul_f16(a: float16x4_t, b: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmul {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vmul_f32(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmul {r:d}, {a:d}, {b:d}"]
pub fn vmul_f64(a: float64x1_t, b: float64x1_t) -> float64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmul {r:v}.4h, {a:v}.4h, {v:v}.h[{LANE:0..=3}]"]
pub fn vmul_lane_f16<const LANE: i32>(a: float16x4_t, v: float16x4_t) -> float16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmul {r:v}.2s, {a:v}.2s, {b:v}.s[{LANE:0..=1}]"]
pub fn vmul_lane_f32<const LANE: i32>(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmul {r:d}, {a:d}, {b:d} // {LANE:0..=0}"]
pub fn vmul_lane_f64<const LANE: i32>(a: float64x1_t, b: float64x1_t) -> float64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.4h, {a:v}.4h, {b:v}.h[{LANE:0..=3}]"]
pub fn vmul_lane_s16<const LANE: i32>(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.2s, {a:v}.2s, {b:v}.s[{LANE:0..=1}]"]
pub fn vmul_lane_s32<const LANE: i32>(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.4h, {a:v}.4h, {b:v}.h[{LANE:0..=3}]"]
pub fn vmul_lane_u16<const LANE: i32>(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.2s, {a:v}.2s, {b:v}.s[{LANE:0..=1}]"]
pub fn vmul_lane_u32<const LANE: i32>(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmul {r:v}.4h, {a:v}.4h, {b:v}.h[{LANE:0..=7}]"]
pub fn vmul_laneq_f16<const LANE: i32>(a: float16x4_t, b: float16x8_t) -> float16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmul {r:v}.2s, {a:v}.2s, {b:v}.s[{LANE:0..=3}]"]
pub fn vmul_laneq_f32<const LANE: i32>(a: float32x2_t, b: float32x4_t) -> float32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub fn vmul_laneq_f64<const LANE: i32>(a: float64x1_t, b: float64x2_t) -> float64x1_t {
    let r0: float64x1_t;
    unsafe { asm!("mov {v1:d}, {v1:v}.d[{n0}]", "fmul {v0:d}, {v0:d}, {v1:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.4h, {a:v}.4h, {b:v}.h[{LANE:0..=7}]"]
pub fn vmul_laneq_s16<const LANE: i32>(a: int16x4_t, b: int16x8_t) -> int16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.2s, {a:v}.2s, {b:v}.s[{LANE:0..=3}]"]
pub fn vmul_laneq_s32<const LANE: i32>(a: int32x2_t, b: int32x4_t) -> int32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.4h, {a:v}.4h, {b:v}.h[{LANE:0..=7}]"]
pub fn vmul_laneq_u16<const LANE: i32>(a: uint16x4_t, b: uint16x8_t) -> uint16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.2s, {a:v}.2s, {b:v}.s[{LANE:0..=3}]"]
pub fn vmul_laneq_u32<const LANE: i32>(a: uint32x2_t, b: uint32x4_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmul {r:v}.2s, {a:v}.2s, {b:v}.s[0]"]
pub fn vmul_n_f32(a: float32x2_t, b: f32) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmul {r:d}, {a:d}, {b:d}"]
pub fn vmul_n_f64(a: float64x1_t, b: f64) -> float64x1_t;

#[target_feature(enable = "neon")]
pub fn vmul_n_s16(a: int16x4_t, b: i16) -> int16x4_t {
    let r0: int16x4_t;
    unsafe { asm!("dup {v1:v}.4h, {x0:w}", "mul {v0:v}.4h, {v1:v}.4h, {v0:v}.4h", v0 = inlateout(vreg) a => r0, x0 = inlateout(reg) b as u32 => _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmul_n_s32(a: int32x2_t, b: i32) -> int32x2_t {
    let r0: int32x2_t;
    unsafe { asm!("dup {v1:v}.2s, {x0:w}", "mul {v0:v}.2s, {v1:v}.2s, {v0:v}.2s", v0 = inlateout(vreg) a => r0, x0 = inlateout(reg) b => _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmul_n_u16(a: uint16x4_t, b: u16) -> uint16x4_t {
    let r0: uint16x4_t;
    unsafe { asm!("dup {v1:v}.4h, {x0:w}", "mul {v0:v}.4h, {v1:v}.4h, {v0:v}.4h", v0 = inlateout(vreg) a => r0, x0 = inlateout(reg) b as u32 => _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmul_n_u32(a: uint32x2_t, b: u32) -> uint32x2_t {
    let r0: uint32x2_t;
    unsafe { asm!("dup {v1:v}.2s, {x0:w}", "mul {v0:v}.2s, {v1:v}.2s, {v0:v}.2s", v0 = inlateout(vreg) a => r0, x0 = inlateout(reg) b => _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "pmul {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vmul_p8(a: poly8x8_t, b: poly8x8_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.4h, {b:v}.4h, {a:v}.4h"]
pub fn vmul_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.2s, {b:v}.2s, {a:v}.2s"]
pub fn vmul_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vmul_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.4h, {b:v}.4h, {a:v}.4h"]
pub fn vmul_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.2s, {b:v}.2s, {a:v}.2s"]
pub fn vmul_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vmul_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmul {r:d}, {a:d}, {b:d} // {LANE:0..=0}"]
pub fn vmuld_lane_f64<const LANE: i32>(a: f64, b: float64x1_t) -> f64;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmul {r:d}, {a:d}, {b:v}.d[{LANE:0..=1}]"]
pub fn vmuld_laneq_f64<const LANE: i32>(a: f64, b: float64x2_t) -> f64;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smull2 {r:v}.4s, {a:v}.8h, {b:v}.h[{LANE:0..=3}]"]
pub fn vmull_high_lane_s16<const LANE: i32>(a: int16x8_t, b: int16x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smull2 {r:v}.2d, {a:v}.4s, {b:v}.s[{LANE:0..=1}]"]
pub fn vmull_high_lane_s32<const LANE: i32>(a: int32x4_t, b: int32x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umull2 {r:v}.4s, {a:v}.8h, {b:v}.h[{LANE:0..=3}]"]
pub fn vmull_high_lane_u16<const LANE: i32>(a: uint16x8_t, b: uint16x4_t) -> uint32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umull2 {r:v}.2d, {a:v}.4s, {b:v}.s[{LANE:0..=1}]"]
pub fn vmull_high_lane_u32<const LANE: i32>(a: uint32x4_t, b: uint32x2_t) -> uint64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smull2 {r:v}.4s, {a:v}.8h, {b:v}.h[{LANE:0..=7}]"]
pub fn vmull_high_laneq_s16<const LANE: i32>(a: int16x8_t, b: int16x8_t) -> int32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smull2 {r:v}.2d, {a:v}.4s, {b:v}.s[{LANE:0..=3}]"]
pub fn vmull_high_laneq_s32<const LANE: i32>(a: int32x4_t, b: int32x4_t) -> int64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umull2 {r:v}.4s, {a:v}.8h, {b:v}.h[{LANE:0..=7}]"]
pub fn vmull_high_laneq_u16<const LANE: i32>(a: uint16x8_t, b: uint16x8_t) -> uint32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umull2 {r:v}.2d, {a:v}.4s, {b:v}.s[{LANE:0..=3}]"]
pub fn vmull_high_laneq_u32<const LANE: i32>(a: uint32x4_t, b: uint32x4_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
pub fn vmull_high_n_s16(a: int16x8_t, b: i16) -> int32x4_t {
    let r0: int32x4_t;
    unsafe { asm!("dup v1.8h, w0", "smull2 v0.4s, v1.8h, v0.8h", in("v0") a, lateout("v0") r0, inlateout("x0") b as u32 => _, out("v1") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmull_high_n_s32(a: int32x4_t, b: i32) -> int64x2_t {
    let r0: int64x2_t;
    unsafe { asm!("dup v1.4s, w0", "smull2 v0.2d, v1.4s, v0.4s", in("v0") a, lateout("v0") r0, inlateout("x0") b => _, out("v1") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmull_high_n_u16(a: uint16x8_t, b: u16) -> uint32x4_t {
    let r0: uint32x4_t;
    unsafe { asm!("dup v1.8h, w0", "umull2 v0.4s, v1.8h, v0.8h", in("v0") a, lateout("v0") r0, inlateout("x0") b as u32 => _, out("v1") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmull_high_n_u32(a: uint32x4_t, b: u32) -> uint64x2_t {
    let r0: uint64x2_t;
    unsafe { asm!("dup v1.4s, w0", "umull2 v0.2d, v1.4s, v0.4s", in("v0") a, lateout("v0") r0, inlateout("x0") b => _, out("v1") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon,aes")]
pub fn vmull_high_p64(a: poly64x2_t, b: poly64x2_t) -> u128 {
    let r: uint8x16_t;
    unsafe { asm!("pmull2 {r:v}.1q, {a:v}.2d, {b:v}.2d", r = lateout(vreg) r, a = in(vreg) a, b = in(vreg) b, options(pure, nomem, nostack, preserves_flags)) };
    unsafe { transmute(r) }
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "pmull2 {r:v}.8h, {a:v}.16b, {b:v}.16b"]
pub fn vmull_high_p8(a: poly8x16_t, b: poly8x16_t) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smull2 {r:v}.4s, {b:v}.8h, {a:v}.8h"]
pub fn vmull_high_s16(a: int16x8_t, b: int16x8_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smull2 {r:v}.2d, {b:v}.4s, {a:v}.4s"]
pub fn vmull_high_s32(a: int32x4_t, b: int32x4_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smull2 {r:v}.8h, {b:v}.16b, {a:v}.16b"]
pub fn vmull_high_s8(a: int8x16_t, b: int8x16_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umull2 {r:v}.4s, {b:v}.8h, {a:v}.8h"]
pub fn vmull_high_u16(a: uint16x8_t, b: uint16x8_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umull2 {r:v}.2d, {b:v}.4s, {a:v}.4s"]
pub fn vmull_high_u32(a: uint32x4_t, b: uint32x4_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umull2 {r:v}.8h, {b:v}.16b, {a:v}.16b"]
pub fn vmull_high_u8(a: uint8x16_t, b: uint8x16_t) -> uint16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smull {r:v}.4s, {a:v}.4h, {b:v}.h[{LANE:0..=3}]"]
pub fn vmull_lane_s16<const LANE: i32>(a: int16x4_t, b: int16x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smull {r:v}.2d, {a:v}.2s, {b:v}.s[{LANE:0..=1}]"]
pub fn vmull_lane_s32<const LANE: i32>(a: int32x2_t, b: int32x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umull {r:v}.4s, {a:v}.4h, {b:v}.h[{LANE:0..=3}]"]
pub fn vmull_lane_u16<const LANE: i32>(a: uint16x4_t, b: uint16x4_t) -> uint32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umull {r:v}.2d, {a:v}.2s, {b:v}.s[{LANE:0..=1}]"]
pub fn vmull_lane_u32<const LANE: i32>(a: uint32x2_t, b: uint32x2_t) -> uint64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smull {r:v}.4s, {a:v}.4h, {b:v}.h[{LANE:0..=7}]"]
pub fn vmull_laneq_s16<const LANE: i32>(a: int16x4_t, b: int16x8_t) -> int32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smull {r:v}.2d, {a:v}.2s, {b:v}.s[{LANE:0..=3}]"]
pub fn vmull_laneq_s32<const LANE: i32>(a: int32x2_t, b: int32x4_t) -> int64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umull {r:v}.4s, {a:v}.4h, {b:v}.h[{LANE:0..=7}]"]
pub fn vmull_laneq_u16<const LANE: i32>(a: uint16x4_t, b: uint16x8_t) -> uint32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umull {r:v}.2d, {a:v}.2s, {b:v}.s[{LANE:0..=3}]"]
pub fn vmull_laneq_u32<const LANE: i32>(a: uint32x2_t, b: uint32x4_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
pub fn vmull_n_s16(a: int16x4_t, b: i16) -> int32x4_t {
    let r0: int32x4_t;
    unsafe { asm!("dup v1.4h, w0", "smull v0.4s, v1.4h, v0.4h", in("v0") a, lateout("v0") r0, inlateout("x0") b as u32 => _, out("v1") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmull_n_s32(a: int32x2_t, b: i32) -> int64x2_t {
    let r0: int64x2_t;
    unsafe { asm!("dup v1.2s, w0", "smull v0.2d, v1.2s, v0.2s", in("v0") a, lateout("v0") r0, inlateout("x0") b => _, out("v1") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmull_n_u16(a: uint16x4_t, b: u16) -> uint32x4_t {
    let r0: uint32x4_t;
    unsafe { asm!("dup v1.4h, w0", "umull v0.4s, v1.4h, v0.4h", in("v0") a, lateout("v0") r0, inlateout("x0") b as u32 => _, out("v1") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmull_n_u32(a: uint32x2_t, b: u32) -> uint64x2_t {
    let r0: uint64x2_t;
    unsafe { asm!("dup v1.2s, w0", "umull v0.2d, v1.2s, v0.2s", in("v0") a, lateout("v0") r0, inlateout("x0") b => _, out("v1") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon,aes")]
pub fn vmull_p64(a: u64, b: u64) -> u128 {
    let r0: uint8x16_t;
    unsafe { asm!("fmov {v0:d}, {x1:x}", "fmov {v1:d}, {x0:x}", "pmull {v0:v}.1q, {v1:v}.1d, {v0:v}.1d", x0 = inlateout(reg) a => _, x1 = inlateout(reg) b => _, v0 = lateout(vreg) r0, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    unsafe { transmute(r0) }
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "pmull {r:v}.8h, {a:v}.8b, {b:v}.8b"]
pub fn vmull_p8(a: poly8x8_t, b: poly8x8_t) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smull {r:v}.4s, {b:v}.4h, {a:v}.4h"]
pub fn vmull_s16(a: int16x4_t, b: int16x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smull {r:v}.2d, {b:v}.2s, {a:v}.2s"]
pub fn vmull_s32(a: int32x2_t, b: int32x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smull {r:v}.8h, {b:v}.8b, {a:v}.8b"]
pub fn vmull_s8(a: int8x8_t, b: int8x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umull {r:v}.4s, {b:v}.4h, {a:v}.4h"]
pub fn vmull_u16(a: uint16x4_t, b: uint16x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umull {r:v}.2d, {b:v}.2s, {a:v}.2s"]
pub fn vmull_u32(a: uint32x2_t, b: uint32x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umull {r:v}.8h, {b:v}.8b, {a:v}.8b"]
pub fn vmull_u8(a: uint8x8_t, b: uint8x8_t) -> uint16x8_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmul {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vmulq_f16(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmul {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vmulq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmul {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vmulq_f64(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmul {r:v}.8h, {a:v}.8h, {v:v}.h[{LANE:0..=3}]"]
pub fn vmulq_lane_f16<const LANE: i32>(a: float16x8_t, v: float16x4_t) -> float16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmul {r:v}.4s, {a:v}.4s, {b:v}.s[{LANE:0..=1}]"]
pub fn vmulq_lane_f32<const LANE: i32>(a: float32x4_t, b: float32x2_t) -> float32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmul {r:v}.2d, {a:v}.2d, {b:v}.d[0] // {LANE:0..=0}"]
pub fn vmulq_lane_f64<const LANE: i32>(a: float64x2_t, b: float64x1_t) -> float64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.8h, {a:v}.8h, {b:v}.h[{LANE:0..=3}]"]
pub fn vmulq_lane_s16<const LANE: i32>(a: int16x8_t, b: int16x4_t) -> int16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.4s, {a:v}.4s, {b:v}.s[{LANE:0..=1}]"]
pub fn vmulq_lane_s32<const LANE: i32>(a: int32x4_t, b: int32x2_t) -> int32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.8h, {a:v}.8h, {b:v}.h[{LANE:0..=3}]"]
pub fn vmulq_lane_u16<const LANE: i32>(a: uint16x8_t, b: uint16x4_t) -> uint16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.4s, {a:v}.4s, {b:v}.s[{LANE:0..=1}]"]
pub fn vmulq_lane_u32<const LANE: i32>(a: uint32x4_t, b: uint32x2_t) -> uint32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmul {r:v}.8h, {a:v}.8h, {b:v}.h[{LANE:0..=7}]"]
pub fn vmulq_laneq_f16<const LANE: i32>(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmul {r:v}.4s, {a:v}.4s, {b:v}.s[{LANE:0..=3}]"]
pub fn vmulq_laneq_f32<const LANE: i32>(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmul {r:v}.2d, {a:v}.2d, {b:v}.d[{LANE:0..=1}]"]
pub fn vmulq_laneq_f64<const LANE: i32>(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.8h, {a:v}.8h, {b:v}.h[{LANE:0..=7}]"]
pub fn vmulq_laneq_s16<const LANE: i32>(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.4s, {a:v}.4s, {b:v}.s[{LANE:0..=3}]"]
pub fn vmulq_laneq_s32<const LANE: i32>(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.8h, {a:v}.8h, {b:v}.h[{LANE:0..=7}]"]
pub fn vmulq_laneq_u16<const LANE: i32>(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.4s, {a:v}.4s, {b:v}.s[{LANE:0..=3}]"]
pub fn vmulq_laneq_u32<const LANE: i32>(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmul {r:v}.4s, {a:v}.4s, {b:v}.s[0]"]
pub fn vmulq_n_f32(a: float32x4_t, b: f32) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmul {r:v}.2d, {a:v}.2d, {b:v}.d[0]"]
pub fn vmulq_n_f64(a: float64x2_t, b: f64) -> float64x2_t;

#[target_feature(enable = "neon")]
pub fn vmulq_n_s16(a: int16x8_t, b: i16) -> int16x8_t {
    let r0: int16x8_t;
    unsafe { asm!("dup {v1:v}.8h, {x0:w}", "mul {v0:v}.8h, {v1:v}.8h, {v0:v}.8h", v0 = inlateout(vreg) a => r0, x0 = inlateout(reg) b as u32 => _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmulq_n_s32(a: int32x4_t, b: i32) -> int32x4_t {
    let r0: int32x4_t;
    unsafe { asm!("dup {v1:v}.4s, {x0:w}", "mul {v0:v}.4s, {v1:v}.4s, {v0:v}.4s", v0 = inlateout(vreg) a => r0, x0 = inlateout(reg) b => _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmulq_n_u16(a: uint16x8_t, b: u16) -> uint16x8_t {
    let r0: uint16x8_t;
    unsafe { asm!("dup {v1:v}.8h, {x0:w}", "mul {v0:v}.8h, {v1:v}.8h, {v0:v}.8h", v0 = inlateout(vreg) a => r0, x0 = inlateout(reg) b as u32 => _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vmulq_n_u32(a: uint32x4_t, b: u32) -> uint32x4_t {
    let r0: uint32x4_t;
    unsafe { asm!("dup {v1:v}.4s, {x0:w}", "mul {v0:v}.4s, {v1:v}.4s, {v0:v}.4s", v0 = inlateout(vreg) a => r0, x0 = inlateout(reg) b => _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "pmul {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vmulq_p8(a: poly8x16_t, b: poly8x16_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.8h, {b:v}.8h, {a:v}.8h"]
pub fn vmulq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.4s, {b:v}.4s, {a:v}.4s"]
pub fn vmulq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vmulq_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.8h, {b:v}.8h, {a:v}.8h"]
pub fn vmulq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.4s, {b:v}.4s, {a:v}.4s"]
pub fn vmulq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mul {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vmulq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmul {r:s}, {a:s}, {b:v}.s[{LANE:0..=1}]"]
pub fn vmuls_lane_f32<const LANE: i32>(a: f32, b: float32x2_t) -> f32;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmul {r:s}, {a:s}, {b:v}.s[{LANE:0..=3}]"]
pub fn vmuls_laneq_f32<const LANE: i32>(a: f32, b: float32x4_t) -> f32;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmulx {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vmulx_f16(a: float16x4_t, b: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmulx {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vmulx_f32(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmulx {r:d}, {a:d}, {b:d}"]
pub fn vmulx_f64(a: float64x1_t, b: float64x1_t) -> float64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmulx {r:v}.4h, {a:v}.4h, {b:v}.h[{LANE:0..=3}]"]
pub fn vmulx_lane_f16<const LANE: i32>(a: float16x4_t, b: float16x4_t) -> float16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmulx {r:v}.2s, {a:v}.2s, {b:v}.s[{LANE:0..=1}]"]
pub fn vmulx_lane_f32<const LANE: i32>(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmulx {r:d}, {a:d}, {b:d} // {LANE:0..=0}"]
pub fn vmulx_lane_f64<const LANE: i32>(a: float64x1_t, b: float64x1_t) -> float64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmulx {r:v}.4h, {a:v}.4h, {b:v}.h[{LANE:0..=7}]"]
pub fn vmulx_laneq_f16<const LANE: i32>(a: float16x4_t, b: float16x8_t) -> float16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmulx {r:v}.2s, {a:v}.2s, {b:v}.s[{LANE:0..=3}]"]
pub fn vmulx_laneq_f32<const LANE: i32>(a: float32x2_t, b: float32x4_t) -> float32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub fn vmulx_laneq_f64<const LANE: i32>(a: float64x1_t, b: float64x2_t) -> float64x1_t {
    let r0: float64x1_t;
    unsafe { asm!("mov {x8:x}, {v1:v}.d[{n0}]", "fmov {v1:d}, {x8:x}", "fmulx {v0:d}, {v0:d}, {v1:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x8 = out(reg) _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmulx {r:d}, {a:d}, {b:d}"]
pub fn vmulxd_f64(a: f64, b: f64) -> f64;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmulx {r:d}, {a:d}, {b:d} // {LANE:0..=0}"]
pub fn vmulxd_lane_f64<const LANE: i32>(a: f64, b: float64x1_t) -> f64;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmulx {r:d}, {a:d}, {b:v}.d[{LANE:0..=1}]"]
pub fn vmulxd_laneq_f64<const LANE: i32>(a: f64, b: float64x2_t) -> f64;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmulx {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vmulxq_f16(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmulx {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vmulxq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmulx {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vmulxq_f64(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmulx {r:v}.8h, {a:v}.8h, {b:v}.h[{LANE:0..=3}]"]
pub fn vmulxq_lane_f16<const LANE: i32>(a: float16x8_t, b: float16x4_t) -> float16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmulx {r:v}.4s, {a:v}.4s, {b:v}.s[{LANE:0..=1}]"]
pub fn vmulxq_lane_f32<const LANE: i32>(a: float32x4_t, b: float32x2_t) -> float32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmulx {r:v}.2d, {a:v}.2d, {b:v}.d[0] // {LANE:0..=0}"]
pub fn vmulxq_lane_f64<const LANE: i32>(a: float64x2_t, b: float64x1_t) -> float64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmulx {r:v}.8h, {a:v}.8h, {b:v}.h[{LANE:0..=7}]"]
pub fn vmulxq_laneq_f16<const LANE: i32>(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmulx {r:v}.4s, {a:v}.4s, {b:v}.s[{LANE:0..=3}]"]
pub fn vmulxq_laneq_f32<const LANE: i32>(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmulx {r:v}.2d, {a:v}.2d, {b:v}.d[{LANE:0..=1}]"]
pub fn vmulxq_laneq_f64<const LANE: i32>(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmulx {r:s}, {a:s}, {b:s}"]
pub fn vmulxs_f32(a: f32, b: f32) -> f32;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmulx {r:s}, {a:s}, {b:v}.s[{LANE:0..=1}]"]
pub fn vmulxs_lane_f32<const LANE: i32>(a: f32, b: float32x2_t) -> f32;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmulx {r:s}, {a:s}, {b:v}.s[{LANE:0..=3}]"]
pub fn vmulxs_laneq_f32<const LANE: i32>(a: f32, b: float32x4_t) -> f32;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mvn {r:v}.8b, {a:v}.8b"]
pub fn vmvn_p8(a: poly8x8_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mvn {r:v}.8b, {a:v}.8b"]
pub fn vmvn_s16(a: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mvn {r:v}.8b, {a:v}.8b"]
pub fn vmvn_s32(a: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mvn {r:v}.8b, {a:v}.8b"]
pub fn vmvn_s8(a: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mvn {r:v}.8b, {a:v}.8b"]
pub fn vmvn_u16(a: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mvn {r:v}.8b, {a:v}.8b"]
pub fn vmvn_u32(a: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mvn {r:v}.8b, {a:v}.8b"]
pub fn vmvn_u8(a: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mvn {r:v}.16b, {a:v}.16b"]
pub fn vmvnq_p8(a: poly8x16_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mvn {r:v}.16b, {a:v}.16b"]
pub fn vmvnq_s16(a: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mvn {r:v}.16b, {a:v}.16b"]
pub fn vmvnq_s32(a: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mvn {r:v}.16b, {a:v}.16b"]
pub fn vmvnq_s8(a: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mvn {r:v}.16b, {a:v}.16b"]
pub fn vmvnq_u16(a: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mvn {r:v}.16b, {a:v}.16b"]
pub fn vmvnq_u32(a: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mvn {r:v}.16b, {a:v}.16b"]
pub fn vmvnq_u8(a: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fneg {r:v}.4h, {a:v}.4h"]
pub fn vneg_f16(a: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fneg {r:v}.2s, {a:v}.2s"]
pub fn vneg_f32(a: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fneg {r:d}, {a:d}"]
pub fn vneg_f64(a: float64x1_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "neg {r:v}.4h, {a:v}.4h"]
pub fn vneg_s16(a: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "neg {r:v}.2s, {a:v}.2s"]
pub fn vneg_s32(a: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "neg {r:d}, {a:d}"]
pub fn vneg_s64(a: int64x1_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "neg {r:v}.8b, {a:v}.8b"]
pub fn vneg_s8(a: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "neg {r:x}, {a:x}"]
pub fn vnegd_s64(a: i64) -> i64;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fneg {r:v}.8h, {a:v}.8h"]
pub fn vnegq_f16(a: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fneg {r:v}.4s, {a:v}.4s"]
pub fn vnegq_f32(a: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fneg {r:v}.2d, {a:v}.2d"]
pub fn vnegq_f64(a: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "neg {r:v}.8h, {a:v}.8h"]
pub fn vnegq_s16(a: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "neg {r:v}.4s, {a:v}.4s"]
pub fn vnegq_s32(a: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "neg {r:v}.2d, {a:v}.2d"]
pub fn vnegq_s64(a: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "neg {r:v}.16b, {a:v}.16b"]
pub fn vnegq_s8(a: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orn {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vorn_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orn {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vorn_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orn {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vorn_s64(a: int64x1_t, b: int64x1_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orn {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vorn_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orn {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vorn_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orn {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vorn_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orn {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vorn_u64(a: uint64x1_t, b: uint64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orn {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vorn_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orn {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vornq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orn {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vornq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orn {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vornq_s64(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orn {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vornq_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orn {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vornq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orn {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vornq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orn {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vornq_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orn {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vornq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orr {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vorr_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orr {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vorr_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orr {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vorr_s64(a: int64x1_t, b: int64x1_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orr {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vorr_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orr {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vorr_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orr {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vorr_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orr {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vorr_u64(a: uint64x1_t, b: uint64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orr {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vorr_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orr {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vorrq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orr {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vorrq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orr {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vorrq_s64(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orr {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vorrq_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orr {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vorrq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orr {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vorrq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orr {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vorrq_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "orr {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vorrq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sadalp {a:v}.2s, {b:v}.4h"]
pub fn vpadal_s16(a: int32x2_t, b: int16x4_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sadalp {a:v}.1d, {b:v}.2s"]
pub fn vpadal_s32(a: int64x1_t, b: int32x2_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sadalp {a:v}.4h, {b:v}.8b"]
pub fn vpadal_s8(a: int16x4_t, b: int8x8_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uadalp {a:v}.2s, {b:v}.4h"]
pub fn vpadal_u16(a: uint32x2_t, b: uint16x4_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uadalp {a:v}.1d, {b:v}.2s"]
pub fn vpadal_u32(a: uint64x1_t, b: uint32x2_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uadalp {a:v}.4h, {b:v}.8b"]
pub fn vpadal_u8(a: uint16x4_t, b: uint8x8_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sadalp {a:v}.4s, {b:v}.8h"]
pub fn vpadalq_s16(a: int32x4_t, b: int16x8_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sadalp {a:v}.2d, {b:v}.4s"]
pub fn vpadalq_s32(a: int64x2_t, b: int32x4_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sadalp {a:v}.8h, {b:v}.16b"]
pub fn vpadalq_s8(a: int16x8_t, b: int8x16_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uadalp {a:v}.4s, {b:v}.8h"]
pub fn vpadalq_u16(a: uint32x4_t, b: uint16x8_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uadalp {a:v}.2d, {b:v}.4s"]
pub fn vpadalq_u32(a: uint64x2_t, b: uint32x4_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uadalp {a:v}.8h, {b:v}.16b"]
pub fn vpadalq_u8(a: uint16x8_t, b: uint8x16_t) -> uint16x8_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "faddp {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vpadd_f16(a: float16x4_t, b: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "faddp {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vpadd_f32(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addp {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vpadd_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addp {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vpadd_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addp {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vpadd_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addp {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vpadd_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addp {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vpadd_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addp {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vpadd_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "faddp {r:d}, {a:v}.2d"]
pub fn vpaddd_f64(a: float64x2_t) -> f64;

#[target_feature(enable = "neon")]
pub fn vpaddd_s64(a: int64x2_t) -> i64 {
    let r0: i64;
    unsafe { asm!("addp {v0:d}, {v0:v}.2d", "fmov {x0:x}, {v0:d}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vpaddd_u64(a: uint64x2_t) -> u64 {
    let r0: u64;
    unsafe { asm!("addp {v0:d}, {v0:v}.2d", "fmov {x0:x}, {v0:d}", v0 = inlateout(vreg) a => _, x0 = lateout(reg) r0, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "saddlp {r:v}.2s, {a:v}.4h"]
pub fn vpaddl_s16(a: int16x4_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "saddlp {r:v}.1d, {a:v}.2s"]
pub fn vpaddl_s32(a: int32x2_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "saddlp {r:v}.4h, {a:v}.8b"]
pub fn vpaddl_s8(a: int8x8_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uaddlp {r:v}.2s, {a:v}.4h"]
pub fn vpaddl_u16(a: uint16x4_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uaddlp {r:v}.1d, {a:v}.2s"]
pub fn vpaddl_u32(a: uint32x2_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uaddlp {r:v}.4h, {a:v}.8b"]
pub fn vpaddl_u8(a: uint8x8_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "saddlp {r:v}.4s, {a:v}.8h"]
pub fn vpaddlq_s16(a: int16x8_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "saddlp {r:v}.2d, {a:v}.4s"]
pub fn vpaddlq_s32(a: int32x4_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "saddlp {r:v}.8h, {a:v}.16b"]
pub fn vpaddlq_s8(a: int8x16_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uaddlp {r:v}.4s, {a:v}.8h"]
pub fn vpaddlq_u16(a: uint16x8_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uaddlp {r:v}.2d, {a:v}.4s"]
pub fn vpaddlq_u32(a: uint32x4_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uaddlp {r:v}.8h, {a:v}.16b"]
pub fn vpaddlq_u8(a: uint8x16_t) -> uint16x8_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "faddp {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vpaddq_f16(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "faddp {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vpaddq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "faddp {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vpaddq_f64(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addp {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vpaddq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addp {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vpaddq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addp {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vpaddq_s64(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addp {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vpaddq_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addp {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vpaddq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addp {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vpaddq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addp {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vpaddq_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "addp {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vpaddq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "faddp {r:s}, {a:v}.2s"]
pub fn vpadds_f32(a: float32x2_t) -> f32;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmaxp {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vpmax_f16(a: float16x4_t, b: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmaxp {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vpmax_f32(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smaxp {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vpmax_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smaxp {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vpmax_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smaxp {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vpmax_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umaxp {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vpmax_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umaxp {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vpmax_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umaxp {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vpmax_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmaxnmp {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vpmaxnm_f16(a: float16x4_t, b: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmaxnmp {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vpmaxnm_f32(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmaxnmp {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vpmaxnmq_f16(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmaxnmp {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vpmaxnmq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmaxnmp {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vpmaxnmq_f64(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmaxnmp {r:d}, {a:v}.2d"]
pub fn vpmaxnmqd_f64(a: float64x2_t) -> f64;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmaxnmp {r:s}, {a:v}.2s"]
pub fn vpmaxnms_f32(a: float32x2_t) -> f32;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fmaxp {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vpmaxq_f16(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmaxp {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vpmaxq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmaxp {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vpmaxq_f64(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smaxp {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vpmaxq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smaxp {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vpmaxq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "smaxp {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vpmaxq_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umaxp {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vpmaxq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umaxp {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vpmaxq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "umaxp {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vpmaxq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmaxp {r:d}, {a:v}.2d"]
pub fn vpmaxqd_f64(a: float64x2_t) -> f64;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmaxp {r:s}, {a:v}.2s"]
pub fn vpmaxs_f32(a: float32x2_t) -> f32;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fminp {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vpmin_f16(a: float16x4_t, b: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fminp {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vpmin_f32(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sminp {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vpmin_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sminp {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vpmin_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sminp {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vpmin_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uminp {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vpmin_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uminp {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vpmin_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uminp {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vpmin_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fminnmp {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vpminnm_f16(a: float16x4_t, b: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fminnmp {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vpminnm_f32(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fminnmp {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vpminnmq_f16(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fminnmp {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vpminnmq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fminnmp {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vpminnmq_f64(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fminnmp {r:d}, {a:v}.2d"]
pub fn vpminnmqd_f64(a: float64x2_t) -> f64;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fminnmp {r:s}, {a:v}.2s"]
pub fn vpminnms_f32(a: float32x2_t) -> f32;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fminp {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vpminq_f16(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fminp {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vpminq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fminp {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vpminq_f64(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sminp {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vpminq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sminp {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vpminq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sminp {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vpminq_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uminp {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vpminq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uminp {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vpminq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uminp {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vpminq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fminp {r:d}, {a:v}.2d"]
pub fn vpminqd_f64(a: float64x2_t) -> f64;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fminp {r:s}, {a:v}.2s"]
pub fn vpmins_f32(a: float32x2_t) -> f32;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqabs {r:v}.4h, {a:v}.4h"]
pub fn vqabs_s16(a: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqabs {r:v}.2s, {a:v}.2s"]
pub fn vqabs_s32(a: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqabs {r:d}, {a:d}"]
pub fn vqabs_s64(a: int64x1_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqabs {r:v}.8b, {a:v}.8b"]
pub fn vqabs_s8(a: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
pub fn vqabsb_s8(a: i8) -> i8 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.8b, {x0:w}", "sqabs {v0:v}.8b, {v0:v}.8b", "smov {x0:w}, {v0:v}.b[0]", x0 = inlateout(reg) a as u32 => r0, v0 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i8
}

#[target_feature(enable = "neon")]
pub fn vqabsd_s64(a: i64) -> i64 {
    let r0: i64;
    unsafe { asm!("fmov {v0:d}, {x0:x}", "sqabs {v0:d}, {v0:d}", "fmov {x0:x}, {v0:d}", x0 = inlateout(reg) a => r0, v0 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqabsh_s16(a: i16) -> i16 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.4h, {x0:w}", "sqabs {v0:v}.4h, {v0:v}.4h", "smov {x0:w}, {v0:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, v0 = out(vreg_low16) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqabs {r:v}.8h, {a:v}.8h"]
pub fn vqabsq_s16(a: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqabs {r:v}.4s, {a:v}.4s"]
pub fn vqabsq_s32(a: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqabs {r:v}.2d, {a:v}.2d"]
pub fn vqabsq_s64(a: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqabs {r:v}.16b, {a:v}.16b"]
pub fn vqabsq_s8(a: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
pub fn vqabss_s32(a: i32) -> i32 {
    let r0: i32;
    unsafe { asm!("fmov {v0:s}, {x0:w}", "sqabs {v0:s}, {v0:s}", "fmov {x0:w}, {v0:s}", x0 = inlateout(reg) a => r0, v0 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqadd {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vqadd_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqadd {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vqadd_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqadd {r:d}, {a:d}, {b:d}"]
pub fn vqadd_s64(a: int64x1_t, b: int64x1_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqadd {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vqadd_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqadd {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vqadd_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqadd {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vqadd_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqadd {r:d}, {a:d}, {b:d}"]
pub fn vqadd_u64(a: uint64x1_t, b: uint64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqadd {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vqadd_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
pub fn vqaddb_s8(a: i8, b: i8) -> i8 {
    let r0: u32;
    unsafe { asm!("fmov {v0:s}, {x0:w}", "fmov {v1:s}, {x1:w}", "sqadd {v0:v}.8b, {v0:v}.8b, {v1:v}.8b", "smov {x0:w}, {v0:v}.b[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i8
}

#[target_feature(enable = "neon")]
pub fn vqaddb_u8(a: u8, b: u8) -> u8 {
    let r0: u32;
    unsafe { asm!("fmov {v0:s}, {x0:w}", "fmov {v1:s}, {x1:w}", "uqadd {v0:v}.8b, {v0:v}.8b, {v1:v}.8b", "umov {x0:w}, {v0:v}.b[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u8
}

#[target_feature(enable = "neon")]
pub fn vqaddd_s64(a: i64, b: i64) -> i64 {
    let r0: i64;
    unsafe { asm!("fmov {v0:d}, {x1:x}", "fmov {v1:d}, {x0:x}", "sqadd {v0:d}, {v1:d}, {v0:d}", "fmov {x0:x}, {v0:d}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqaddd_u64(a: u64, b: u64) -> u64 {
    let r0: u64;
    unsafe { asm!("fmov {v0:d}, {x1:x}", "fmov {v1:d}, {x0:x}", "uqadd {v0:d}, {v1:d}, {v0:d}", "fmov {x0:x}, {v0:d}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqaddh_s16(a: i16, b: i16) -> i16 {
    let r0: u32;
    unsafe { asm!("fmov {v0:s}, {x0:w}", "fmov {v1:s}, {x1:w}", "sqadd {v0:v}.4h, {v0:v}.4h, {v1:v}.4h", "smov {x0:w}, {v0:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = out(vreg_low16) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[target_feature(enable = "neon")]
pub fn vqaddh_u16(a: u16, b: u16) -> u16 {
    let r0: u32;
    unsafe { asm!("fmov {v0:s}, {x0:w}", "fmov {v1:s}, {x1:w}", "uqadd {v0:v}.4h, {v0:v}.4h, {v1:v}.4h", "umov {x0:w}, {v0:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = out(vreg_low16) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u16
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqadd {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vqaddq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqadd {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vqaddq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqadd {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vqaddq_s64(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqadd {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vqaddq_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqadd {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vqaddq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqadd {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vqaddq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqadd {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vqaddq_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqadd {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vqaddq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
pub fn vqadds_s32(a: i32, b: i32) -> i32 {
    let r0: i32;
    unsafe { asm!("fmov {v0:s}, {x1:w}", "fmov {v1:s}, {x0:w}", "sqadd {v0:s}, {v1:s}, {v0:s}", "fmov {x0:w}, {v0:s}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqadds_u32(a: u32, b: u32) -> u32 {
    let r0: u32;
    unsafe { asm!("fmov {v0:s}, {x1:w}", "fmov {v1:s}, {x0:w}", "uqadd {v0:s}, {v1:s}, {v0:s}", "fmov {x0:w}, {v0:s}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmlal2 {a:v}.4s, {b:v}.8h, {c:v}.h[{N:0..=3}]"]
pub fn vqdmlal_high_lane_s16<const N: i32>(a: int32x4_t, b: int16x8_t, c: int16x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmlal2 {a:v}.2d, {b:v}.4s, {c:v}.s[{N:0..=1}]"]
pub fn vqdmlal_high_lane_s32<const N: i32>(a: int64x2_t, b: int32x4_t, c: int32x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmlal2 {a:v}.4s, {b:v}.8h, {c:v}.h[{N:0..=7}]"]
pub fn vqdmlal_high_laneq_s16<const N: i32>(a: int32x4_t, b: int16x8_t, c: int16x8_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmlal2 {a:v}.2d, {b:v}.4s, {c:v}.s[{N:0..=3}]"]
pub fn vqdmlal_high_laneq_s32<const N: i32>(a: int64x2_t, b: int32x4_t, c: int32x4_t) -> int64x2_t;

#[target_feature(enable = "neon")]
pub fn vqdmlal_high_n_s16(a: int32x4_t, b: int16x8_t, c: i16) -> int32x4_t {
    let r0: int32x4_t;
    unsafe { asm!("dup {v2:v}.8h, {x0:w}", "sqdmlal2 {v0:v}.4s, {v1:v}.8h, {v2:v}.8h", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c as u32 => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqdmlal_high_n_s32(a: int64x2_t, b: int32x4_t, c: i32) -> int64x2_t {
    let r0: int64x2_t;
    unsafe { asm!("dup {v2:v}.4s, {x0:w}", "sqdmlal2 {v0:v}.2d, {v1:v}.4s, {v2:v}.4s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmlal2 {a:v}.4s, {b:v}.8h, {c:v}.8h"]
pub fn vqdmlal_high_s16(a: int32x4_t, b: int16x8_t, c: int16x8_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmlal2 {a:v}.2d, {b:v}.4s, {c:v}.4s"]
pub fn vqdmlal_high_s32(a: int64x2_t, b: int32x4_t, c: int32x4_t) -> int64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmlal {a:v}.4s, {b:v}.4h, {c:v}.h[{N:0..=3}]"]
pub fn vqdmlal_lane_s16<const N: i32>(a: int32x4_t, b: int16x4_t, c: int16x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmlal {a:v}.2d, {b:v}.2s, {c:v}.s[{N:0..=1}]"]
pub fn vqdmlal_lane_s32<const N: i32>(a: int64x2_t, b: int32x2_t, c: int32x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmlal {a:v}.4s, {b:v}.4h, {c:v}.h[{N:0..=7}]"]
pub fn vqdmlal_laneq_s16<const N: i32>(a: int32x4_t, b: int16x4_t, c: int16x8_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmlal {a:v}.2d, {b:v}.2s, {c:v}.s[{N:0..=3}]"]
pub fn vqdmlal_laneq_s32<const N: i32>(a: int64x2_t, b: int32x2_t, c: int32x4_t) -> int64x2_t;

#[target_feature(enable = "neon")]
pub fn vqdmlal_n_s16(a: int32x4_t, b: int16x4_t, c: i16) -> int32x4_t {
    let r0: int32x4_t;
    unsafe { asm!("dup {v2:v}.4h, {x0:w}", "sqdmlal {v0:v}.4s, {v1:v}.4h, {v2:v}.4h", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c as u32 => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqdmlal_n_s32(a: int64x2_t, b: int32x2_t, c: i32) -> int64x2_t {
    let r0: int64x2_t;
    unsafe { asm!("dup {v2:v}.2s, {x0:w}", "sqdmlal {v0:v}.2d, {v1:v}.2s, {v2:v}.2s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmlal {a:v}.4s, {b:v}.4h, {c:v}.4h"]
pub fn vqdmlal_s16(a: int32x4_t, b: int16x4_t, c: int16x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmlal {a:v}.2d, {b:v}.2s, {c:v}.2s"]
pub fn vqdmlal_s32(a: int64x2_t, b: int32x2_t, c: int32x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
pub fn vqdmlalh_lane_s16<const LANE: i32>(a: i32, b: i16, c: int16x4_t) -> i32 {
    const { assert!(LANE >= 0 && LANE <= 3, "LANE must be in 0..=3") };
    let r0: i32;
    unsafe { asm!("dup {v1:v}.4h, {x1:w}", "fmov {v2:s}, {x0:w}", "sqdmlal {v2:s}, {v1:h}, {v0:v}.h[{n0}]", "fmov {x0:w}, {v2:s}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b as u32 => _, v0 = inlateout(vreg_low16) c => _, v1 = out(vreg) _, v2 = out(vreg) _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
pub fn vqdmlalh_laneq_s16<const LANE: i32>(a: i32, b: i16, c: int16x8_t) -> i32 {
    let r0: i32;
    unsafe { asm!("dup {v1:v}.4h, {x1:w}", "fmov {v2:s}, {x0:w}", "sqdmlal {v2:s}, {v1:h}, {v0:v}.h[{n0}]", "fmov {x0:w}, {v2:s}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b as u32 => _, v0 = inlateout(vreg_low16) c => _, v1 = out(vreg) _, v2 = out(vreg) _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqdmlalh_s16(a: i32, b: i16, c: i16) -> i32 {
    let r0: i32;
    unsafe { asm!("dup {v0:v}.4h, {x1:w}", "dup {v1:v}.4h, {x2:w}", "fmov {v2:s}, {x0:w}", "sqdmlal {v2:s}, {v0:h}, {v1:v}.h[0]", "fmov {x0:w}, {v2:s}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b as u32 => _, x2 = inlateout(reg) c as u32 => _, v0 = out(vreg) _, v1 = out(vreg_low16) _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
pub fn vqdmlals_lane_s32<const LANE: i32>(a: i64, b: i32, c: int32x2_t) -> i64 {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    let r0: i64;
    unsafe { asm!("fmov {v1:s}, {x1:w}", "fmov {v2:d}, {x0:x}", "sqdmlal {v2:d}, {v1:s}, {v0:v}.s[{n0}]", "fmov {x0:x}, {v2:d}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = inlateout(vreg) c => _, v1 = out(vreg) _, v2 = out(vreg) _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
pub fn vqdmlals_laneq_s32<const LANE: i32>(a: i64, b: i32, c: int32x4_t) -> i64 {
    let r0: i64;
    unsafe { asm!("fmov {v1:s}, {x1:w}", "fmov {v2:d}, {x0:x}", "sqdmlal {v2:d}, {v1:s}, {v0:v}.s[{n0}]", "fmov {x0:x}, {v2:d}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = inlateout(vreg) c => _, v1 = out(vreg) _, v2 = out(vreg) _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqdmlals_s32(a: i64, b: i32, c: i32) -> i64 {
    let r0: i64;
    unsafe { asm!("fmov {v0:s}, {x2:w}", "fmov {v1:s}, {x1:w}", "fmov {v2:d}, {x0:x}", "sqdmlal {v2:d}, {v1:s}, {v0:s}", "fmov {x0:x}, {v2:d}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, x2 = inlateout(reg) c => _, v0 = out(vreg) _, v1 = out(vreg) _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmlsl2 {a:v}.4s, {b:v}.8h, {c:v}.h[{N:0..=3}]"]
pub fn vqdmlsl_high_lane_s16<const N: i32>(a: int32x4_t, b: int16x8_t, c: int16x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmlsl2 {a:v}.2d, {b:v}.4s, {c:v}.s[{N:0..=1}]"]
pub fn vqdmlsl_high_lane_s32<const N: i32>(a: int64x2_t, b: int32x4_t, c: int32x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmlsl2 {a:v}.4s, {b:v}.8h, {c:v}.h[{N:0..=7}]"]
pub fn vqdmlsl_high_laneq_s16<const N: i32>(a: int32x4_t, b: int16x8_t, c: int16x8_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmlsl2 {a:v}.2d, {b:v}.4s, {c:v}.s[{N:0..=3}]"]
pub fn vqdmlsl_high_laneq_s32<const N: i32>(a: int64x2_t, b: int32x4_t, c: int32x4_t) -> int64x2_t;

#[target_feature(enable = "neon")]
pub fn vqdmlsl_high_n_s16(a: int32x4_t, b: int16x8_t, c: i16) -> int32x4_t {
    let r0: int32x4_t;
    unsafe { asm!("dup {v2:v}.8h, {x0:w}", "sqdmlsl2 {v0:v}.4s, {v1:v}.8h, {v2:v}.8h", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c as u32 => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqdmlsl_high_n_s32(a: int64x2_t, b: int32x4_t, c: i32) -> int64x2_t {
    let r0: int64x2_t;
    unsafe { asm!("dup {v2:v}.4s, {x0:w}", "sqdmlsl2 {v0:v}.2d, {v1:v}.4s, {v2:v}.4s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmlsl2 {a:v}.4s, {b:v}.8h, {c:v}.8h"]
pub fn vqdmlsl_high_s16(a: int32x4_t, b: int16x8_t, c: int16x8_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmlsl2 {a:v}.2d, {b:v}.4s, {c:v}.4s"]
pub fn vqdmlsl_high_s32(a: int64x2_t, b: int32x4_t, c: int32x4_t) -> int64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmlsl {a:v}.4s, {b:v}.4h, {c:v}.h[{N:0..=3}]"]
pub fn vqdmlsl_lane_s16<const N: i32>(a: int32x4_t, b: int16x4_t, c: int16x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmlsl {a:v}.2d, {b:v}.2s, {c:v}.s[{N:0..=1}]"]
pub fn vqdmlsl_lane_s32<const N: i32>(a: int64x2_t, b: int32x2_t, c: int32x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmlsl {a:v}.4s, {b:v}.4h, {c:v}.h[{N:0..=7}]"]
pub fn vqdmlsl_laneq_s16<const N: i32>(a: int32x4_t, b: int16x4_t, c: int16x8_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmlsl {a:v}.2d, {b:v}.2s, {c:v}.s[{N:0..=3}]"]
pub fn vqdmlsl_laneq_s32<const N: i32>(a: int64x2_t, b: int32x2_t, c: int32x4_t) -> int64x2_t;

#[target_feature(enable = "neon")]
pub fn vqdmlsl_n_s16(a: int32x4_t, b: int16x4_t, c: i16) -> int32x4_t {
    let r0: int32x4_t;
    unsafe { asm!("dup {v2:v}.4h, {x0:w}", "sqdmlsl {v0:v}.4s, {v1:v}.4h, {v2:v}.4h", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c as u32 => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqdmlsl_n_s32(a: int64x2_t, b: int32x2_t, c: i32) -> int64x2_t {
    let r0: int64x2_t;
    unsafe { asm!("dup {v2:v}.2s, {x0:w}", "sqdmlsl {v0:v}.2d, {v1:v}.2s, {v2:v}.2s", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => _, x0 = inlateout(reg) c => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmlsl {a:v}.4s, {b:v}.4h, {c:v}.4h"]
pub fn vqdmlsl_s16(a: int32x4_t, b: int16x4_t, c: int16x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmlsl {a:v}.2d, {b:v}.2s, {c:v}.2s"]
pub fn vqdmlsl_s32(a: int64x2_t, b: int32x2_t, c: int32x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
pub fn vqdmlslh_lane_s16<const LANE: i32>(a: i32, b: i16, c: int16x4_t) -> i32 {
    const { assert!(LANE >= 0 && LANE <= 3, "LANE must be in 0..=3") };
    let r0: i32;
    unsafe { asm!("dup {v1:v}.4h, {x1:w}", "fmov {v2:s}, {x0:w}", "sqdmlsl {v2:s}, {v1:h}, {v0:v}.h[{n0}]", "fmov {x0:w}, {v2:s}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b as u32 => _, v0 = inlateout(vreg_low16) c => _, v1 = out(vreg) _, v2 = out(vreg) _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
pub fn vqdmlslh_laneq_s16<const LANE: i32>(a: i32, b: i16, c: int16x8_t) -> i32 {
    let r0: i32;
    unsafe { asm!("dup {v1:v}.4h, {x1:w}", "fmov {v2:s}, {x0:w}", "sqdmlsl {v2:s}, {v1:h}, {v0:v}.h[{n0}]", "fmov {x0:w}, {v2:s}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b as u32 => _, v0 = inlateout(vreg_low16) c => _, v1 = out(vreg) _, v2 = out(vreg) _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqdmlslh_s16(a: i32, b: i16, c: i16) -> i32 {
    let r0: i32;
    unsafe { asm!("dup {v0:v}.4h, {x1:w}", "dup {v1:v}.4h, {x2:w}", "fmov {v2:s}, {x0:w}", "sqdmlsl {v2:s}, {v0:h}, {v1:v}.h[0]", "fmov {x0:w}, {v2:s}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b as u32 => _, x2 = inlateout(reg) c as u32 => _, v0 = out(vreg) _, v1 = out(vreg_low16) _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
pub fn vqdmlsls_lane_s32<const LANE: i32>(a: i64, b: i32, c: int32x2_t) -> i64 {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    let r0: i64;
    unsafe { asm!("fmov {v1:s}, {x1:w}", "fmov {v2:d}, {x0:x}", "sqdmlsl {v2:d}, {v1:s}, {v0:v}.s[{n0}]", "fmov {x0:x}, {v2:d}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = inlateout(vreg) c => _, v1 = out(vreg) _, v2 = out(vreg) _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "neon")]
pub fn vqdmlsls_laneq_s32<const LANE: i32>(a: i64, b: i32, c: int32x4_t) -> i64 {
    let r0: i64;
    unsafe { asm!("fmov {v1:s}, {x1:w}", "fmov {v2:d}, {x0:x}", "sqdmlsl {v2:d}, {v1:s}, {v0:v}.s[{n0}]", "fmov {x0:x}, {v2:d}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = inlateout(vreg) c => _, v1 = out(vreg) _, v2 = out(vreg) _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqdmlsls_s32(a: i64, b: i32, c: i32) -> i64 {
    let r0: i64;
    unsafe { asm!("fmov {v0:s}, {x2:w}", "fmov {v1:s}, {x1:w}", "fmov {v2:d}, {x0:x}", "sqdmlsl {v2:d}, {v1:s}, {v0:s}", "fmov {x0:x}, {v2:d}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, x2 = inlateout(reg) c => _, v0 = out(vreg) _, v1 = out(vreg) _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmulh {r:v}.4h, {a:v}.4h, {b:v}.h[{LANE:0..=3}]"]
pub fn vqdmulh_lane_s16<const LANE: i32>(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmulh {r:v}.2s, {a:v}.2s, {b:v}.s[{LANE:0..=1}]"]
pub fn vqdmulh_lane_s32<const LANE: i32>(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmulh {r:v}.4h, {a:v}.4h, {b:v}.h[{LANE:0..=7}]"]
pub fn vqdmulh_laneq_s16<const LANE: i32>(a: int16x4_t, b: int16x8_t) -> int16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmulh {r:v}.2s, {a:v}.2s, {b:v}.s[{LANE:0..=3}]"]
pub fn vqdmulh_laneq_s32<const LANE: i32>(a: int32x2_t, b: int32x4_t) -> int32x2_t;

#[target_feature(enable = "neon")]
pub fn vqdmulh_n_s16(a: int16x4_t, b: i16) -> int16x4_t {
    let r0: int16x4_t;
    unsafe { asm!("dup {v1:v}.4h, {x0:w}", "sqdmulh {v0:v}.4h, {v0:v}.4h, {v1:v}.4h", v0 = inlateout(vreg) a => r0, x0 = inlateout(reg) b as u32 => _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqdmulh_n_s32(a: int32x2_t, b: i32) -> int32x2_t {
    let r0: int32x2_t;
    unsafe { asm!("dup {v1:v}.2s, {x0:w}", "sqdmulh {v0:v}.2s, {v0:v}.2s, {v1:v}.2s", v0 = inlateout(vreg) a => r0, x0 = inlateout(reg) b => _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmulh {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vqdmulh_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmulh {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vqdmulh_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub fn vqdmulhh_lane_s16<const N: i32>(a: i16, b: int16x4_t) -> i16 {
    const { assert!(N >= 0 && N <= 3, "N must be in 0..=3") };
    let r0: u32;
    unsafe { asm!("dup {v1:v}.4h, {x0:w}", "sqdmulh {v0:v}.4h, {v1:v}.4h, {v0:v}.h[{n0}]", "smov {x0:w}, {v0:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, v0 = inlateout(vreg_low16) b => _, v1 = out(vreg) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub fn vqdmulhh_laneq_s16<const N: i32>(a: i16, b: int16x8_t) -> i16 {
    let r0: u32;
    unsafe { asm!("dup {v1:v}.4h, {x0:w}", "sqdmulh {v0:v}.4h, {v1:v}.4h, {v0:v}.h[{n0}]", "smov {x0:w}, {v0:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, v0 = inlateout(vreg_low16) b => _, v1 = out(vreg) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[target_feature(enable = "neon")]
pub fn vqdmulhh_s16(a: i16, b: i16) -> i16 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.4h, {x0:w}", "dup {v1:v}.4h, {x1:w}", "sqdmulh {v0:v}.4h, {v0:v}.4h, {v1:v}.4h", "smov {x0:w}, {v0:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = out(vreg_low16) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmulh {r:v}.8h, {a:v}.8h, {b:v}.h[{LANE:0..=3}]"]
pub fn vqdmulhq_lane_s16<const LANE: i32>(a: int16x8_t, b: int16x4_t) -> int16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmulh {r:v}.4s, {a:v}.4s, {b:v}.s[{LANE:0..=1}]"]
pub fn vqdmulhq_lane_s32<const LANE: i32>(a: int32x4_t, b: int32x2_t) -> int32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmulh {r:v}.8h, {a:v}.8h, {b:v}.h[{LANE:0..=7}]"]
pub fn vqdmulhq_laneq_s16<const LANE: i32>(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmulh {r:v}.4s, {a:v}.4s, {b:v}.s[{LANE:0..=3}]"]
pub fn vqdmulhq_laneq_s32<const LANE: i32>(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
pub fn vqdmulhq_n_s16(a: int16x8_t, b: i16) -> int16x8_t {
    let r0: int16x8_t;
    unsafe { asm!("dup {v1:v}.8h, {x0:w}", "sqdmulh {v0:v}.8h, {v0:v}.8h, {v1:v}.8h", v0 = inlateout(vreg) a => r0, x0 = inlateout(reg) b as u32 => _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqdmulhq_n_s32(a: int32x4_t, b: i32) -> int32x4_t {
    let r0: int32x4_t;
    unsafe { asm!("dup {v1:v}.4s, {x0:w}", "sqdmulh {v0:v}.4s, {v0:v}.4s, {v1:v}.4s", v0 = inlateout(vreg) a => r0, x0 = inlateout(reg) b => _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmulh {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vqdmulhq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmulh {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vqdmulhq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub fn vqdmulhs_lane_s32<const N: i32>(a: i32, b: int32x2_t) -> i32 {
    const { assert!(N >= 0 && N <= 1, "N must be in 0..=1") };
    let r0: i32;
    unsafe { asm!("dup {v1:v}.2s, {x0:w}", "sqdmulh {v0:v}.2s, {v1:v}.2s, {v0:v}.s[{n0}]", "fmov {x0:w}, {v0:s}", x0 = inlateout(reg) a => r0, v0 = inlateout(vreg) b => _, v1 = out(vreg) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub fn vqdmulhs_laneq_s32<const N: i32>(a: i32, b: int32x4_t) -> i32 {
    let r0: i32;
    unsafe { asm!("dup {v1:v}.2s, {x0:w}", "sqdmulh {v0:v}.2s, {v1:v}.2s, {v0:v}.s[{n0}]", "fmov {x0:w}, {v0:s}", x0 = inlateout(reg) a => r0, v0 = inlateout(vreg) b => _, v1 = out(vreg) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqdmulhs_s32(a: i32, b: i32) -> i32 {
    let r0: i32;
    unsafe { asm!("dup {v0:v}.2s, {x0:w}", "dup {v1:v}.2s, {x1:w}", "sqdmulh {v0:v}.2s, {v0:v}.2s, {v1:v}.2s", "fmov {x0:w}, {v0:s}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmull2 {r:v}.4s, {a:v}.8h, {b:v}.h[{N:0..=3}]"]
pub fn vqdmull_high_lane_s16<const N: i32>(a: int16x8_t, b: int16x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmull2 {r:v}.2d, {a:v}.4s, {b:v}.s[{N:0..=1}]"]
pub fn vqdmull_high_lane_s32<const N: i32>(a: int32x4_t, b: int32x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmull2 {r:v}.4s, {a:v}.8h, {b:v}.h[{N:0..=7}]"]
pub fn vqdmull_high_laneq_s16<const N: i32>(a: int16x8_t, b: int16x8_t) -> int32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmull2 {r:v}.2d, {a:v}.4s, {b:v}.s[{N:0..=3}]"]
pub fn vqdmull_high_laneq_s32<const N: i32>(a: int32x4_t, b: int32x4_t) -> int64x2_t;

#[target_feature(enable = "neon")]
pub fn vqdmull_high_n_s16(a: int16x8_t, b: i16) -> int32x4_t {
    let r0: int32x4_t;
    unsafe { asm!("dup v1.8h, w0", "sqdmull2 v0.4s, v0.8h, v1.8h", in("v0") a, lateout("v0") r0, inlateout("x0") b as u32 => _, out("v1") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqdmull_high_n_s32(a: int32x4_t, b: i32) -> int64x2_t {
    let r0: int64x2_t;
    unsafe { asm!("dup v1.4s, w0", "sqdmull2 v0.2d, v0.4s, v1.4s", in("v0") a, lateout("v0") r0, inlateout("x0") b => _, out("v1") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmull2 {r:v}.4s, {a:v}.8h, {b:v}.8h"]
pub fn vqdmull_high_s16(a: int16x8_t, b: int16x8_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmull2 {r:v}.2d, {a:v}.4s, {b:v}.4s"]
pub fn vqdmull_high_s32(a: int32x4_t, b: int32x4_t) -> int64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmull {r:v}.4s, {a:v}.4h, {b:v}.h[{N:0..=3}]"]
pub fn vqdmull_lane_s16<const N: i32>(a: int16x4_t, b: int16x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmull {r:v}.2d, {a:v}.2s, {b:v}.s[{N:0..=1}]"]
pub fn vqdmull_lane_s32<const N: i32>(a: int32x2_t, b: int32x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmull {r:v}.4s, {a:v}.4h, {b:v}.h[{N:0..=7}]"]
pub fn vqdmull_laneq_s16<const N: i32>(a: int16x4_t, b: int16x8_t) -> int32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmull {r:v}.2d, {a:v}.2s, {b:v}.s[{N:0..=3}]"]
pub fn vqdmull_laneq_s32<const N: i32>(a: int32x2_t, b: int32x4_t) -> int64x2_t;

#[target_feature(enable = "neon")]
pub fn vqdmull_n_s16(a: int16x4_t, b: i16) -> int32x4_t {
    let r0: int32x4_t;
    unsafe { asm!("dup v1.4h, w0", "sqdmull v0.4s, v0.4h, v1.4h", in("v0") a, lateout("v0") r0, inlateout("x0") b as u32 => _, out("v1") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqdmull_n_s32(a: int32x2_t, b: i32) -> int64x2_t {
    let r0: int64x2_t;
    unsafe { asm!("dup v1.2s, w0", "sqdmull v0.2d, v0.2s, v1.2s", in("v0") a, lateout("v0") r0, inlateout("x0") b => _, out("v1") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmull {r:v}.4s, {a:v}.4h, {b:v}.4h"]
pub fn vqdmull_s16(a: int16x4_t, b: int16x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqdmull {r:v}.2d, {a:v}.2s, {b:v}.2s"]
pub fn vqdmull_s32(a: int32x2_t, b: int32x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub fn vqdmullh_lane_s16<const N: i32>(a: i16, b: int16x4_t) -> i32 {
    const { assert!(N >= 0 && N <= 3, "N must be in 0..=3") };
    let r0: i32;
    unsafe { asm!("dup v1.4h, w0", "sqdmull v0.4s, v1.4h, v0.h[{n0}]", "fmov w0, s0", in("x0") a as u32, lateout("x0") r0, inlateout("v0") b => _, out("v1") _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub fn vqdmullh_laneq_s16<const N: i32>(a: i16, b: int16x8_t) -> i32 {
    let r0: i32;
    unsafe { asm!("dup v1.4h, w0", "sqdmull v0.4s, v1.4h, v0.h[{n0}]", "fmov w0, s0", in("x0") a as u32, lateout("x0") r0, inlateout("v0") b => _, out("v1") _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqdmullh_s16(a: i16, b: i16) -> i32 {
    let r0: i32;
    unsafe { asm!("dup v0.4h, w0", "dup v1.4h, w1", "sqdmull v0.4s, v0.4h, v1.4h", "fmov w0, s0", in("x0") a as u32, lateout("x0") r0, inlateout("x1") b as u32 => _, out("v0") _, out("v1") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub fn vqdmulls_lane_s32<const N: i32>(a: i32, b: int32x2_t) -> i64 {
    const { assert!(N >= 0 && N <= 1, "N must be in 0..=1") };
    let r0: i64;
    unsafe { asm!("fmov s1, w0", "sqdmull d0, s1, v0.s[{n0}]", "fmov x0, d0", in("x0") a, lateout("x0") r0, inlateout("v0") b => _, out("v1") _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub fn vqdmulls_laneq_s32<const N: i32>(a: i32, b: int32x4_t) -> i64 {
    let r0: i64;
    unsafe { asm!("fmov s1, w0", "sqdmull d0, s1, v0.s[{n0}]", "fmov x0, d0", in("x0") a, lateout("x0") r0, inlateout("v0") b => _, out("v1") _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqdmulls_s32(a: i32, b: i32) -> i64 {
    let r0: i64;
    unsafe { asm!("fmov s0, w1", "fmov s1, w0", "sqdmull d0, s1, s0", "fmov x0, d0", in("x0") a, lateout("x0") r0, inlateout("x1") b => _, out("v0") _, out("v1") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqxtn2 {a:v}.16b, {b:v}.8h"]
pub fn vqmovn_high_s16(a: int8x8_t, b: int16x8_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqxtn2 {a:v}.8h, {b:v}.4s"]
pub fn vqmovn_high_s32(a: int16x4_t, b: int32x4_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqxtn2 {a:v}.4s, {b:v}.2d"]
pub fn vqmovn_high_s64(a: int32x2_t, b: int64x2_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqxtn2 {a:v}.16b, {b:v}.8h"]
pub fn vqmovn_high_u16(a: uint8x8_t, b: uint16x8_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqxtn2 {a:v}.8h, {b:v}.4s"]
pub fn vqmovn_high_u32(a: uint16x4_t, b: uint32x4_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqxtn2 {a:v}.4s, {b:v}.2d"]
pub fn vqmovn_high_u64(a: uint32x2_t, b: uint64x2_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqxtn {r:v}.8b, {a:v}.8h"]
pub fn vqmovn_s16(a: int16x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqxtn {r:v}.4h, {a:v}.4s"]
pub fn vqmovn_s32(a: int32x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqxtn {r:v}.2s, {a:v}.2d"]
pub fn vqmovn_s64(a: int64x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqxtn {r:v}.8b, {a:v}.8h"]
pub fn vqmovn_u16(a: uint16x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqxtn {r:v}.4h, {a:v}.4s"]
pub fn vqmovn_u32(a: uint32x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqxtn {r:v}.2s, {a:v}.2d"]
pub fn vqmovn_u64(a: uint64x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
pub fn vqmovnd_s64(a: i64) -> i32 {
    let r0: i32;
    unsafe { asm!("fmov d0, x0", "sqxtn s0, d0", "fmov w0, s0", in("x0") a, lateout("x0") r0, out("v0") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqmovnd_u64(a: u64) -> u32 {
    let r0: u32;
    unsafe { asm!("fmov d0, x0", "uqxtn s0, d0", "fmov w0, s0", in("x0") a, lateout("x0") r0, out("v0") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqmovnh_s16(a: i16) -> i8 {
    let r0: u32;
    unsafe { asm!("fmov {v0:s}, {x0:w}", "sqxtn {v0:v}.8b, {v0:v}.8h", "smov {x0:w}, {v0:v}.b[0]", x0 = inlateout(reg) a as u32 => r0, v0 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i8
}

#[target_feature(enable = "neon")]
pub fn vqmovnh_u16(a: u16) -> u8 {
    let r0: u32;
    unsafe { asm!("fmov {v0:s}, {x0:w}", "uqxtn {v0:v}.8b, {v0:v}.8h", "umov {x0:w}, {v0:v}.b[0]", x0 = inlateout(reg) a as u32 => r0, v0 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u8
}

#[target_feature(enable = "neon")]
pub fn vqmovns_s32(a: i32) -> i16 {
    let r0: u32;
    unsafe { asm!("fmov s0, w0", "sqxtn v0.4h, v0.4s", "smov w0, v0.h[0]", in("x0") a, lateout("x0") r0, out("v0") _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[target_feature(enable = "neon")]
pub fn vqmovns_u32(a: u32) -> u16 {
    let r0: u32;
    unsafe { asm!("fmov s0, w0", "uqxtn v0.4h, v0.4s", "umov w0, v0.h[0]", in("x0") a, lateout("x0") r0, out("v0") _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u16
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqxtun2 {a:v}.16b, {b:v}.8h"]
pub fn vqmovun_high_s16(a: uint8x8_t, b: int16x8_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqxtun2 {a:v}.8h, {b:v}.4s"]
pub fn vqmovun_high_s32(a: uint16x4_t, b: int32x4_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqxtun2 {a:v}.4s, {b:v}.2d"]
pub fn vqmovun_high_s64(a: uint32x2_t, b: int64x2_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqxtun {r:v}.8b, {a:v}.8h"]
pub fn vqmovun_s16(a: int16x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqxtun {r:v}.4h, {a:v}.4s"]
pub fn vqmovun_s32(a: int32x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqxtun {r:v}.2s, {a:v}.2d"]
pub fn vqmovun_s64(a: int64x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
pub fn vqmovund_s64(a: i64) -> u32 {
    let r0: u32;
    unsafe { asm!("fmov d0, x0", "sqxtun v0.2s, v0.2d", "fmov w0, s0", in("x0") a, lateout("x0") r0, out("v0") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqmovunh_s16(a: i16) -> u8 {
    let r0: u32;
    unsafe { asm!("fmov {v0:s}, {x0:w}", "sqxtun {v0:v}.8b, {v0:v}.8h", "umov {x0:w}, {v0:v}.b[0]", x0 = inlateout(reg) a as u32 => r0, v0 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u8
}

#[target_feature(enable = "neon")]
pub fn vqmovuns_s32(a: i32) -> u16 {
    let r0: u32;
    unsafe { asm!("fmov s0, w0", "sqxtun v0.4h, v0.4s", "umov w0, v0.h[0]", in("x0") a, lateout("x0") r0, out("v0") _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u16
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqneg {r:v}.4h, {a:v}.4h"]
pub fn vqneg_s16(a: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqneg {r:v}.2s, {a:v}.2s"]
pub fn vqneg_s32(a: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqneg {r:d}, {a:d}"]
pub fn vqneg_s64(a: int64x1_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqneg {r:v}.8b, {a:v}.8b"]
pub fn vqneg_s8(a: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
pub fn vqnegb_s8(a: i8) -> i8 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.8b, {x0:w}", "sqneg {v0:v}.8b, {v0:v}.8b", "smov {x0:w}, {v0:v}.b[0]", x0 = inlateout(reg) a as u32 => r0, v0 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i8
}

#[target_feature(enable = "neon")]
pub fn vqnegd_s64(a: i64) -> i64 {
    let r0: i64;
    unsafe { asm!("fmov {v0:d}, {x0:x}", "sqneg {v0:d}, {v0:d}", "fmov {x0:x}, {v0:d}", x0 = inlateout(reg) a => r0, v0 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqnegh_s16(a: i16) -> i16 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.4h, {x0:w}", "sqneg {v0:v}.4h, {v0:v}.4h", "smov {x0:w}, {v0:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, v0 = out(vreg_low16) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqneg {r:v}.8h, {a:v}.8h"]
pub fn vqnegq_s16(a: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqneg {r:v}.4s, {a:v}.4s"]
pub fn vqnegq_s32(a: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqneg {r:v}.2d, {a:v}.2d"]
pub fn vqnegq_s64(a: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqneg {r:v}.16b, {a:v}.16b"]
pub fn vqnegq_s8(a: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
pub fn vqnegs_s32(a: i32) -> i32 {
    let r0: i32;
    unsafe { asm!("dup {v0:v}.2s, {x0:w}", "sqneg {v0:v}.2s, {v0:v}.2s", "fmov {x0:w}, {v0:s}", x0 = inlateout(reg) a => r0, v0 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "rdm")]
#[rustc_intrinsic = "sqrdmlah {a:v}.4h, {b:v}.4h, {c:v}.h[{LANE:0..=3}]"]
pub fn vqrdmlah_lane_s16<const LANE: i32>(a: int16x4_t, b: int16x4_t, c: int16x4_t) -> int16x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "rdm")]
#[rustc_intrinsic = "sqrdmlah {a:v}.2s, {b:v}.2s, {c:v}.s[{LANE:0..=1}]"]
pub fn vqrdmlah_lane_s32<const LANE: i32>(a: int32x2_t, b: int32x2_t, c: int32x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "rdm")]
#[rustc_intrinsic = "sqrdmlah {a:v}.4h, {b:v}.4h, {c:v}.h[{LANE:0..=7}]"]
pub fn vqrdmlah_laneq_s16<const LANE: i32>(a: int16x4_t, b: int16x4_t, c: int16x8_t) -> int16x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "rdm")]
#[rustc_intrinsic = "sqrdmlah {a:v}.2s, {b:v}.2s, {c:v}.s[{LANE:0..=3}]"]
pub fn vqrdmlah_laneq_s32<const LANE: i32>(a: int32x2_t, b: int32x2_t, c: int32x4_t) -> int32x2_t;

#[target_feature(enable = "rdm")]
#[rustc_intrinsic = "sqrdmlah {a:v}.4h, {b:v}.4h, {c:v}.4h"]
pub fn vqrdmlah_s16(a: int16x4_t, b: int16x4_t, c: int16x4_t) -> int16x4_t;

#[target_feature(enable = "rdm")]
#[rustc_intrinsic = "sqrdmlah {a:v}.2s, {b:v}.2s, {c:v}.2s"]
pub fn vqrdmlah_s32(a: int32x2_t, b: int32x2_t, c: int32x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "rdm")]
pub fn vqrdmlahh_lane_s16<const LANE: i32>(a: i16, b: i16, c: int16x4_t) -> i16 {
    const { assert!(LANE >= 0 && LANE <= 3, "LANE must be in 0..=3") };
    let r0: u32;
    unsafe { asm!("dup {v1:v}.4h, {x0:w}", "dup {v2:v}.4h, {x1:w}", "sqrdmlah {v1:v}.4h, {v2:v}.4h, {v0:v}.h[{n0}]", "smov {x0:w}, {v1:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = inlateout(vreg_low16) c => _, v1 = out(vreg_low16) _, v2 = out(vreg) _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "rdm")]
pub fn vqrdmlahh_laneq_s16<const LANE: i32>(a: i16, b: i16, c: int16x8_t) -> i16 {
    let r0: u32;
    unsafe { asm!("dup {v1:v}.4h, {x0:w}", "dup {v2:v}.4h, {x1:w}", "sqrdmlah {v1:v}.4h, {v2:v}.4h, {v0:v}.h[{n0}]", "smov {x0:w}, {v1:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = inlateout(vreg_low16) c => _, v1 = out(vreg_low16) _, v2 = out(vreg) _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[target_feature(enable = "rdm")]
pub fn vqrdmlahh_s16(a: i16, b: i16, c: i16) -> i16 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.4h, {x0:w}", "dup {v1:v}.4h, {x1:w}", "dup {v2:v}.4h, {x2:w}", "sqrdmlah {v0:v}.4h, {v1:v}.4h, {v2:v}.4h", "smov {x0:w}, {v0:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, x2 = inlateout(reg) c as u32 => _, v0 = out(vreg_low16) _, v1 = out(vreg) _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "rdm")]
#[rustc_intrinsic = "sqrdmlah {a:v}.8h, {b:v}.8h, {c:v}.h[{LANE:0..=3}]"]
pub fn vqrdmlahq_lane_s16<const LANE: i32>(a: int16x8_t, b: int16x8_t, c: int16x4_t) -> int16x8_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "rdm")]
#[rustc_intrinsic = "sqrdmlah {a:v}.4s, {b:v}.4s, {c:v}.s[{LANE:0..=1}]"]
pub fn vqrdmlahq_lane_s32<const LANE: i32>(a: int32x4_t, b: int32x4_t, c: int32x2_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "rdm")]
#[rustc_intrinsic = "sqrdmlah {a:v}.8h, {b:v}.8h, {c:v}.h[{LANE:0..=7}]"]
pub fn vqrdmlahq_laneq_s16<const LANE: i32>(a: int16x8_t, b: int16x8_t, c: int16x8_t) -> int16x8_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "rdm")]
#[rustc_intrinsic = "sqrdmlah {a:v}.4s, {b:v}.4s, {c:v}.s[{LANE:0..=3}]"]
pub fn vqrdmlahq_laneq_s32<const LANE: i32>(a: int32x4_t, b: int32x4_t, c: int32x4_t) -> int32x4_t;

#[target_feature(enable = "rdm")]
#[rustc_intrinsic = "sqrdmlah {a:v}.8h, {b:v}.8h, {c:v}.8h"]
pub fn vqrdmlahq_s16(a: int16x8_t, b: int16x8_t, c: int16x8_t) -> int16x8_t;

#[target_feature(enable = "rdm")]
#[rustc_intrinsic = "sqrdmlah {a:v}.4s, {b:v}.4s, {c:v}.4s"]
pub fn vqrdmlahq_s32(a: int32x4_t, b: int32x4_t, c: int32x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "rdm")]
pub fn vqrdmlahs_lane_s32<const LANE: i32>(a: i32, b: i32, c: int32x2_t) -> i32 {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    let r0: i32;
    unsafe { asm!("dup {v1:v}.2s, {x0:w}", "dup {v2:v}.2s, {x1:w}", "sqrdmlah {v1:v}.2s, {v2:v}.2s, {v0:v}.s[{n0}]", "fmov {x0:w}, {v1:s}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = inlateout(vreg) c => _, v1 = out(vreg) _, v2 = out(vreg) _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "rdm")]
pub fn vqrdmlahs_laneq_s32<const LANE: i32>(a: i32, b: i32, c: int32x4_t) -> i32 {
    let r0: i32;
    unsafe { asm!("dup {v1:v}.2s, {x0:w}", "dup {v2:v}.2s, {x1:w}", "sqrdmlah {v1:v}.2s, {v2:v}.2s, {v0:v}.s[{n0}]", "fmov {x0:w}, {v1:s}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = inlateout(vreg) c => _, v1 = out(vreg) _, v2 = out(vreg) _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "rdm")]
pub fn vqrdmlahs_s32(a: i32, b: i32, c: i32) -> i32 {
    let r0: i32;
    unsafe { asm!("dup {v0:v}.2s, {x0:w}", "dup {v1:v}.2s, {x1:w}", "dup {v2:v}.2s, {x2:w}", "sqrdmlah {v0:v}.2s, {v1:v}.2s, {v2:v}.2s", "fmov {x0:w}, {v0:s}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, x2 = inlateout(reg) c => _, v0 = out(vreg) _, v1 = out(vreg) _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "rdm")]
#[rustc_intrinsic = "sqrdmlsh {a:v}.4h, {b:v}.4h, {c:v}.h[{LANE:0..=3}]"]
pub fn vqrdmlsh_lane_s16<const LANE: i32>(a: int16x4_t, b: int16x4_t, c: int16x4_t) -> int16x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "rdm")]
#[rustc_intrinsic = "sqrdmlsh {a:v}.2s, {b:v}.2s, {c:v}.s[{LANE:0..=1}]"]
pub fn vqrdmlsh_lane_s32<const LANE: i32>(a: int32x2_t, b: int32x2_t, c: int32x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "rdm")]
#[rustc_intrinsic = "sqrdmlsh {a:v}.4h, {b:v}.4h, {c:v}.h[{LANE:0..=7}]"]
pub fn vqrdmlsh_laneq_s16<const LANE: i32>(a: int16x4_t, b: int16x4_t, c: int16x8_t) -> int16x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "rdm")]
#[rustc_intrinsic = "sqrdmlsh {a:v}.2s, {b:v}.2s, {c:v}.s[{LANE:0..=3}]"]
pub fn vqrdmlsh_laneq_s32<const LANE: i32>(a: int32x2_t, b: int32x2_t, c: int32x4_t) -> int32x2_t;

#[target_feature(enable = "rdm")]
#[rustc_intrinsic = "sqrdmlsh {a:v}.4h, {b:v}.4h, {c:v}.4h"]
pub fn vqrdmlsh_s16(a: int16x4_t, b: int16x4_t, c: int16x4_t) -> int16x4_t;

#[target_feature(enable = "rdm")]
#[rustc_intrinsic = "sqrdmlsh {a:v}.2s, {b:v}.2s, {c:v}.2s"]
pub fn vqrdmlsh_s32(a: int32x2_t, b: int32x2_t, c: int32x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "rdm")]
pub fn vqrdmlshh_lane_s16<const LANE: i32>(a: i16, b: i16, c: int16x4_t) -> i16 {
    const { assert!(LANE >= 0 && LANE <= 3, "LANE must be in 0..=3") };
    let r0: u32;
    unsafe { asm!("dup {v1:v}.4h, {x0:w}", "dup {v2:v}.4h, {x1:w}", "sqrdmlsh {v1:v}.4h, {v2:v}.4h, {v0:v}.h[{n0}]", "smov {x0:w}, {v1:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = inlateout(vreg_low16) c => _, v1 = out(vreg_low16) _, v2 = out(vreg) _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "rdm")]
pub fn vqrdmlshh_laneq_s16<const LANE: i32>(a: i16, b: i16, c: int16x8_t) -> i16 {
    let r0: u32;
    unsafe { asm!("dup {v1:v}.4h, {x0:w}", "dup {v2:v}.4h, {x1:w}", "sqrdmlsh {v1:v}.4h, {v2:v}.4h, {v0:v}.h[{n0}]", "smov {x0:w}, {v1:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = inlateout(vreg_low16) c => _, v1 = out(vreg_low16) _, v2 = out(vreg) _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[target_feature(enable = "rdm")]
pub fn vqrdmlshh_s16(a: i16, b: i16, c: i16) -> i16 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.4h, {x0:w}", "dup {v1:v}.4h, {x1:w}", "dup {v2:v}.4h, {x2:w}", "sqrdmlsh {v0:v}.4h, {v1:v}.4h, {v2:v}.4h", "smov {x0:w}, {v0:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, x2 = inlateout(reg) c as u32 => _, v0 = out(vreg_low16) _, v1 = out(vreg) _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "rdm")]
#[rustc_intrinsic = "sqrdmlsh {a:v}.8h, {b:v}.8h, {c:v}.h[{LANE:0..=3}]"]
pub fn vqrdmlshq_lane_s16<const LANE: i32>(a: int16x8_t, b: int16x8_t, c: int16x4_t) -> int16x8_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "rdm")]
#[rustc_intrinsic = "sqrdmlsh {a:v}.4s, {b:v}.4s, {c:v}.s[{LANE:0..=1}]"]
pub fn vqrdmlshq_lane_s32<const LANE: i32>(a: int32x4_t, b: int32x4_t, c: int32x2_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "rdm")]
#[rustc_intrinsic = "sqrdmlsh {a:v}.8h, {b:v}.8h, {c:v}.h[{LANE:0..=7}]"]
pub fn vqrdmlshq_laneq_s16<const LANE: i32>(a: int16x8_t, b: int16x8_t, c: int16x8_t) -> int16x8_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "rdm")]
#[rustc_intrinsic = "sqrdmlsh {a:v}.4s, {b:v}.4s, {c:v}.s[{LANE:0..=3}]"]
pub fn vqrdmlshq_laneq_s32<const LANE: i32>(a: int32x4_t, b: int32x4_t, c: int32x4_t) -> int32x4_t;

#[target_feature(enable = "rdm")]
#[rustc_intrinsic = "sqrdmlsh {a:v}.8h, {b:v}.8h, {c:v}.8h"]
pub fn vqrdmlshq_s16(a: int16x8_t, b: int16x8_t, c: int16x8_t) -> int16x8_t;

#[target_feature(enable = "rdm")]
#[rustc_intrinsic = "sqrdmlsh {a:v}.4s, {b:v}.4s, {c:v}.4s"]
pub fn vqrdmlshq_s32(a: int32x4_t, b: int32x4_t, c: int32x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "rdm")]
pub fn vqrdmlshs_lane_s32<const LANE: i32>(a: i32, b: i32, c: int32x2_t) -> i32 {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    let r0: i32;
    unsafe { asm!("dup {v1:v}.2s, {x0:w}", "dup {v2:v}.2s, {x1:w}", "sqrdmlsh {v1:v}.2s, {v2:v}.2s, {v0:v}.s[{n0}]", "fmov {x0:w}, {v1:s}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = inlateout(vreg) c => _, v1 = out(vreg) _, v2 = out(vreg) _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(3)]
#[target_feature(enable = "rdm")]
pub fn vqrdmlshs_laneq_s32<const LANE: i32>(a: i32, b: i32, c: int32x4_t) -> i32 {
    let r0: i32;
    unsafe { asm!("dup {v1:v}.2s, {x0:w}", "dup {v2:v}.2s, {x1:w}", "sqrdmlsh {v1:v}.2s, {v2:v}.2s, {v0:v}.s[{n0}]", "fmov {x0:w}, {v1:s}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = inlateout(vreg) c => _, v1 = out(vreg) _, v2 = out(vreg) _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "rdm")]
pub fn vqrdmlshs_s32(a: i32, b: i32, c: i32) -> i32 {
    let r0: i32;
    unsafe { asm!("dup {v0:v}.2s, {x0:w}", "dup {v1:v}.2s, {x1:w}", "dup {v2:v}.2s, {x2:w}", "sqrdmlsh {v0:v}.2s, {v1:v}.2s, {v2:v}.2s", "fmov {x0:w}, {v0:s}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, x2 = inlateout(reg) c => _, v0 = out(vreg) _, v1 = out(vreg) _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrdmulh {r:v}.4h, {a:v}.4h, {b:v}.h[{LANE:0..=3}]"]
pub fn vqrdmulh_lane_s16<const LANE: i32>(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrdmulh {r:v}.2s, {a:v}.2s, {b:v}.s[{LANE:0..=1}]"]
pub fn vqrdmulh_lane_s32<const LANE: i32>(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrdmulh {r:v}.4h, {a:v}.4h, {b:v}.h[{LANE:0..=7}]"]
pub fn vqrdmulh_laneq_s16<const LANE: i32>(a: int16x4_t, b: int16x8_t) -> int16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrdmulh {r:v}.2s, {a:v}.2s, {b:v}.s[{LANE:0..=3}]"]
pub fn vqrdmulh_laneq_s32<const LANE: i32>(a: int32x2_t, b: int32x4_t) -> int32x2_t;

#[target_feature(enable = "neon")]
pub fn vqrdmulh_n_s16(a: int16x4_t, b: i16) -> int16x4_t {
    let r0: int16x4_t;
    unsafe { asm!("dup {v1:v}.4h, {x0:w}", "sqrdmulh {v0:v}.4h, {v0:v}.4h, {v1:v}.4h", v0 = inlateout(vreg) a => r0, x0 = inlateout(reg) b as u32 => _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqrdmulh_n_s32(a: int32x2_t, b: i32) -> int32x2_t {
    let r0: int32x2_t;
    unsafe { asm!("dup {v1:v}.2s, {x0:w}", "sqrdmulh {v0:v}.2s, {v0:v}.2s, {v1:v}.2s", v0 = inlateout(vreg) a => r0, x0 = inlateout(reg) b => _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrdmulh {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vqrdmulh_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrdmulh {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vqrdmulh_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub fn vqrdmulhh_lane_s16<const LANE: i32>(a: i16, b: int16x4_t) -> i16 {
    const { assert!(LANE >= 0 && LANE <= 3, "LANE must be in 0..=3") };
    let r0: u32;
    unsafe { asm!("dup {v1:v}.4h, {x0:w}", "sqrdmulh {v0:v}.4h, {v1:v}.4h, {v0:v}.h[{n0}]", "smov {x0:w}, {v0:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, v0 = inlateout(vreg_low16) b => _, v1 = out(vreg) _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub fn vqrdmulhh_laneq_s16<const LANE: i32>(a: i16, b: int16x8_t) -> i16 {
    let r0: u32;
    unsafe { asm!("dup {v1:v}.4h, {x0:w}", "sqrdmulh {v0:v}.4h, {v1:v}.4h, {v0:v}.h[{n0}]", "smov {x0:w}, {v0:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, v0 = inlateout(vreg_low16) b => _, v1 = out(vreg) _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[target_feature(enable = "neon")]
pub fn vqrdmulhh_s16(a: i16, b: i16) -> i16 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.4h, {x0:w}", "dup {v1:v}.4h, {x1:w}", "sqrdmulh {v0:v}.4h, {v0:v}.4h, {v1:v}.4h", "smov {x0:w}, {v0:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = out(vreg_low16) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrdmulh {r:v}.8h, {a:v}.8h, {b:v}.h[{LANE:0..=3}]"]
pub fn vqrdmulhq_lane_s16<const LANE: i32>(a: int16x8_t, b: int16x4_t) -> int16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrdmulh {r:v}.4s, {a:v}.4s, {b:v}.s[{LANE:0..=1}]"]
pub fn vqrdmulhq_lane_s32<const LANE: i32>(a: int32x4_t, b: int32x2_t) -> int32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrdmulh {r:v}.8h, {a:v}.8h, {b:v}.h[{LANE:0..=7}]"]
pub fn vqrdmulhq_laneq_s16<const LANE: i32>(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrdmulh {r:v}.4s, {a:v}.4s, {b:v}.s[{LANE:0..=3}]"]
pub fn vqrdmulhq_laneq_s32<const LANE: i32>(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
pub fn vqrdmulhq_n_s16(a: int16x8_t, b: i16) -> int16x8_t {
    let r0: int16x8_t;
    unsafe { asm!("dup {v1:v}.8h, {x0:w}", "sqrdmulh {v0:v}.8h, {v0:v}.8h, {v1:v}.8h", v0 = inlateout(vreg) a => r0, x0 = inlateout(reg) b as u32 => _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqrdmulhq_n_s32(a: int32x4_t, b: i32) -> int32x4_t {
    let r0: int32x4_t;
    unsafe { asm!("dup {v1:v}.4s, {x0:w}", "sqrdmulh {v0:v}.4s, {v0:v}.4s, {v1:v}.4s", v0 = inlateout(vreg) a => r0, x0 = inlateout(reg) b => _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrdmulh {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vqrdmulhq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrdmulh {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vqrdmulhq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub fn vqrdmulhs_lane_s32<const LANE: i32>(a: i32, b: int32x2_t) -> i32 {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    let r0: i32;
    unsafe { asm!("dup {v1:v}.2s, {x0:w}", "sqrdmulh {v0:v}.2s, {v1:v}.2s, {v0:v}.s[{n0}]", "fmov {x0:w}, {v0:s}", x0 = inlateout(reg) a => r0, v0 = inlateout(vreg) b => _, v1 = out(vreg) _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub fn vqrdmulhs_laneq_s32<const LANE: i32>(a: i32, b: int32x4_t) -> i32 {
    let r0: i32;
    unsafe { asm!("dup {v1:v}.2s, {x0:w}", "sqrdmulh {v0:v}.2s, {v1:v}.2s, {v0:v}.s[{n0}]", "fmov {x0:w}, {v0:s}", x0 = inlateout(reg) a => r0, v0 = inlateout(vreg) b => _, v1 = out(vreg) _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqrdmulhs_s32(a: i32, b: i32) -> i32 {
    let r0: i32;
    unsafe { asm!("dup {v0:v}.2s, {x0:w}", "dup {v1:v}.2s, {x1:w}", "sqrdmulh {v0:v}.2s, {v0:v}.2s, {v1:v}.2s", "fmov {x0:w}, {v0:s}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrshl {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vqrshl_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrshl {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vqrshl_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrshl {r:d}, {a:d}, {b:d}"]
pub fn vqrshl_s64(a: int64x1_t, b: int64x1_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrshl {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vqrshl_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqrshl {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vqrshl_u16(a: uint16x4_t, b: int16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqrshl {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vqrshl_u32(a: uint32x2_t, b: int32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqrshl {r:d}, {a:d}, {b:d}"]
pub fn vqrshl_u64(a: uint64x1_t, b: int64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqrshl {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vqrshl_u8(a: uint8x8_t, b: int8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
pub fn vqrshlb_s8(a: i8, b: i8) -> i8 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.8b, {x0:w}", "dup {v1:v}.8b, {x1:w}", "sqrshl {v0:v}.8b, {v0:v}.8b, {v1:v}.8b", "smov {x0:w}, {v0:v}.b[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i8
}

#[target_feature(enable = "neon")]
pub fn vqrshlb_u8(a: u8, b: i8) -> u8 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.8b, {x0:w}", "dup {v1:v}.8b, {x1:w}", "uqrshl {v0:v}.8b, {v0:v}.8b, {v1:v}.8b", "umov {x0:w}, {v0:v}.b[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u8
}

#[target_feature(enable = "neon")]
pub fn vqrshld_s64(a: i64, b: i64) -> i64 {
    let r0: i64;
    unsafe { asm!("fmov {v0:d}, {x1:x}", "fmov {v1:d}, {x0:x}", "sqrshl {v0:d}, {v1:d}, {v0:d}", "fmov {x0:x}, {v0:d}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqrshld_u64(a: u64, b: i64) -> u64 {
    let r0: u64;
    unsafe { asm!("fmov {v0:d}, {x1:x}", "fmov {v1:d}, {x0:x}", "uqrshl {v0:d}, {v1:d}, {v0:d}", "fmov {x0:x}, {v0:d}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqrshlh_s16(a: i16, b: i16) -> i16 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.4h, {x0:w}", "dup {v1:v}.4h, {x1:w}", "sqrshl {v0:v}.4h, {v0:v}.4h, {v1:v}.4h", "smov {x0:w}, {v0:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = out(vreg_low16) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[target_feature(enable = "neon")]
pub fn vqrshlh_u16(a: u16, b: i16) -> u16 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.4h, {x0:w}", "dup {v1:v}.4h, {x1:w}", "uqrshl {v0:v}.4h, {v0:v}.4h, {v1:v}.4h", "umov {x0:w}, {v0:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = out(vreg_low16) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u16
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrshl {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vqrshlq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrshl {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vqrshlq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrshl {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vqrshlq_s64(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrshl {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vqrshlq_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqrshl {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vqrshlq_u16(a: uint16x8_t, b: int16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqrshl {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vqrshlq_u32(a: uint32x4_t, b: int32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqrshl {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vqrshlq_u64(a: uint64x2_t, b: int64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqrshl {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vqrshlq_u8(a: uint8x16_t, b: int8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
pub fn vqrshls_s32(a: i32, b: i32) -> i32 {
    let r0: i32;
    unsafe { asm!("fmov {v0:s}, {x1:w}", "fmov {v1:s}, {x0:w}", "sqrshl {v0:s}, {v1:s}, {v0:s}", "fmov {x0:w}, {v0:s}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqrshls_u32(a: u32, b: i32) -> u32 {
    let r0: u32;
    unsafe { asm!("fmov {v0:s}, {x1:w}", "fmov {v1:s}, {x0:w}", "uqrshl {v0:s}, {v1:s}, {v0:s}", "fmov {x0:w}, {v0:s}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrshrn2 {a:v}.16b, {b:v}.8h, #{N:1..=8}"]
pub fn vqrshrn_high_n_s16<const N: i32>(a: int8x8_t, b: int16x8_t) -> int8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrshrn2 {a:v}.8h, {b:v}.4s, #{N:1..=16}"]
pub fn vqrshrn_high_n_s32<const N: i32>(a: int16x4_t, b: int32x4_t) -> int16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrshrn2 {a:v}.4s, {b:v}.2d, #{N:1..=32}"]
pub fn vqrshrn_high_n_s64<const N: i32>(a: int32x2_t, b: int64x2_t) -> int32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqrshrn2 {a:v}.16b, {b:v}.8h, #{N:1..=8}"]
pub fn vqrshrn_high_n_u16<const N: i32>(a: uint8x8_t, b: uint16x8_t) -> uint8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqrshrn2 {a:v}.8h, {b:v}.4s, #{N:1..=16}"]
pub fn vqrshrn_high_n_u32<const N: i32>(a: uint16x4_t, b: uint32x4_t) -> uint16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqrshrn2 {a:v}.4s, {b:v}.2d, #{N:1..=32}"]
pub fn vqrshrn_high_n_u64<const N: i32>(a: uint32x2_t, b: uint64x2_t) -> uint32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrshrn {r:v}.8b, {a:v}.8h, #{N:1..=8}"]
pub fn vqrshrn_n_s16<const N: i32>(a: int16x8_t) -> int8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrshrn {r:v}.4h, {a:v}.4s, #{N:1..=16}"]
pub fn vqrshrn_n_s32<const N: i32>(a: int32x4_t) -> int16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrshrn {r:v}.2s, {a:v}.2d, #{N:1..=32}"]
pub fn vqrshrn_n_s64<const N: i32>(a: int64x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqrshrn {r:v}.8b, {a:v}.8h, #{N:1..=8}"]
pub fn vqrshrn_n_u16<const N: i32>(a: uint16x8_t) -> uint8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqrshrn {r:v}.4h, {a:v}.4s, #{N:1..=16}"]
pub fn vqrshrn_n_u32<const N: i32>(a: uint32x4_t) -> uint16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqrshrn {r:v}.2s, {a:v}.2d, #{N:1..=32}"]
pub fn vqrshrn_n_u64<const N: i32>(a: uint64x2_t) -> uint32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqrshrnd_n_s64<const N: i32>(a: i64) -> i32 {
    let r0: i32;
    unsafe { asm!("fmov d0, x0", "sqrshrn v0.2s, v0.2d, #{n0}", "fmov w0, s0", in("x0") a, lateout("x0") r0, out("v0") _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqrshrnd_n_u64<const N: i32>(a: u64) -> u32 {
    let r0: u32;
    unsafe { asm!("fmov d0, x0", "uqrshrn v0.2s, v0.2d, #{n0}", "fmov w0, s0", in("x0") a, lateout("x0") r0, out("v0") _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqrshrnh_n_s16<const N: i32>(a: i16) -> i8 {
    let r0: u32;
    unsafe { asm!("fmov {v0:s}, {x0:w}", "sqrshrn {v0:v}.8b, {v0:v}.8h, #{n0}", "smov {x0:w}, {v0:v}.b[0]", x0 = inlateout(reg) a as u32 => r0, v0 = out(vreg) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i8
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqrshrnh_n_u16<const N: i32>(a: u16) -> u8 {
    let r0: u32;
    unsafe { asm!("fmov {v0:s}, {x0:w}", "uqrshrn {v0:v}.8b, {v0:v}.8h, #{n0}", "umov {x0:w}, {v0:v}.b[0]", x0 = inlateout(reg) a as u32 => r0, v0 = out(vreg) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u8
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqrshrns_n_s32<const N: i32>(a: i32) -> i16 {
    let r0: u32;
    unsafe { asm!("fmov s0, w0", "sqrshrn v0.4h, v0.4s, #{n0}", "smov w0, v0.h[0]", in("x0") a, lateout("x0") r0, out("v0") _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqrshrns_n_u32<const N: i32>(a: u32) -> u16 {
    let r0: u32;
    unsafe { asm!("fmov s0, w0", "uqrshrn v0.4h, v0.4s, #{n0}", "umov w0, v0.h[0]", in("x0") a, lateout("x0") r0, out("v0") _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u16
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrshrun2 {a:v}.16b, {b:v}.8h, #{N:1..=8}"]
pub fn vqrshrun_high_n_s16<const N: i32>(a: uint8x8_t, b: int16x8_t) -> uint8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrshrun2 {a:v}.8h, {b:v}.4s, #{N:1..=16}"]
pub fn vqrshrun_high_n_s32<const N: i32>(a: uint16x4_t, b: int32x4_t) -> uint16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrshrun2 {a:v}.4s, {b:v}.2d, #{N:1..=32}"]
pub fn vqrshrun_high_n_s64<const N: i32>(a: uint32x2_t, b: int64x2_t) -> uint32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrshrun {r:v}.8b, {a:v}.8h, #{N:1..=8}"]
pub fn vqrshrun_n_s16<const N: i32>(a: int16x8_t) -> uint8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrshrun {r:v}.4h, {a:v}.4s, #{N:1..=16}"]
pub fn vqrshrun_n_s32<const N: i32>(a: int32x4_t) -> uint16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqrshrun {r:v}.2s, {a:v}.2d, #{N:1..=32}"]
pub fn vqrshrun_n_s64<const N: i32>(a: int64x2_t) -> uint32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqrshrund_n_s64<const N: i32>(a: i64) -> u32 {
    let r0: u32;
    unsafe { asm!("fmov d0, x0", "sqrshrun v0.2s, v0.2d, #{n0}", "fmov w0, s0", in("x0") a, lateout("x0") r0, out("v0") _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqrshrunh_n_s16<const N: i32>(a: i16) -> u8 {
    let r0: u32;
    unsafe { asm!("fmov {v0:s}, {x0:w}", "sqrshrun {v0:v}.8b, {v0:v}.8h, #{n0}", "umov {x0:w}, {v0:v}.b[0]", x0 = inlateout(reg) a as u32 => r0, v0 = out(vreg) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u8
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqrshruns_n_s32<const N: i32>(a: i32) -> u16 {
    let r0: u32;
    unsafe { asm!("fmov s0, w0", "sqrshrun v0.4h, v0.4s, #{n0}", "umov w0, v0.h[0]", in("x0") a, lateout("x0") r0, out("v0") _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u16
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshl {r:v}.4h, {a:v}.4h, #{N:0..=15}"]
pub fn vqshl_n_s16<const N: i32>(a: int16x4_t) -> int16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshl {r:v}.2s, {a:v}.2s, #{N:0..=31}"]
pub fn vqshl_n_s32<const N: i32>(a: int32x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshl {r:d}, {a:d}, #{N:0..=63}"]
pub fn vqshl_n_s64<const N: i32>(a: int64x1_t) -> int64x1_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshl {r:v}.8b, {a:v}.8b, #{N:0..=7}"]
pub fn vqshl_n_s8<const N: i32>(a: int8x8_t) -> int8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqshl {r:v}.4h, {a:v}.4h, #{N:0..=15}"]
pub fn vqshl_n_u16<const N: i32>(a: uint16x4_t) -> uint16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqshl {r:v}.2s, {a:v}.2s, #{N:0..=31}"]
pub fn vqshl_n_u32<const N: i32>(a: uint32x2_t) -> uint32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqshl {r:d}, {a:d}, #{N:0..=63}"]
pub fn vqshl_n_u64<const N: i32>(a: uint64x1_t) -> uint64x1_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqshl {r:v}.8b, {a:v}.8b, #{N:0..=7}"]
pub fn vqshl_n_u8<const N: i32>(a: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshl {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vqshl_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshl {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vqshl_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshl {r:d}, {a:d}, {b:d}"]
pub fn vqshl_s64(a: int64x1_t, b: int64x1_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshl {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vqshl_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqshl {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vqshl_u16(a: uint16x4_t, b: int16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqshl {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vqshl_u32(a: uint32x2_t, b: int32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqshl {r:d}, {a:d}, {b:d}"]
pub fn vqshl_u64(a: uint64x1_t, b: int64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqshl {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vqshl_u8(a: uint8x8_t, b: int8x8_t) -> uint8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqshlb_n_s8<const N: i32>(a: i8) -> i8 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.8b, {x0:w}", "sqshl {v0:v}.8b, {v0:v}.8b, #{n0}", "smov {x0:w}, {v0:v}.b[0]", x0 = inlateout(reg) a as u32 => r0, v0 = out(vreg) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i8
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqshlb_n_u8<const N: i32>(a: u8) -> u8 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.8b, {x0:w}", "uqshl {v0:v}.8b, {v0:v}.8b, #{n0}", "umov {x0:w}, {v0:v}.b[0]", x0 = inlateout(reg) a as u32 => r0, v0 = out(vreg) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u8
}

#[target_feature(enable = "neon")]
pub fn vqshlb_s8(a: i8, b: i8) -> i8 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.8b, {x0:w}", "dup {v1:v}.8b, {x1:w}", "sqshl {v0:v}.8b, {v0:v}.8b, {v1:v}.8b", "smov {x0:w}, {v0:v}.b[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i8
}

#[target_feature(enable = "neon")]
pub fn vqshlb_u8(a: u8, b: i8) -> u8 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.8b, {x0:w}", "dup {v1:v}.8b, {x1:w}", "uqshl {v0:v}.8b, {v0:v}.8b, {v1:v}.8b", "umov {x0:w}, {v0:v}.b[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u8
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqshld_n_s64<const N: i32>(a: i64) -> i64 {
    let r0: i64;
    unsafe { asm!("fmov {v0:d}, {x0:x}", "sqshl {v0:d}, {v0:d}, #{n0}", "fmov {x0:x}, {v0:d}", x0 = inlateout(reg) a => r0, v0 = out(vreg) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqshld_n_u64<const N: i32>(a: u64) -> u64 {
    let r0: u64;
    unsafe { asm!("fmov {v0:d}, {x0:x}", "uqshl {v0:d}, {v0:d}, #{n0}", "fmov {x0:x}, {v0:d}", x0 = inlateout(reg) a => r0, v0 = out(vreg) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqshld_s64(a: i64, b: i64) -> i64 {
    let r0: i64;
    unsafe { asm!("fmov {v0:d}, {x1:x}", "fmov {v1:d}, {x0:x}", "sqshl {v0:d}, {v1:d}, {v0:d}", "fmov {x0:x}, {v0:d}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqshld_u64(a: u64, b: i64) -> u64 {
    let r0: u64;
    unsafe { asm!("fmov {v0:d}, {x1:x}", "fmov {v1:d}, {x0:x}", "uqshl {v0:d}, {v1:d}, {v0:d}", "fmov {x0:x}, {v0:d}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqshlh_n_s16<const N: i32>(a: i16) -> i16 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.4h, {x0:w}", "sqshl {v0:v}.4h, {v0:v}.4h, #{n0}", "smov {x0:w}, {v0:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, v0 = out(vreg_low16) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqshlh_n_u16<const N: i32>(a: u16) -> u16 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.4h, {x0:w}", "uqshl {v0:v}.4h, {v0:v}.4h, #{n0}", "umov {x0:w}, {v0:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, v0 = out(vreg_low16) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u16
}

#[target_feature(enable = "neon")]
pub fn vqshlh_s16(a: i16, b: i16) -> i16 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.4h, {x0:w}", "dup {v1:v}.4h, {x1:w}", "sqshl {v0:v}.4h, {v0:v}.4h, {v1:v}.4h", "smov {x0:w}, {v0:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = out(vreg_low16) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[target_feature(enable = "neon")]
pub fn vqshlh_u16(a: u16, b: i16) -> u16 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.4h, {x0:w}", "dup {v1:v}.4h, {x1:w}", "uqshl {v0:v}.4h, {v0:v}.4h, {v1:v}.4h", "umov {x0:w}, {v0:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = out(vreg_low16) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u16
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshl {r:v}.8h, {a:v}.8h, #{N:0..=15}"]
pub fn vqshlq_n_s16<const N: i32>(a: int16x8_t) -> int16x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshl {r:v}.4s, {a:v}.4s, #{N:0..=31}"]
pub fn vqshlq_n_s32<const N: i32>(a: int32x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshl {r:v}.2d, {a:v}.2d, #{N:0..=63}"]
pub fn vqshlq_n_s64<const N: i32>(a: int64x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshl {r:v}.16b, {a:v}.16b, #{N:0..=7}"]
pub fn vqshlq_n_s8<const N: i32>(a: int8x16_t) -> int8x16_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqshl {r:v}.8h, {a:v}.8h, #{N:0..=15}"]
pub fn vqshlq_n_u16<const N: i32>(a: uint16x8_t) -> uint16x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqshl {r:v}.4s, {a:v}.4s, #{N:0..=31}"]
pub fn vqshlq_n_u32<const N: i32>(a: uint32x4_t) -> uint32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqshl {r:v}.2d, {a:v}.2d, #{N:0..=63}"]
pub fn vqshlq_n_u64<const N: i32>(a: uint64x2_t) -> uint64x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqshl {r:v}.16b, {a:v}.16b, #{N:0..=7}"]
pub fn vqshlq_n_u8<const N: i32>(a: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshl {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vqshlq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshl {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vqshlq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshl {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vqshlq_s64(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshl {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vqshlq_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqshl {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vqshlq_u16(a: uint16x8_t, b: int16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqshl {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vqshlq_u32(a: uint32x4_t, b: int32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqshl {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vqshlq_u64(a: uint64x2_t, b: int64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqshl {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vqshlq_u8(a: uint8x16_t, b: int8x16_t) -> uint8x16_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqshls_n_s32<const N: i32>(a: i32) -> i32 {
    let r0: i32;
    unsafe { asm!("dup {v0:v}.2s, {x0:w}", "sqshl {v0:v}.2s, {v0:v}.2s, #{n0}", "fmov {x0:w}, {v0:s}", x0 = inlateout(reg) a => r0, v0 = out(vreg) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqshls_n_u32<const N: i32>(a: u32) -> u32 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.2s, {x0:w}", "uqshl {v0:v}.2s, {v0:v}.2s, #{n0}", "fmov {x0:w}, {v0:s}", x0 = inlateout(reg) a => r0, v0 = out(vreg) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqshls_s32(a: i32, b: i32) -> i32 {
    let r0: i32;
    unsafe { asm!("dup {v0:v}.2s, {x0:w}", "dup {v1:v}.2s, {x1:w}", "sqshl {v0:v}.2s, {v0:v}.2s, {v1:v}.2s", "fmov {x0:w}, {v0:s}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqshls_u32(a: u32, b: i32) -> u32 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.2s, {x0:w}", "dup {v1:v}.2s, {x1:w}", "uqshl {v0:v}.2s, {v0:v}.2s, {v1:v}.2s", "fmov {x0:w}, {v0:s}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshlu {r:v}.4h, {a:v}.4h, #{N:0..=15}"]
pub fn vqshlu_n_s16<const N: i32>(a: int16x4_t) -> uint16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshlu {r:v}.2s, {a:v}.2s, #{N:0..=31}"]
pub fn vqshlu_n_s32<const N: i32>(a: int32x2_t) -> uint32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshlu {r:d}, {a:d}, #{N:0..=63}"]
pub fn vqshlu_n_s64<const N: i32>(a: int64x1_t) -> uint64x1_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshlu {r:v}.8b, {a:v}.8b, #{N:0..=7}"]
pub fn vqshlu_n_s8<const N: i32>(a: int8x8_t) -> uint8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqshlub_n_s8<const N: i32>(a: i8) -> u8 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.8b, {x0:w}", "sqshlu {v0:v}.8b, {v0:v}.8b, #{n0}", "umov {x0:w}, {v0:v}.b[0]", x0 = inlateout(reg) a as u32 => r0, v0 = out(vreg) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u8
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqshlud_n_s64<const N: i32>(a: i64) -> u64 {
    let r0: u64;
    unsafe { asm!("fmov {v0:d}, {x0:x}", "sqshlu {v0:d}, {v0:d}, #{n0}", "fmov {x0:x}, {v0:d}", x0 = inlateout(reg) a as u64 => r0, v0 = out(vreg) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqshluh_n_s16<const N: i32>(a: i16) -> u16 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.4h, {x0:w}", "sqshlu {v0:v}.4h, {v0:v}.4h, #{n0}", "umov {x0:w}, {v0:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, v0 = out(vreg_low16) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u16
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshlu {r:v}.8h, {a:v}.8h, #{N:0..=15}"]
pub fn vqshluq_n_s16<const N: i32>(a: int16x8_t) -> uint16x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshlu {r:v}.4s, {a:v}.4s, #{N:0..=31}"]
pub fn vqshluq_n_s32<const N: i32>(a: int32x4_t) -> uint32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshlu {r:v}.2d, {a:v}.2d, #{N:0..=63}"]
pub fn vqshluq_n_s64<const N: i32>(a: int64x2_t) -> uint64x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshlu {r:v}.16b, {a:v}.16b, #{N:0..=7}"]
pub fn vqshluq_n_s8<const N: i32>(a: int8x16_t) -> uint8x16_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqshlus_n_s32<const N: i32>(a: i32) -> u32 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.2s, {x0:w}", "sqshlu {v0:v}.2s, {v0:v}.2s, #{n0}", "fmov {x0:w}, {v0:s}", x0 = inlateout(reg) a as u32 => r0, v0 = out(vreg) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshrn2 {a:v}.16b, {b:v}.8h, #{N:1..=8}"]
pub fn vqshrn_high_n_s16<const N: i32>(a: int8x8_t, b: int16x8_t) -> int8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshrn2 {a:v}.8h, {b:v}.4s, #{N:1..=16}"]
pub fn vqshrn_high_n_s32<const N: i32>(a: int16x4_t, b: int32x4_t) -> int16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshrn2 {a:v}.4s, {b:v}.2d, #{N:1..=32}"]
pub fn vqshrn_high_n_s64<const N: i32>(a: int32x2_t, b: int64x2_t) -> int32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqshrn2 {a:v}.16b, {b:v}.8h, #{N:1..=8}"]
pub fn vqshrn_high_n_u16<const N: i32>(a: uint8x8_t, b: uint16x8_t) -> uint8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqshrn2 {a:v}.8h, {b:v}.4s, #{N:1..=16}"]
pub fn vqshrn_high_n_u32<const N: i32>(a: uint16x4_t, b: uint32x4_t) -> uint16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqshrn2 {a:v}.4s, {b:v}.2d, #{N:1..=32}"]
pub fn vqshrn_high_n_u64<const N: i32>(a: uint32x2_t, b: uint64x2_t) -> uint32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshrn {r:v}.8b, {a:v}.8h, #{N:1..=8}"]
pub fn vqshrn_n_s16<const N: i32>(a: int16x8_t) -> int8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshrn {r:v}.4h, {a:v}.4s, #{N:1..=16}"]
pub fn vqshrn_n_s32<const N: i32>(a: int32x4_t) -> int16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshrn {r:v}.2s, {a:v}.2d, #{N:1..=32}"]
pub fn vqshrn_n_s64<const N: i32>(a: int64x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqshrn {r:v}.8b, {a:v}.8h, #{N:1..=8}"]
pub fn vqshrn_n_u16<const N: i32>(a: uint16x8_t) -> uint8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqshrn {r:v}.4h, {a:v}.4s, #{N:1..=16}"]
pub fn vqshrn_n_u32<const N: i32>(a: uint32x4_t) -> uint16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqshrn {r:v}.2s, {a:v}.2d, #{N:1..=32}"]
pub fn vqshrn_n_u64<const N: i32>(a: uint64x2_t) -> uint32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqshrnd_n_s64<const N: i32>(a: i64) -> i32 {
    let r0: i32;
    unsafe { asm!("fmov d0, x0", "sqshrn s0, d0, #{n0}", "fmov w0, s0", in("x0") a, lateout("x0") r0, out("v0") _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqshrnd_n_u64<const N: i32>(a: u64) -> u32 {
    let r0: u32;
    unsafe { asm!("fmov d0, x0", "uqshrn s0, d0, #{n0}", "fmov w0, s0", in("x0") a, lateout("x0") r0, out("v0") _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqshrnh_n_s16<const N: i32>(a: i16) -> i8 {
    let r0: u32;
    unsafe { asm!("fmov {v0:s}, {x0:w}", "sqshrn {v0:v}.8b, {v0:v}.8h, #{n0}", "smov {x0:w}, {v0:v}.b[0]", x0 = inlateout(reg) a as u32 => r0, v0 = out(vreg) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i8
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqshrnh_n_u16<const N: i32>(a: u16) -> u8 {
    let r0: u32;
    unsafe { asm!("fmov {v0:s}, {x0:w}", "uqshrn {v0:v}.8b, {v0:v}.8h, #{n0}", "umov {x0:w}, {v0:v}.b[0]", x0 = inlateout(reg) a as u32 => r0, v0 = out(vreg) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u8
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqshrns_n_s32<const N: i32>(a: i32) -> i16 {
    let r0: u32;
    unsafe { asm!("fmov s0, w0", "sqshrn v0.4h, v0.4s, #{n0}", "smov w0, v0.h[0]", in("x0") a, lateout("x0") r0, out("v0") _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqshrns_n_u32<const N: i32>(a: u32) -> u16 {
    let r0: u32;
    unsafe { asm!("fmov s0, w0", "uqshrn v0.4h, v0.4s, #{n0}", "umov w0, v0.h[0]", in("x0") a, lateout("x0") r0, out("v0") _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u16
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshrun2 {a:v}.16b, {b:v}.8h, #{N:1..=8}"]
pub fn vqshrun_high_n_s16<const N: i32>(a: uint8x8_t, b: int16x8_t) -> uint8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshrun2 {a:v}.8h, {b:v}.4s, #{N:1..=16}"]
pub fn vqshrun_high_n_s32<const N: i32>(a: uint16x4_t, b: int32x4_t) -> uint16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshrun2 {a:v}.4s, {b:v}.2d, #{N:1..=32}"]
pub fn vqshrun_high_n_s64<const N: i32>(a: uint32x2_t, b: int64x2_t) -> uint32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshrun {r:v}.8b, {a:v}.8h, #{N:1..=8}"]
pub fn vqshrun_n_s16<const N: i32>(a: int16x8_t) -> uint8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshrun {r:v}.4h, {a:v}.4s, #{N:1..=16}"]
pub fn vqshrun_n_s32<const N: i32>(a: int32x4_t) -> uint16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqshrun {r:v}.2s, {a:v}.2d, #{N:1..=32}"]
pub fn vqshrun_n_s64<const N: i32>(a: int64x2_t) -> uint32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqshrund_n_s64<const N: i32>(a: i64) -> u32 {
    let r0: u32;
    unsafe { asm!("fmov d0, x0", "sqshrun v0.2s, v0.2d, #{n0}", "fmov w0, s0", in("x0") a, lateout("x0") r0, out("v0") _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqshrunh_n_s16<const N: i32>(a: i16) -> u8 {
    let r0: u32;
    unsafe { asm!("fmov {v0:s}, {x0:w}", "sqshrun {v0:v}.8b, {v0:v}.8h, #{n0}", "umov {x0:w}, {v0:v}.b[0]", x0 = inlateout(reg) a as u32 => r0, v0 = out(vreg) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u8
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vqshruns_n_s32<const N: i32>(a: i32) -> u16 {
    let r0: u32;
    unsafe { asm!("fmov s0, w0", "sqshrun v0.4h, v0.4s, #{n0}", "umov w0, v0.h[0]", in("x0") a, lateout("x0") r0, out("v0") _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u16
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqsub {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vqsub_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqsub {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vqsub_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqsub {r:d}, {a:d}, {b:d}"]
pub fn vqsub_s64(a: int64x1_t, b: int64x1_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqsub {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vqsub_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqsub {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vqsub_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqsub {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vqsub_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqsub {r:d}, {a:d}, {b:d}"]
pub fn vqsub_u64(a: uint64x1_t, b: uint64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqsub {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vqsub_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
pub fn vqsubb_s8(a: i8, b: i8) -> i8 {
    let r0: u32;
    unsafe { asm!("fmov {v0:s}, {x0:w}", "fmov {v1:s}, {x1:w}", "sqsub {v0:v}.8b, {v0:v}.8b, {v1:v}.8b", "smov {x0:w}, {v0:v}.b[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i8
}

#[target_feature(enable = "neon")]
pub fn vqsubb_u8(a: u8, b: u8) -> u8 {
    let r0: u32;
    unsafe { asm!("fmov {v0:s}, {x0:w}", "fmov {v1:s}, {x1:w}", "uqsub {v0:v}.8b, {v0:v}.8b, {v1:v}.8b", "umov {x0:w}, {v0:v}.b[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u8
}

#[target_feature(enable = "neon")]
pub fn vqsubd_s64(a: i64, b: i64) -> i64 {
    let r0: i64;
    unsafe { asm!("fmov {v0:d}, {x1:x}", "fmov {v1:d}, {x0:x}", "sqsub {v0:d}, {v1:d}, {v0:d}", "fmov {x0:x}, {v0:d}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqsubd_u64(a: u64, b: u64) -> u64 {
    let r0: u64;
    unsafe { asm!("fmov {v0:d}, {x1:x}", "fmov {v1:d}, {x0:x}", "uqsub {v0:d}, {v1:d}, {v0:d}", "fmov {x0:x}, {v0:d}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqsubh_s16(a: i16, b: i16) -> i16 {
    let r0: u32;
    unsafe { asm!("fmov {v0:s}, {x0:w}", "fmov {v1:s}, {x1:w}", "sqsub {v0:v}.4h, {v0:v}.4h, {v1:v}.4h", "smov {x0:w}, {v0:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = out(vreg_low16) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[target_feature(enable = "neon")]
pub fn vqsubh_u16(a: u16, b: u16) -> u16 {
    let r0: u32;
    unsafe { asm!("fmov {v0:s}, {x0:w}", "fmov {v1:s}, {x1:w}", "uqsub {v0:v}.4h, {v0:v}.4h, {v1:v}.4h", "umov {x0:w}, {v0:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = out(vreg_low16) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u16
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqsub {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vqsubq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqsub {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vqsubq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqsub {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vqsubq_s64(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sqsub {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vqsubq_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqsub {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vqsubq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqsub {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vqsubq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqsub {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vqsubq_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uqsub {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vqsubq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
pub fn vqsubs_s32(a: i32, b: i32) -> i32 {
    let r0: i32;
    unsafe { asm!("fmov {v0:s}, {x1:w}", "fmov {v1:s}, {x0:w}", "sqsub {v0:s}, {v1:s}, {v0:s}", "fmov {x0:w}, {v0:s}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqsubs_u32(a: u32, b: u32) -> u32 {
    let r0: u32;
    unsafe { asm!("fmov {v0:s}, {x1:w}", "fmov {v1:s}, {x0:w}", "uqsub {v0:s}, {v1:s}, {v0:s}", "fmov {x0:w}, {v0:s}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "tbl {r:v}.8b, {{ {a:v}.16b }}, {b:v}.8b"]
pub fn vqtbl1_p8(a: poly8x16_t, b: uint8x8_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "tbl {r:v}.8b, {{ {a:v}.16b }}, {b:v}.8b"]
pub fn vqtbl1_s8(a: int8x16_t, b: uint8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "tbl {r:v}.8b, {{ {a:v}.16b }}, {b:v}.8b"]
pub fn vqtbl1_u8(a: uint8x16_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "tbl {r:v}.16b, {{ {a:v}.16b }}, {b:v}.16b"]
pub fn vqtbl1q_p8(a: poly8x16_t, b: uint8x16_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "tbl {r:v}.16b, {{ {a:v}.16b }}, {b:v}.16b"]
pub fn vqtbl1q_s8(a: int8x16_t, b: uint8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "tbl {r:v}.16b, {{ {a:v}.16b }}, {b:v}.16b"]
pub fn vqtbl1q_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
pub fn vqtbl2_p8(a: poly8x16x2_t, b: uint8x8_t) -> poly8x8_t {
    let r0: poly8x8_t;
    unsafe { asm!("tbl v0.8b, {{ v0.16b, v1.16b }}, v2.8b", in("v0") a.0, lateout("v0") r0, inlateout("v1") a.1 => _, inlateout("v2") b => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbl2_s8(a: int8x16x2_t, b: uint8x8_t) -> int8x8_t {
    let r0: int8x8_t;
    unsafe { asm!("tbl v0.8b, {{ v0.16b, v1.16b }}, v2.8b", in("v0") a.0, lateout("v0") r0, inlateout("v1") a.1 => _, inlateout("v2") b => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbl2_u8(a: uint8x16x2_t, b: uint8x8_t) -> uint8x8_t {
    let r0: uint8x8_t;
    unsafe { asm!("tbl v0.8b, {{ v0.16b, v1.16b }}, v2.8b", in("v0") a.0, lateout("v0") r0, inlateout("v1") a.1 => _, inlateout("v2") b => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbl2q_p8(a: poly8x16x2_t, b: uint8x16_t) -> poly8x16_t {
    let r0: poly8x16_t;
    unsafe { asm!("tbl v0.16b, {{ v0.16b, v1.16b }}, v2.16b", inlateout("v0") a.0 => r0, inlateout("v1") a.1 => _, inlateout("v2") b => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbl2q_s8(a: int8x16x2_t, b: uint8x16_t) -> int8x16_t {
    let r0: int8x16_t;
    unsafe { asm!("tbl v0.16b, {{ v0.16b, v1.16b }}, v2.16b", inlateout("v0") a.0 => r0, inlateout("v1") a.1 => _, inlateout("v2") b => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbl2q_u8(a: uint8x16x2_t, b: uint8x16_t) -> uint8x16_t {
    let r0: uint8x16_t;
    unsafe { asm!("tbl v0.16b, {{ v0.16b, v1.16b }}, v2.16b", inlateout("v0") a.0 => r0, inlateout("v1") a.1 => _, inlateout("v2") b => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbl3_p8(a: poly8x16x3_t, b: uint8x8_t) -> poly8x8_t {
    let r0: poly8x8_t;
    unsafe { asm!("tbl v0.8b, {{ v0.16b, v1.16b, v2.16b }}, v3.8b", in("v0") a.0, lateout("v0") r0, inlateout("v1") a.1 => _, inlateout("v2") a.2 => _, inlateout("v3") b => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbl3_s8(a: int8x16x3_t, b: uint8x8_t) -> int8x8_t {
    let r0: int8x8_t;
    unsafe { asm!("tbl v0.8b, {{ v0.16b, v1.16b, v2.16b }}, v3.8b", in("v0") a.0, lateout("v0") r0, inlateout("v1") a.1 => _, inlateout("v2") a.2 => _, inlateout("v3") b => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbl3_u8(a: uint8x16x3_t, b: uint8x8_t) -> uint8x8_t {
    let r0: uint8x8_t;
    unsafe { asm!("tbl v0.8b, {{ v0.16b, v1.16b, v2.16b }}, v3.8b", in("v0") a.0, lateout("v0") r0, inlateout("v1") a.1 => _, inlateout("v2") a.2 => _, inlateout("v3") b => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbl3q_p8(a: poly8x16x3_t, b: uint8x16_t) -> poly8x16_t {
    let r0: poly8x16_t;
    unsafe { asm!("tbl v0.16b, {{ v0.16b, v1.16b, v2.16b }}, v3.16b", inlateout("v0") a.0 => r0, inlateout("v1") a.1 => _, inlateout("v2") a.2 => _, inlateout("v3") b => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbl3q_s8(a: int8x16x3_t, b: uint8x16_t) -> int8x16_t {
    let r0: int8x16_t;
    unsafe { asm!("tbl v0.16b, {{ v0.16b, v1.16b, v2.16b }}, v3.16b", inlateout("v0") a.0 => r0, inlateout("v1") a.1 => _, inlateout("v2") a.2 => _, inlateout("v3") b => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbl3q_u8(a: uint8x16x3_t, b: uint8x16_t) -> uint8x16_t {
    let r0: uint8x16_t;
    unsafe { asm!("tbl v0.16b, {{ v0.16b, v1.16b, v2.16b }}, v3.16b", inlateout("v0") a.0 => r0, inlateout("v1") a.1 => _, inlateout("v2") a.2 => _, inlateout("v3") b => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbl4_p8(a: poly8x16x4_t, b: uint8x8_t) -> poly8x8_t {
    let r0: poly8x8_t;
    unsafe { asm!("tbl v0.8b, {{ v0.16b, v1.16b, v2.16b, v3.16b }}, v4.8b", in("v0") a.0, lateout("v0") r0, inlateout("v1") a.1 => _, inlateout("v2") a.2 => _, inlateout("v3") a.3 => _, inlateout("v4") b => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbl4_s8(a: int8x16x4_t, b: uint8x8_t) -> int8x8_t {
    let r0: int8x8_t;
    unsafe { asm!("tbl v0.8b, {{ v0.16b, v1.16b, v2.16b, v3.16b }}, v4.8b", in("v0") a.0, lateout("v0") r0, inlateout("v1") a.1 => _, inlateout("v2") a.2 => _, inlateout("v3") a.3 => _, inlateout("v4") b => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbl4_u8(a: uint8x16x4_t, b: uint8x8_t) -> uint8x8_t {
    let r0: uint8x8_t;
    unsafe { asm!("tbl v0.8b, {{ v0.16b, v1.16b, v2.16b, v3.16b }}, v4.8b", in("v0") a.0, lateout("v0") r0, inlateout("v1") a.1 => _, inlateout("v2") a.2 => _, inlateout("v3") a.3 => _, inlateout("v4") b => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbl4q_p8(a: poly8x16x4_t, b: uint8x16_t) -> poly8x16_t {
    let r0: poly8x16_t;
    unsafe { asm!("tbl v0.16b, {{ v0.16b, v1.16b, v2.16b, v3.16b }}, v4.16b", inlateout("v0") a.0 => r0, inlateout("v1") a.1 => _, inlateout("v2") a.2 => _, inlateout("v3") a.3 => _, inlateout("v4") b => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbl4q_s8(a: int8x16x4_t, b: uint8x16_t) -> int8x16_t {
    let r0: int8x16_t;
    unsafe { asm!("tbl v0.16b, {{ v0.16b, v1.16b, v2.16b, v3.16b }}, v4.16b", inlateout("v0") a.0 => r0, inlateout("v1") a.1 => _, inlateout("v2") a.2 => _, inlateout("v3") a.3 => _, inlateout("v4") b => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbl4q_u8(a: uint8x16x4_t, b: uint8x16_t) -> uint8x16_t {
    let r0: uint8x16_t;
    unsafe { asm!("tbl v0.16b, {{ v0.16b, v1.16b, v2.16b, v3.16b }}, v4.16b", inlateout("v0") a.0 => r0, inlateout("v1") a.1 => _, inlateout("v2") a.2 => _, inlateout("v3") a.3 => _, inlateout("v4") b => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "tbx {a:v}.8b, {{ {b:v}.16b }}, {c:v}.8b"]
pub fn vqtbx1_p8(a: poly8x8_t, b: poly8x16_t, c: uint8x8_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "tbx {a:v}.8b, {{ {b:v}.16b }}, {c:v}.8b"]
pub fn vqtbx1_s8(a: int8x8_t, b: int8x16_t, c: uint8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "tbx {a:v}.8b, {{ {b:v}.16b }}, {c:v}.8b"]
pub fn vqtbx1_u8(a: uint8x8_t, b: uint8x16_t, c: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "tbx {a:v}.16b, {{ {b:v}.16b }}, {c:v}.16b"]
pub fn vqtbx1q_p8(a: poly8x16_t, b: poly8x16_t, c: uint8x16_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "tbx {a:v}.16b, {{ {b:v}.16b }}, {c:v}.16b"]
pub fn vqtbx1q_s8(a: int8x16_t, b: int8x16_t, c: uint8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "tbx {a:v}.16b, {{ {b:v}.16b }}, {c:v}.16b"]
pub fn vqtbx1q_u8(a: uint8x16_t, b: uint8x16_t, c: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
pub fn vqtbx2_p8(a: poly8x8_t, b: poly8x16x2_t, c: uint8x8_t) -> poly8x8_t {
    let r0: poly8x8_t;
    unsafe { asm!("tbx v0.8b, {{ v1.16b, v2.16b }}, v3.8b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbx2_s8(a: int8x8_t, b: int8x16x2_t, c: uint8x8_t) -> int8x8_t {
    let r0: int8x8_t;
    unsafe { asm!("tbx v0.8b, {{ v1.16b, v2.16b }}, v3.8b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbx2_u8(a: uint8x8_t, b: uint8x16x2_t, c: uint8x8_t) -> uint8x8_t {
    let r0: uint8x8_t;
    unsafe { asm!("tbx v0.8b, {{ v1.16b, v2.16b }}, v3.8b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbx2q_p8(a: poly8x16_t, b: poly8x16x2_t, c: uint8x16_t) -> poly8x16_t {
    let r0: poly8x16_t;
    unsafe { asm!("tbx v0.16b, {{ v1.16b, v2.16b }}, v3.16b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbx2q_s8(a: int8x16_t, b: int8x16x2_t, c: uint8x16_t) -> int8x16_t {
    let r0: int8x16_t;
    unsafe { asm!("tbx v0.16b, {{ v1.16b, v2.16b }}, v3.16b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbx2q_u8(a: uint8x16_t, b: uint8x16x2_t, c: uint8x16_t) -> uint8x16_t {
    let r0: uint8x16_t;
    unsafe { asm!("tbx v0.16b, {{ v1.16b, v2.16b }}, v3.16b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbx3_p8(a: poly8x8_t, b: poly8x16x3_t, c: uint8x8_t) -> poly8x8_t {
    let r0: poly8x8_t;
    unsafe { asm!("tbx v0.8b, {{ v1.16b, v2.16b, v3.16b }}, v4.8b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") b.2 => _, inlateout("v4") c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbx3_s8(a: int8x8_t, b: int8x16x3_t, c: uint8x8_t) -> int8x8_t {
    let r0: int8x8_t;
    unsafe { asm!("tbx v0.8b, {{ v1.16b, v2.16b, v3.16b }}, v4.8b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") b.2 => _, inlateout("v4") c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbx3_u8(a: uint8x8_t, b: uint8x16x3_t, c: uint8x8_t) -> uint8x8_t {
    let r0: uint8x8_t;
    unsafe { asm!("tbx v0.8b, {{ v1.16b, v2.16b, v3.16b }}, v4.8b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") b.2 => _, inlateout("v4") c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbx3q_p8(a: poly8x16_t, b: poly8x16x3_t, c: uint8x16_t) -> poly8x16_t {
    let r0: poly8x16_t;
    unsafe { asm!("tbx v0.16b, {{ v1.16b, v2.16b, v3.16b }}, v4.16b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") b.2 => _, inlateout("v4") c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbx3q_s8(a: int8x16_t, b: int8x16x3_t, c: uint8x16_t) -> int8x16_t {
    let r0: int8x16_t;
    unsafe { asm!("tbx v0.16b, {{ v1.16b, v2.16b, v3.16b }}, v4.16b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") b.2 => _, inlateout("v4") c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbx3q_u8(a: uint8x16_t, b: uint8x16x3_t, c: uint8x16_t) -> uint8x16_t {
    let r0: uint8x16_t;
    unsafe { asm!("tbx v0.16b, {{ v1.16b, v2.16b, v3.16b }}, v4.16b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") b.2 => _, inlateout("v4") c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbx4_p8(a: poly8x8_t, b: poly8x16x4_t, c: uint8x8_t) -> poly8x8_t {
    let r0: poly8x8_t;
    unsafe { asm!("tbx v0.8b, {{ v1.16b, v2.16b, v3.16b, v4.16b }}, v5.8b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") b.2 => _, inlateout("v4") b.3 => _, inlateout("v5") c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbx4_s8(a: int8x8_t, b: int8x16x4_t, c: uint8x8_t) -> int8x8_t {
    let r0: int8x8_t;
    unsafe { asm!("tbx v0.8b, {{ v1.16b, v2.16b, v3.16b, v4.16b }}, v5.8b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") b.2 => _, inlateout("v4") b.3 => _, inlateout("v5") c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbx4_u8(a: uint8x8_t, b: uint8x16x4_t, c: uint8x8_t) -> uint8x8_t {
    let r0: uint8x8_t;
    unsafe { asm!("tbx v0.8b, {{ v1.16b, v2.16b, v3.16b, v4.16b }}, v5.8b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") b.2 => _, inlateout("v4") b.3 => _, inlateout("v5") c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbx4q_p8(a: poly8x16_t, b: poly8x16x4_t, c: uint8x16_t) -> poly8x16_t {
    let r0: poly8x16_t;
    unsafe { asm!("tbx v0.16b, {{ v1.16b, v2.16b, v3.16b, v4.16b }}, v5.16b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") b.2 => _, inlateout("v4") b.3 => _, inlateout("v5") c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbx4q_s8(a: int8x16_t, b: int8x16x4_t, c: uint8x16_t) -> int8x16_t {
    let r0: int8x16_t;
    unsafe { asm!("tbx v0.16b, {{ v1.16b, v2.16b, v3.16b, v4.16b }}, v5.16b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") b.2 => _, inlateout("v4") b.3 => _, inlateout("v5") c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vqtbx4q_u8(a: uint8x16_t, b: uint8x16x4_t, c: uint8x16_t) -> uint8x16_t {
    let r0: uint8x16_t;
    unsafe { asm!("tbx v0.16b, {{ v1.16b, v2.16b, v3.16b, v4.16b }}, v5.16b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") b.2 => _, inlateout("v4") b.3 => _, inlateout("v5") c => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "raddhn2 {a:v}.16b, {b:v}.8h, {c:v}.8h"]
pub fn vraddhn_high_s16(a: int8x8_t, b: int16x8_t, c: int16x8_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "raddhn2 {a:v}.8h, {b:v}.4s, {c:v}.4s"]
pub fn vraddhn_high_s32(a: int16x4_t, b: int32x4_t, c: int32x4_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "raddhn2 {a:v}.4s, {b:v}.2d, {c:v}.2d"]
pub fn vraddhn_high_s64(a: int32x2_t, b: int64x2_t, c: int64x2_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "raddhn2 {a:v}.16b, {b:v}.8h, {c:v}.8h"]
pub fn vraddhn_high_u16(a: uint8x8_t, b: uint16x8_t, c: uint16x8_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "raddhn2 {a:v}.8h, {b:v}.4s, {c:v}.4s"]
pub fn vraddhn_high_u32(a: uint16x4_t, b: uint32x4_t, c: uint32x4_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "raddhn2 {a:v}.4s, {b:v}.2d, {c:v}.2d"]
pub fn vraddhn_high_u64(a: uint32x2_t, b: uint64x2_t, c: uint64x2_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "raddhn {r:v}.8b, {a:v}.8h, {b:v}.8h"]
pub fn vraddhn_s16(a: int16x8_t, b: int16x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "raddhn {r:v}.4h, {a:v}.4s, {b:v}.4s"]
pub fn vraddhn_s32(a: int32x4_t, b: int32x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "raddhn {r:v}.2s, {a:v}.2d, {b:v}.2d"]
pub fn vraddhn_s64(a: int64x2_t, b: int64x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "raddhn {r:v}.8b, {a:v}.8h, {b:v}.8h"]
pub fn vraddhn_u16(a: uint16x8_t, b: uint16x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "raddhn {r:v}.4h, {a:v}.4s, {b:v}.4s"]
pub fn vraddhn_u32(a: uint32x4_t, b: uint32x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "raddhn {r:v}.2s, {a:v}.2d, {b:v}.2d"]
pub fn vraddhn_u64(a: uint64x2_t, b: uint64x2_t) -> uint32x2_t;

#[target_feature(enable = "neon,sha3")]
#[rustc_intrinsic = "rax1 {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vrax1q_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rbit {r:v}.8b, {a:v}.8b"]
pub fn vrbit_p8(a: poly8x8_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rbit {r:v}.8b, {a:v}.8b"]
pub fn vrbit_s8(a: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rbit {r:v}.8b, {a:v}.8b"]
pub fn vrbit_u8(a: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rbit {r:v}.16b, {a:v}.16b"]
pub fn vrbitq_p8(a: poly8x16_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rbit {r:v}.16b, {a:v}.16b"]
pub fn vrbitq_s8(a: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rbit {r:v}.16b, {a:v}.16b"]
pub fn vrbitq_u8(a: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "frecpe {r:v}.4h, {a:v}.4h"]
pub fn vrecpe_f16(a: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frecpe {r:v}.2s, {a:v}.2s"]
pub fn vrecpe_f32(a: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frecpe {r:d}, {a:d}"]
pub fn vrecpe_f64(a: float64x1_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "urecpe {r:v}.2s, {a:v}.2s"]
pub fn vrecpe_u32(a: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frecpe {r:d}, {a:d}"]
pub fn vrecped_f64(a: f64) -> f64;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "frecpe {r:v}.8h, {a:v}.8h"]
pub fn vrecpeq_f16(a: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frecpe {r:v}.4s, {a:v}.4s"]
pub fn vrecpeq_f32(a: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frecpe {r:v}.2d, {a:v}.2d"]
pub fn vrecpeq_f64(a: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "urecpe {r:v}.4s, {a:v}.4s"]
pub fn vrecpeq_u32(a: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frecpe {r:s}, {a:s}"]
pub fn vrecpes_f32(a: f32) -> f32;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "frecps {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vrecps_f16(a: float16x4_t, b: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frecps {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vrecps_f32(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frecps {r:d}, {a:d}, {b:d}"]
pub fn vrecps_f64(a: float64x1_t, b: float64x1_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frecps {r:d}, {a:d}, {b:d}"]
pub fn vrecpsd_f64(a: f64, b: f64) -> f64;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "frecps {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vrecpsq_f16(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frecps {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vrecpsq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frecps {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vrecpsq_f64(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frecps {r:s}, {a:s}, {b:s}"]
pub fn vrecpss_f32(a: f32, b: f32) -> f32;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frecpx {r:d}, {a:d}"]
pub fn vrecpxd_f64(a: f64) -> f64;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frecpx {r:s}, {a:s}"]
pub fn vrecpxs_f32(a: f32) -> f32;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f16_f32(a: float32x2_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f16_f64(a: float64x1_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f16_p16(a: poly16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f16_p64(a: poly64x1_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f16_p8(a: poly8x8_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f16_s16(a: int16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f16_s32(a: int32x2_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f16_s64(a: int64x1_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f16_s8(a: int8x8_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f16_u16(a: uint16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f16_u32(a: uint32x2_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f16_u64(a: uint64x1_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f16_u8(a: uint8x8_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f32_f16(a: float16x4_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f32_f64(a: float64x1_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f32_p16(a: poly16x4_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f32_p64(a: poly64x1_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f32_p8(a: poly8x8_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f32_s16(a: int16x4_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f32_s32(a: int32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f32_s64(a: int64x1_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f32_s8(a: int8x8_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f32_u16(a: uint16x4_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f32_u32(a: uint32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f32_u64(a: uint64x1_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f32_u8(a: uint8x8_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f64_f16(a: float16x4_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f64_f32(a: float32x2_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f64_p16(a: poly16x4_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f64_p64(a: poly64x1_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f64_p8(a: poly8x8_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f64_s16(a: int16x4_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f64_s32(a: int32x2_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f64_s64(a: int64x1_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f64_s8(a: int8x8_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f64_u16(a: uint16x4_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f64_u32(a: uint32x2_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f64_u64(a: uint64x1_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_f64_u8(a: uint8x8_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p16_f16(a: float16x4_t) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p16_f32(a: float32x2_t) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p16_f64(a: float64x1_t) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p16_p64(a: poly64x1_t) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p16_p8(a: poly8x8_t) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p16_s16(a: int16x4_t) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p16_s32(a: int32x2_t) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p16_s64(a: int64x1_t) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p16_s8(a: int8x8_t) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p16_u16(a: uint16x4_t) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p16_u32(a: uint32x2_t) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p16_u64(a: uint64x1_t) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p16_u8(a: uint8x8_t) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p64_f16(a: float16x4_t) -> poly64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p64_f32(a: float32x2_t) -> poly64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p64_f64(a: float64x1_t) -> poly64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p64_p16(a: poly16x4_t) -> poly64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p64_p8(a: poly8x8_t) -> poly64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p64_s16(a: int16x4_t) -> poly64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p64_s32(a: int32x2_t) -> poly64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p64_s64(a: int64x1_t) -> poly64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p64_s8(a: int8x8_t) -> poly64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p64_u16(a: uint16x4_t) -> poly64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p64_u32(a: uint32x2_t) -> poly64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p64_u64(a: uint64x1_t) -> poly64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p64_u8(a: uint8x8_t) -> poly64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p8_f16(a: float16x4_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p8_f32(a: float32x2_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p8_f64(a: float64x1_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p8_p16(a: poly16x4_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p8_p64(a: poly64x1_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p8_s16(a: int16x4_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p8_s32(a: int32x2_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p8_s64(a: int64x1_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p8_s8(a: int8x8_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p8_u16(a: uint16x4_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p8_u32(a: uint32x2_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p8_u64(a: uint64x1_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_p8_u8(a: uint8x8_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s16_f16(a: float16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s16_f32(a: float32x2_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s16_f64(a: float64x1_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s16_p16(a: poly16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s16_p64(a: poly64x1_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s16_p8(a: poly8x8_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s16_s32(a: int32x2_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s16_s64(a: int64x1_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s16_s8(a: int8x8_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s16_u16(a: uint16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s16_u32(a: uint32x2_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s16_u64(a: uint64x1_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s16_u8(a: uint8x8_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s32_f16(a: float16x4_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s32_f32(a: float32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s32_f64(a: float64x1_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s32_p16(a: poly16x4_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s32_p64(a: poly64x1_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s32_p8(a: poly8x8_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s32_s16(a: int16x4_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s32_s64(a: int64x1_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s32_s8(a: int8x8_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s32_u16(a: uint16x4_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s32_u32(a: uint32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s32_u64(a: uint64x1_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s32_u8(a: uint8x8_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s64_f16(a: float16x4_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s64_f32(a: float32x2_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s64_f64(a: float64x1_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s64_p16(a: poly16x4_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s64_p64(a: poly64x1_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s64_p8(a: poly8x8_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s64_s16(a: int16x4_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s64_s32(a: int32x2_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s64_s8(a: int8x8_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s64_u16(a: uint16x4_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s64_u32(a: uint32x2_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s64_u64(a: uint64x1_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s64_u8(a: uint8x8_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s8_f16(a: float16x4_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s8_f32(a: float32x2_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s8_f64(a: float64x1_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s8_p16(a: poly16x4_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s8_p64(a: poly64x1_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s8_p8(a: poly8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s8_s16(a: int16x4_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s8_s32(a: int32x2_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s8_s64(a: int64x1_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s8_u16(a: uint16x4_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s8_u32(a: uint32x2_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s8_u64(a: uint64x1_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_s8_u8(a: uint8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u16_f16(a: float16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u16_f32(a: float32x2_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u16_f64(a: float64x1_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u16_p16(a: poly16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u16_p64(a: poly64x1_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u16_p8(a: poly8x8_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u16_s16(a: int16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u16_s32(a: int32x2_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u16_s64(a: int64x1_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u16_s8(a: int8x8_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u16_u32(a: uint32x2_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u16_u64(a: uint64x1_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u16_u8(a: uint8x8_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u32_f16(a: float16x4_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u32_f32(a: float32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u32_f64(a: float64x1_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u32_p16(a: poly16x4_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u32_p64(a: poly64x1_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u32_p8(a: poly8x8_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u32_s16(a: int16x4_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u32_s32(a: int32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u32_s64(a: int64x1_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u32_s8(a: int8x8_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u32_u16(a: uint16x4_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u32_u64(a: uint64x1_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u32_u8(a: uint8x8_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u64_f16(a: float16x4_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u64_f32(a: float32x2_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u64_f64(a: float64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u64_p16(a: poly16x4_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u64_p64(a: poly64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u64_p8(a: poly8x8_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u64_s16(a: int16x4_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u64_s32(a: int32x2_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u64_s64(a: int64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u64_s8(a: int8x8_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u64_u16(a: uint16x4_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u64_u32(a: uint32x2_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u64_u8(a: uint8x8_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u8_f16(a: float16x4_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u8_f32(a: float32x2_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u8_f64(a: float64x1_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u8_p16(a: poly16x4_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u8_p64(a: poly64x1_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u8_p8(a: poly8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u8_s16(a: int16x4_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u8_s32(a: int32x2_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u8_s64(a: int64x1_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u8_s8(a: int8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u8_u16(a: uint16x4_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u8_u32(a: uint32x2_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpret_u8_u64(a: uint64x1_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f16_f32(a: float32x4_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f16_f64(a: float64x2_t) -> float16x8_t;

#[target_feature(enable = "neon")]
pub fn vreinterpretq_f16_p128(a: u128) -> float16x8_t {
    let a: uint8x16_t = unsafe { transmute(a) };
    let r: float16x8_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    r
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f16_p16(a: poly16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f16_p64(a: poly64x2_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f16_p8(a: poly8x16_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f16_s16(a: int16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f16_s32(a: int32x4_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f16_s64(a: int64x2_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f16_s8(a: int8x16_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f16_u16(a: uint16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f16_u32(a: uint32x4_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f16_u64(a: uint64x2_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f16_u8(a: uint8x16_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f32_f16(a: float16x8_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f32_f64(a: float64x2_t) -> float32x4_t;

#[target_feature(enable = "neon")]
pub fn vreinterpretq_f32_p128(a: u128) -> float32x4_t {
    let a: uint8x16_t = unsafe { transmute(a) };
    let r: float32x4_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    r
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f32_p16(a: poly16x8_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f32_p64(a: poly64x2_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f32_p8(a: poly8x16_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f32_s16(a: int16x8_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f32_s32(a: int32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f32_s64(a: int64x2_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f32_s8(a: int8x16_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f32_u16(a: uint16x8_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f32_u32(a: uint32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f32_u64(a: uint64x2_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f32_u8(a: uint8x16_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f64_f16(a: float16x8_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f64_f32(a: float32x4_t) -> float64x2_t;

#[target_feature(enable = "neon")]
pub fn vreinterpretq_f64_p128(a: u128) -> float64x2_t {
    let a: uint8x16_t = unsafe { transmute(a) };
    let r: float64x2_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    r
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f64_p16(a: poly16x8_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f64_p64(a: poly64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f64_p8(a: poly8x16_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f64_s16(a: int16x8_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f64_s32(a: int32x4_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f64_s64(a: int64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f64_s8(a: int8x16_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f64_u16(a: uint16x8_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f64_u32(a: uint32x4_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f64_u64(a: uint64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_f64_u8(a: uint8x16_t) -> float64x2_t;

#[target_feature(enable = "neon")]
pub fn vreinterpretq_p128_f16(a: float16x8_t) -> u128 {
    let r: uint8x16_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    unsafe { transmute(r) }
}

#[target_feature(enable = "neon")]
pub fn vreinterpretq_p128_f32(a: float32x4_t) -> u128 {
    let r: uint8x16_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    unsafe { transmute(r) }
}

#[target_feature(enable = "neon")]
pub fn vreinterpretq_p128_f64(a: float64x2_t) -> u128 {
    let r: uint8x16_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    unsafe { transmute(r) }
}

#[target_feature(enable = "neon")]
pub fn vreinterpretq_p128_p16(a: poly16x8_t) -> u128 {
    let r: uint8x16_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    unsafe { transmute(r) }
}

#[target_feature(enable = "neon,aes")]
pub fn vreinterpretq_p128_p64(a: poly64x2_t) -> u128 {
    let r: uint8x16_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    unsafe { transmute(r) }
}

#[target_feature(enable = "neon")]
pub fn vreinterpretq_p128_p8(a: poly8x16_t) -> u128 {
    let r: uint8x16_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    unsafe { transmute(r) }
}

#[target_feature(enable = "neon")]
pub fn vreinterpretq_p128_s16(a: int16x8_t) -> u128 {
    let r: uint8x16_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    unsafe { transmute(r) }
}

#[target_feature(enable = "neon")]
pub fn vreinterpretq_p128_s32(a: int32x4_t) -> u128 {
    let r: uint8x16_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    unsafe { transmute(r) }
}

#[target_feature(enable = "neon")]
pub fn vreinterpretq_p128_s64(a: int64x2_t) -> u128 {
    let r: uint8x16_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    unsafe { transmute(r) }
}

#[target_feature(enable = "neon")]
pub fn vreinterpretq_p128_s8(a: int8x16_t) -> u128 {
    let r: uint8x16_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    unsafe { transmute(r) }
}

#[target_feature(enable = "neon")]
pub fn vreinterpretq_p128_u16(a: uint16x8_t) -> u128 {
    let r: uint8x16_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    unsafe { transmute(r) }
}

#[target_feature(enable = "neon")]
pub fn vreinterpretq_p128_u32(a: uint32x4_t) -> u128 {
    let r: uint8x16_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    unsafe { transmute(r) }
}

#[target_feature(enable = "neon")]
pub fn vreinterpretq_p128_u64(a: uint64x2_t) -> u128 {
    let r: uint8x16_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    unsafe { transmute(r) }
}

#[target_feature(enable = "neon")]
pub fn vreinterpretq_p128_u8(a: uint8x16_t) -> u128 {
    let r: uint8x16_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    unsafe { transmute(r) }
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p16_f16(a: float16x8_t) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p16_f32(a: float32x4_t) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p16_f64(a: float64x2_t) -> poly16x8_t;

#[target_feature(enable = "neon,aes")]
pub fn vreinterpretq_p16_p128(a: u128) -> poly16x8_t {
    let a: uint8x16_t = unsafe { transmute(a) };
    let r: poly16x8_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    r
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p16_p64(a: poly64x2_t) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p16_p8(a: poly8x16_t) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p16_s16(a: int16x8_t) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p16_s32(a: int32x4_t) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p16_s64(a: int64x2_t) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p16_s8(a: int8x16_t) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p16_u16(a: uint16x8_t) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p16_u32(a: uint32x4_t) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p16_u64(a: uint64x2_t) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p16_u8(a: uint8x16_t) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p64_f16(a: float16x8_t) -> poly64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p64_f32(a: float32x4_t) -> poly64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p64_f64(a: float64x2_t) -> poly64x2_t;

#[target_feature(enable = "neon,aes")]
pub fn vreinterpretq_p64_p128(a: u128) -> poly64x2_t {
    let a: uint8x16_t = unsafe { transmute(a) };
    let r: poly64x2_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    r
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p64_p16(a: poly16x8_t) -> poly64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p64_p8(a: poly8x16_t) -> poly64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p64_s16(a: int16x8_t) -> poly64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p64_s32(a: int32x4_t) -> poly64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p64_s64(a: int64x2_t) -> poly64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p64_s8(a: int8x16_t) -> poly64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p64_u16(a: uint16x8_t) -> poly64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p64_u32(a: uint32x4_t) -> poly64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p64_u64(a: uint64x2_t) -> poly64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p64_u8(a: uint8x16_t) -> poly64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p8_f16(a: float16x8_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p8_f32(a: float32x4_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p8_f64(a: float64x2_t) -> poly8x16_t;

#[target_feature(enable = "neon,aes")]
pub fn vreinterpretq_p8_p128(a: u128) -> poly8x16_t {
    let a: uint8x16_t = unsafe { transmute(a) };
    let r: poly8x16_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    r
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p8_p16(a: poly16x8_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p8_p64(a: poly64x2_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p8_s16(a: int16x8_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p8_s32(a: int32x4_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p8_s64(a: int64x2_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p8_s8(a: int8x16_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p8_u16(a: uint16x8_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p8_u32(a: uint32x4_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p8_u64(a: uint64x2_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_p8_u8(a: uint8x16_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s16_f16(a: float16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s16_f32(a: float32x4_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s16_f64(a: float64x2_t) -> int16x8_t;

#[target_feature(enable = "neon,aes")]
pub fn vreinterpretq_s16_p128(a: u128) -> int16x8_t {
    let a: uint8x16_t = unsafe { transmute(a) };
    let r: int16x8_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    r
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s16_p16(a: poly16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s16_p64(a: poly64x2_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s16_p8(a: poly8x16_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s16_s32(a: int32x4_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s16_s64(a: int64x2_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s16_s8(a: int8x16_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s16_u16(a: uint16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s16_u32(a: uint32x4_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s16_u64(a: uint64x2_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s16_u8(a: uint8x16_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s32_f16(a: float16x8_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s32_f32(a: float32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s32_f64(a: float64x2_t) -> int32x4_t;

#[target_feature(enable = "neon,aes")]
pub fn vreinterpretq_s32_p128(a: u128) -> int32x4_t {
    let a: uint8x16_t = unsafe { transmute(a) };
    let r: int32x4_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    r
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s32_p16(a: poly16x8_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s32_p64(a: poly64x2_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s32_p8(a: poly8x16_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s32_s16(a: int16x8_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s32_s64(a: int64x2_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s32_s8(a: int8x16_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s32_u16(a: uint16x8_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s32_u32(a: uint32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s32_u64(a: uint64x2_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s32_u8(a: uint8x16_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s64_f16(a: float16x8_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s64_f32(a: float32x4_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s64_f64(a: float64x2_t) -> int64x2_t;

#[target_feature(enable = "neon,aes")]
pub fn vreinterpretq_s64_p128(a: u128) -> int64x2_t {
    let a: uint8x16_t = unsafe { transmute(a) };
    let r: int64x2_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    r
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s64_p16(a: poly16x8_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s64_p64(a: poly64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s64_p8(a: poly8x16_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s64_s16(a: int16x8_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s64_s32(a: int32x4_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s64_s8(a: int8x16_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s64_u16(a: uint16x8_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s64_u32(a: uint32x4_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s64_u64(a: uint64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s64_u8(a: uint8x16_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s8_f16(a: float16x8_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s8_f32(a: float32x4_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s8_f64(a: float64x2_t) -> int8x16_t;

#[target_feature(enable = "neon,aes")]
pub fn vreinterpretq_s8_p128(a: u128) -> int8x16_t {
    let a: uint8x16_t = unsafe { transmute(a) };
    let r: int8x16_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    r
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s8_p16(a: poly16x8_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s8_p64(a: poly64x2_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s8_p8(a: poly8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s8_s16(a: int16x8_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s8_s32(a: int32x4_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s8_s64(a: int64x2_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s8_u16(a: uint16x8_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s8_u32(a: uint32x4_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s8_u64(a: uint64x2_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_s8_u8(a: uint8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u16_f16(a: float16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u16_f32(a: float32x4_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u16_f64(a: float64x2_t) -> uint16x8_t;

#[target_feature(enable = "neon,aes")]
pub fn vreinterpretq_u16_p128(a: u128) -> uint16x8_t {
    let a: uint8x16_t = unsafe { transmute(a) };
    let r: uint16x8_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    r
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u16_p16(a: poly16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u16_p64(a: poly64x2_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u16_p8(a: poly8x16_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u16_s16(a: int16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u16_s32(a: int32x4_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u16_s64(a: int64x2_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u16_s8(a: int8x16_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u16_u32(a: uint32x4_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u16_u64(a: uint64x2_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u16_u8(a: uint8x16_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u32_f16(a: float16x8_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u32_f32(a: float32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u32_f64(a: float64x2_t) -> uint32x4_t;

#[target_feature(enable = "neon,aes")]
pub fn vreinterpretq_u32_p128(a: u128) -> uint32x4_t {
    let a: uint8x16_t = unsafe { transmute(a) };
    let r: uint32x4_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    r
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u32_p16(a: poly16x8_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u32_p64(a: poly64x2_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u32_p8(a: poly8x16_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u32_s16(a: int16x8_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u32_s32(a: int32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u32_s64(a: int64x2_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u32_s8(a: int8x16_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u32_u16(a: uint16x8_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u32_u64(a: uint64x2_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u32_u8(a: uint8x16_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u64_f16(a: float16x8_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u64_f32(a: float32x4_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u64_f64(a: float64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon,aes")]
pub fn vreinterpretq_u64_p128(a: u128) -> uint64x2_t {
    let a: uint8x16_t = unsafe { transmute(a) };
    let r: uint64x2_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    r
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u64_p16(a: poly16x8_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u64_p64(a: poly64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u64_p8(a: poly8x16_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u64_s16(a: int16x8_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u64_s32(a: int32x4_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u64_s64(a: int64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u64_s8(a: int8x16_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u64_u16(a: uint16x8_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u64_u32(a: uint32x4_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u64_u8(a: uint8x16_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u8_f16(a: float16x8_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u8_f32(a: float32x4_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u8_f64(a: float64x2_t) -> uint8x16_t;

#[target_feature(enable = "neon,aes")]
pub fn vreinterpretq_u8_p128(a: u128) -> uint8x16_t {
    let a: uint8x16_t = unsafe { transmute(a) };
    let r: uint8x16_t;
    unsafe { asm!("mov {r:v}.16b, {a:v}.16b", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    r
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u8_p16(a: poly16x8_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u8_p64(a: poly64x2_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u8_p8(a: poly8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u8_s16(a: int16x8_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u8_s32(a: int32x4_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u8_s64(a: int64x2_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u8_s8(a: int8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u8_u16(a: uint16x8_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u8_u32(a: uint32x4_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "{a}"]
pub fn vreinterpretq_u8_u64(a: uint64x2_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev16 {r:v}.8b, {a:v}.8b"]
pub fn vrev16_p8(a: poly8x8_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev16 {r:v}.8b, {a:v}.8b"]
pub fn vrev16_s8(a: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev16 {r:v}.8b, {a:v}.8b"]
pub fn vrev16_u8(a: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev16 {r:v}.16b, {a:v}.16b"]
pub fn vrev16q_p8(a: poly8x16_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev16 {r:v}.16b, {a:v}.16b"]
pub fn vrev16q_s8(a: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev16 {r:v}.16b, {a:v}.16b"]
pub fn vrev16q_u8(a: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev32 {r:v}.4h, {a:v}.4h"]
pub fn vrev32_p16(a: poly16x4_t) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev32 {r:v}.8b, {a:v}.8b"]
pub fn vrev32_p8(a: poly8x8_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev32 {r:v}.4h, {a:v}.4h"]
pub fn vrev32_s16(a: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev32 {r:v}.8b, {a:v}.8b"]
pub fn vrev32_s8(a: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev32 {r:v}.4h, {a:v}.4h"]
pub fn vrev32_u16(a: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev32 {r:v}.8b, {a:v}.8b"]
pub fn vrev32_u8(a: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev32 {r:v}.8h, {a:v}.8h"]
pub fn vrev32q_p16(a: poly16x8_t) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev32 {r:v}.16b, {a:v}.16b"]
pub fn vrev32q_p8(a: poly8x16_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev32 {r:v}.8h, {a:v}.8h"]
pub fn vrev32q_s16(a: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev32 {r:v}.16b, {a:v}.16b"]
pub fn vrev32q_s8(a: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev32 {r:v}.8h, {a:v}.8h"]
pub fn vrev32q_u16(a: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev32 {r:v}.16b, {a:v}.16b"]
pub fn vrev32q_u8(a: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "rev64 {r:v}.4h, {a:v}.4h"]
pub fn vrev64_f16(a: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev64 {r:v}.2s, {a:v}.2s"]
pub fn vrev64_f32(a: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev64 {r:v}.4h, {a:v}.4h"]
pub fn vrev64_p16(a: poly16x4_t) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev64 {r:v}.8b, {a:v}.8b"]
pub fn vrev64_p8(a: poly8x8_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev64 {r:v}.4h, {a:v}.4h"]
pub fn vrev64_s16(a: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev64 {r:v}.2s, {a:v}.2s"]
pub fn vrev64_s32(a: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev64 {r:v}.8b, {a:v}.8b"]
pub fn vrev64_s8(a: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev64 {r:v}.4h, {a:v}.4h"]
pub fn vrev64_u16(a: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev64 {r:v}.2s, {a:v}.2s"]
pub fn vrev64_u32(a: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev64 {r:v}.8b, {a:v}.8b"]
pub fn vrev64_u8(a: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "rev64 {r:v}.8h, {a:v}.8h"]
pub fn vrev64q_f16(a: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev64 {r:v}.4s, {a:v}.4s"]
pub fn vrev64q_f32(a: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev64 {r:v}.8h, {a:v}.8h"]
pub fn vrev64q_p16(a: poly16x8_t) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev64 {r:v}.16b, {a:v}.16b"]
pub fn vrev64q_p8(a: poly8x16_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev64 {r:v}.8h, {a:v}.8h"]
pub fn vrev64q_s16(a: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev64 {r:v}.4s, {a:v}.4s"]
pub fn vrev64q_s32(a: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev64 {r:v}.16b, {a:v}.16b"]
pub fn vrev64q_s8(a: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev64 {r:v}.8h, {a:v}.8h"]
pub fn vrev64q_u16(a: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev64 {r:v}.4s, {a:v}.4s"]
pub fn vrev64q_u32(a: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rev64 {r:v}.16b, {a:v}.16b"]
pub fn vrev64q_u8(a: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srhadd {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vrhadd_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srhadd {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vrhadd_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srhadd {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vrhadd_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "urhadd {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vrhadd_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "urhadd {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vrhadd_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "urhadd {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vrhadd_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srhadd {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vrhaddq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srhadd {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vrhaddq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srhadd {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vrhaddq_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "urhadd {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vrhaddq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "urhadd {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vrhaddq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "urhadd {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vrhaddq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "frintz {r:v}.4h, {a:v}.4h"]
pub fn vrnd_f16(a: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frintz {r:v}.2s, {a:v}.2s"]
pub fn vrnd_f32(a: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frintz {r:d}, {a:d}"]
pub fn vrnd_f64(a: float64x1_t) -> float64x1_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "frinta {r:v}.4h, {a:v}.4h"]
pub fn vrnda_f16(a: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frinta {r:v}.2s, {a:v}.2s"]
pub fn vrnda_f32(a: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frinta {r:d}, {a:d}"]
pub fn vrnda_f64(a: float64x1_t) -> float64x1_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "frinta {r:v}.8h, {a:v}.8h"]
pub fn vrndaq_f16(a: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frinta {r:v}.4s, {a:v}.4s"]
pub fn vrndaq_f32(a: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frinta {r:v}.2d, {a:v}.2d"]
pub fn vrndaq_f64(a: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "frinti {r:v}.4h, {a:v}.4h"]
pub fn vrndi_f16(a: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frinti {r:v}.2s, {a:v}.2s"]
pub fn vrndi_f32(a: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frinti {r:d}, {a:d}"]
pub fn vrndi_f64(a: float64x1_t) -> float64x1_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "frinti {r:v}.8h, {a:v}.8h"]
pub fn vrndiq_f16(a: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frinti {r:v}.4s, {a:v}.4s"]
pub fn vrndiq_f32(a: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frinti {r:v}.2d, {a:v}.2d"]
pub fn vrndiq_f64(a: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "frintm {r:v}.4h, {a:v}.4h"]
pub fn vrndm_f16(a: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frintm {r:v}.2s, {a:v}.2s"]
pub fn vrndm_f32(a: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frintm {r:d}, {a:d}"]
pub fn vrndm_f64(a: float64x1_t) -> float64x1_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "frintm {r:v}.8h, {a:v}.8h"]
pub fn vrndmq_f16(a: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frintm {r:v}.4s, {a:v}.4s"]
pub fn vrndmq_f32(a: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frintm {r:v}.2d, {a:v}.2d"]
pub fn vrndmq_f64(a: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "frintn {r:v}.4h, {a:v}.4h"]
pub fn vrndn_f16(a: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frintn {r:v}.2s, {a:v}.2s"]
pub fn vrndn_f32(a: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frintn {r:d}, {a:d}"]
pub fn vrndn_f64(a: float64x1_t) -> float64x1_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "frintn {r:v}.8h, {a:v}.8h"]
pub fn vrndnq_f16(a: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frintn {r:v}.4s, {a:v}.4s"]
pub fn vrndnq_f32(a: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frintn {r:v}.2d, {a:v}.2d"]
pub fn vrndnq_f64(a: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frintn {r:s}, {a:s}"]
pub fn vrndns_f32(a: f32) -> f32;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "frintp {r:v}.4h, {a:v}.4h"]
pub fn vrndp_f16(a: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frintp {r:v}.2s, {a:v}.2s"]
pub fn vrndp_f32(a: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frintp {r:d}, {a:d}"]
pub fn vrndp_f64(a: float64x1_t) -> float64x1_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "frintp {r:v}.8h, {a:v}.8h"]
pub fn vrndpq_f16(a: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frintp {r:v}.4s, {a:v}.4s"]
pub fn vrndpq_f32(a: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frintp {r:v}.2d, {a:v}.2d"]
pub fn vrndpq_f64(a: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "frintz {r:v}.8h, {a:v}.8h"]
pub fn vrndq_f16(a: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frintz {r:v}.4s, {a:v}.4s"]
pub fn vrndq_f32(a: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frintz {r:v}.2d, {a:v}.2d"]
pub fn vrndq_f64(a: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "frintx {r:v}.4h, {a:v}.4h"]
pub fn vrndx_f16(a: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frintx {r:v}.2s, {a:v}.2s"]
pub fn vrndx_f32(a: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frintx {r:d}, {a:d}"]
pub fn vrndx_f64(a: float64x1_t) -> float64x1_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "frintx {r:v}.8h, {a:v}.8h"]
pub fn vrndxq_f16(a: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frintx {r:v}.4s, {a:v}.4s"]
pub fn vrndxq_f32(a: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frintx {r:v}.2d, {a:v}.2d"]
pub fn vrndxq_f64(a: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srshl {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vrshl_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srshl {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vrshl_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srshl {r:d}, {a:d}, {b:d}"]
pub fn vrshl_s64(a: int64x1_t, b: int64x1_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srshl {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vrshl_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "urshl {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vrshl_u16(a: uint16x4_t, b: int16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "urshl {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vrshl_u32(a: uint32x2_t, b: int32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "urshl {r:d}, {a:d}, {b:d}"]
pub fn vrshl_u64(a: uint64x1_t, b: int64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "urshl {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vrshl_u8(a: uint8x8_t, b: int8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
pub fn vrshld_s64(a: i64, b: i64) -> i64 {
    let r0: i64;
    unsafe { asm!("fmov {v0:d}, {x0:x}", "fmov {v1:d}, {x1:x}", "srshl {v0:d}, {v0:d}, {v1:d}", "fmov {x0:x}, {v0:d}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vrshld_u64(a: u64, b: i64) -> u64 {
    let r0: u64;
    unsafe { asm!("fmov {v0:d}, {x0:x}", "fmov {v1:d}, {x1:x}", "urshl {v0:d}, {v0:d}, {v1:d}", "fmov {x0:x}, {v0:d}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srshl {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vrshlq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srshl {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vrshlq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srshl {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vrshlq_s64(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srshl {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vrshlq_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "urshl {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vrshlq_u16(a: uint16x8_t, b: int16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "urshl {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vrshlq_u32(a: uint32x4_t, b: int32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "urshl {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vrshlq_u64(a: uint64x2_t, b: int64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "urshl {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vrshlq_u8(a: uint8x16_t, b: int8x16_t) -> uint8x16_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srshr {r:v}.4h, {a:v}.4h, #{N:1..=16}"]
pub fn vrshr_n_s16<const N: i32>(a: int16x4_t) -> int16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srshr {r:v}.2s, {a:v}.2s, #{N:1..=32}"]
pub fn vrshr_n_s32<const N: i32>(a: int32x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srshr {r:d}, {a:d}, #{N:1..=64}"]
pub fn vrshr_n_s64<const N: i32>(a: int64x1_t) -> int64x1_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srshr {r:v}.8b, {a:v}.8b, #{N:1..=8}"]
pub fn vrshr_n_s8<const N: i32>(a: int8x8_t) -> int8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "urshr {r:v}.4h, {a:v}.4h, #{N:1..=16}"]
pub fn vrshr_n_u16<const N: i32>(a: uint16x4_t) -> uint16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "urshr {r:v}.2s, {a:v}.2s, #{N:1..=32}"]
pub fn vrshr_n_u32<const N: i32>(a: uint32x2_t) -> uint32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "urshr {r:d}, {a:d}, #{N:1..=64}"]
pub fn vrshr_n_u64<const N: i32>(a: uint64x1_t) -> uint64x1_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "urshr {r:v}.8b, {a:v}.8b, #{N:1..=8}"]
pub fn vrshr_n_u8<const N: i32>(a: uint8x8_t) -> uint8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vrshrd_n_s64<const N: i32>(a: i64) -> i64 {
    let r0: i64;
    unsafe { asm!("fmov {v0:d}, {x0:x}", "srshr {v0:d}, {v0:d}, #{n0}", "fmov {x0:x}, {v0:d}", x0 = inlateout(reg) a => r0, v0 = out(vreg) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vrshrd_n_u64<const N: i32>(a: u64) -> u64 {
    let r0: u64;
    unsafe { asm!("fmov {v0:d}, {x0:x}", "urshr {v0:d}, {v0:d}, #{n0}", "fmov {x0:x}, {v0:d}", x0 = inlateout(reg) a => r0, v0 = out(vreg) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rshrn2 {a:v}.16b, {b:v}.8h, #{N:1..=8}"]
pub fn vrshrn_high_n_s16<const N: i32>(a: int8x8_t, b: int16x8_t) -> int8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rshrn2 {a:v}.8h, {b:v}.4s, #{N:1..=16}"]
pub fn vrshrn_high_n_s32<const N: i32>(a: int16x4_t, b: int32x4_t) -> int16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rshrn2 {a:v}.4s, {b:v}.2d, #{N:1..=32}"]
pub fn vrshrn_high_n_s64<const N: i32>(a: int32x2_t, b: int64x2_t) -> int32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rshrn2 {a:v}.16b, {b:v}.8h, #{N:1..=8}"]
pub fn vrshrn_high_n_u16<const N: i32>(a: uint8x8_t, b: uint16x8_t) -> uint8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rshrn2 {a:v}.8h, {b:v}.4s, #{N:1..=16}"]
pub fn vrshrn_high_n_u32<const N: i32>(a: uint16x4_t, b: uint32x4_t) -> uint16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rshrn2 {a:v}.4s, {b:v}.2d, #{N:1..=32}"]
pub fn vrshrn_high_n_u64<const N: i32>(a: uint32x2_t, b: uint64x2_t) -> uint32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rshrn {r:v}.8b, {a:v}.8h, #{N:1..=8}"]
pub fn vrshrn_n_s16<const N: i32>(a: int16x8_t) -> int8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rshrn {r:v}.4h, {a:v}.4s, #{N:1..=16}"]
pub fn vrshrn_n_s32<const N: i32>(a: int32x4_t) -> int16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rshrn {r:v}.2s, {a:v}.2d, #{N:1..=32}"]
pub fn vrshrn_n_s64<const N: i32>(a: int64x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rshrn {r:v}.8b, {a:v}.8h, #{N:1..=8}"]
pub fn vrshrn_n_u16<const N: i32>(a: uint16x8_t) -> uint8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rshrn {r:v}.4h, {a:v}.4s, #{N:1..=16}"]
pub fn vrshrn_n_u32<const N: i32>(a: uint32x4_t) -> uint16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rshrn {r:v}.2s, {a:v}.2d, #{N:1..=32}"]
pub fn vrshrn_n_u64<const N: i32>(a: uint64x2_t) -> uint32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srshr {r:v}.8h, {a:v}.8h, #{N:1..=16}"]
pub fn vrshrq_n_s16<const N: i32>(a: int16x8_t) -> int16x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srshr {r:v}.4s, {a:v}.4s, #{N:1..=32}"]
pub fn vrshrq_n_s32<const N: i32>(a: int32x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srshr {r:v}.2d, {a:v}.2d, #{N:1..=64}"]
pub fn vrshrq_n_s64<const N: i32>(a: int64x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srshr {r:v}.16b, {a:v}.16b, #{N:1..=8}"]
pub fn vrshrq_n_s8<const N: i32>(a: int8x16_t) -> int8x16_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "urshr {r:v}.8h, {a:v}.8h, #{N:1..=16}"]
pub fn vrshrq_n_u16<const N: i32>(a: uint16x8_t) -> uint16x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "urshr {r:v}.4s, {a:v}.4s, #{N:1..=32}"]
pub fn vrshrq_n_u32<const N: i32>(a: uint32x4_t) -> uint32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "urshr {r:v}.2d, {a:v}.2d, #{N:1..=64}"]
pub fn vrshrq_n_u64<const N: i32>(a: uint64x2_t) -> uint64x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "urshr {r:v}.16b, {a:v}.16b, #{N:1..=8}"]
pub fn vrshrq_n_u8<const N: i32>(a: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "frsqrte {r:v}.4h, {a:v}.4h"]
pub fn vrsqrte_f16(a: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frsqrte {r:v}.2s, {a:v}.2s"]
pub fn vrsqrte_f32(a: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frsqrte {r:d}, {a:d}"]
pub fn vrsqrte_f64(a: float64x1_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ursqrte {r:v}.2s, {a:v}.2s"]
pub fn vrsqrte_u32(a: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frsqrte {r:d}, {a:d}"]
pub fn vrsqrted_f64(a: f64) -> f64;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "frsqrte {r:v}.8h, {a:v}.8h"]
pub fn vrsqrteq_f16(a: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frsqrte {r:v}.4s, {a:v}.4s"]
pub fn vrsqrteq_f32(a: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frsqrte {r:v}.2d, {a:v}.2d"]
pub fn vrsqrteq_f64(a: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ursqrte {r:v}.4s, {a:v}.4s"]
pub fn vrsqrteq_u32(a: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frsqrte {r:s}, {a:s}"]
pub fn vrsqrtes_f32(a: f32) -> f32;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "frsqrts {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vrsqrts_f16(a: float16x4_t, b: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frsqrts {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vrsqrts_f32(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frsqrts {r:d}, {a:d}, {b:d}"]
pub fn vrsqrts_f64(a: float64x1_t, b: float64x1_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frsqrts {r:d}, {a:d}, {b:d}"]
pub fn vrsqrtsd_f64(a: f64, b: f64) -> f64;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "frsqrts {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vrsqrtsq_f16(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frsqrts {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vrsqrtsq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frsqrts {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vrsqrtsq_f64(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "frsqrts {r:s}, {a:s}, {b:s}"]
pub fn vrsqrtss_f32(a: f32, b: f32) -> f32;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srsra {a:v}.4h, {b:v}.4h, #{N:1..=16}"]
pub fn vrsra_n_s16<const N: i32>(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srsra {a:v}.2s, {b:v}.2s, #{N:1..=32}"]
pub fn vrsra_n_s32<const N: i32>(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srsra {a:d}, {b:d}, #{N:1..=64}"]
pub fn vrsra_n_s64<const N: i32>(a: int64x1_t, b: int64x1_t) -> int64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srsra {a:v}.8b, {b:v}.8b, #{N:1..=8}"]
pub fn vrsra_n_s8<const N: i32>(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ursra {a:v}.4h, {b:v}.4h, #{N:1..=16}"]
pub fn vrsra_n_u16<const N: i32>(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ursra {a:v}.2s, {b:v}.2s, #{N:1..=32}"]
pub fn vrsra_n_u32<const N: i32>(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ursra {a:d}, {b:d}, #{N:1..=64}"]
pub fn vrsra_n_u64<const N: i32>(a: uint64x1_t, b: uint64x1_t) -> uint64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ursra {a:v}.8b, {b:v}.8b, #{N:1..=8}"]
pub fn vrsra_n_u8<const N: i32>(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub fn vrsrad_n_s64<const N: i32>(a: i64, b: i64) -> i64 {
    let r0: i64;
    unsafe { asm!("fmov {v0:d}, {x1:x}", "srshr {v0:d}, {v0:d}, #{n0}", "fmov {x8:x}, {v0:d}", "add {x0:x}, {x8:x}, {x0:x}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, x8 = out(reg) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub fn vrsrad_n_u64<const N: i32>(a: u64, b: u64) -> u64 {
    let r0: u64;
    unsafe { asm!("fmov {v0:d}, {x1:x}", "urshr {v0:d}, {v0:d}, #{n0}", "fmov {x8:x}, {v0:d}", "add {x0:x}, {x8:x}, {x0:x}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, x8 = out(reg) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srsra {a:v}.8h, {b:v}.8h, #{N:1..=16}"]
pub fn vrsraq_n_s16<const N: i32>(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srsra {a:v}.4s, {b:v}.4s, #{N:1..=32}"]
pub fn vrsraq_n_s32<const N: i32>(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srsra {a:v}.2d, {b:v}.2d, #{N:1..=64}"]
pub fn vrsraq_n_s64<const N: i32>(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "srsra {a:v}.16b, {b:v}.16b, #{N:1..=8}"]
pub fn vrsraq_n_s8<const N: i32>(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ursra {a:v}.8h, {b:v}.8h, #{N:1..=16}"]
pub fn vrsraq_n_u16<const N: i32>(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ursra {a:v}.4s, {b:v}.4s, #{N:1..=32}"]
pub fn vrsraq_n_u32<const N: i32>(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ursra {a:v}.2d, {b:v}.2d, #{N:1..=64}"]
pub fn vrsraq_n_u64<const N: i32>(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ursra {a:v}.16b, {b:v}.16b, #{N:1..=8}"]
pub fn vrsraq_n_u8<const N: i32>(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rsubhn2 {a:v}.16b, {b:v}.8h, {c:v}.8h"]
pub fn vrsubhn_high_s16(a: int8x8_t, b: int16x8_t, c: int16x8_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rsubhn2 {a:v}.8h, {b:v}.4s, {c:v}.4s"]
pub fn vrsubhn_high_s32(a: int16x4_t, b: int32x4_t, c: int32x4_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rsubhn2 {a:v}.4s, {b:v}.2d, {c:v}.2d"]
pub fn vrsubhn_high_s64(a: int32x2_t, b: int64x2_t, c: int64x2_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rsubhn2 {a:v}.16b, {b:v}.8h, {c:v}.8h"]
pub fn vrsubhn_high_u16(a: uint8x8_t, b: uint16x8_t, c: uint16x8_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rsubhn2 {a:v}.8h, {b:v}.4s, {c:v}.4s"]
pub fn vrsubhn_high_u32(a: uint16x4_t, b: uint32x4_t, c: uint32x4_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rsubhn2 {a:v}.4s, {b:v}.2d, {c:v}.2d"]
pub fn vrsubhn_high_u64(a: uint32x2_t, b: uint64x2_t, c: uint64x2_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rsubhn {r:v}.8b, {a:v}.8h, {b:v}.8h"]
pub fn vrsubhn_s16(a: int16x8_t, b: int16x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rsubhn {r:v}.4h, {a:v}.4s, {b:v}.4s"]
pub fn vrsubhn_s32(a: int32x4_t, b: int32x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rsubhn {r:v}.2s, {a:v}.2d, {b:v}.2d"]
pub fn vrsubhn_s64(a: int64x2_t, b: int64x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rsubhn {r:v}.8b, {a:v}.8h, {b:v}.8h"]
pub fn vrsubhn_u16(a: uint16x8_t, b: uint16x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rsubhn {r:v}.4h, {a:v}.4s, {b:v}.4s"]
pub fn vrsubhn_u32(a: uint32x4_t, b: uint32x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "rsubhn {r:v}.2s, {a:v}.2d, {b:v}.2d"]
pub fn vrsubhn_u64(a: uint64x2_t, b: uint64x2_t) -> uint32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub fn vset_lane_f32<const LANE: i32>(a: f32, b: float32x2_t) -> float32x2_t {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    let r0: float32x2_t;
    unsafe { asm!("mov v1.s[{n0}], v0.s[0]", "fmov d0, d1", in("v0") a, lateout("v0") r0, inlateout("v1") b => _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {a:d} // {LANE:0..=0}"]
pub fn vset_lane_f64<const LANE: i32>(a: f64, b: float64x1_t) -> float64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {b:v}.h[{LANE:0..=3}], {a:w}"]
pub fn vset_lane_p16<const LANE: i32>(a: u16, b: poly16x4_t) -> poly16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,aes")]
#[rustc_intrinsic = "fmov {r:d}, {a:x} // {LANE:0..=0}"]
pub fn vset_lane_p64<const LANE: i32>(a: u64, b: poly64x1_t) -> poly64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {b:v}.b[{LANE:0..=7}], {a:w}"]
pub fn vset_lane_p8<const LANE: i32>(a: u8, b: poly8x8_t) -> poly8x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {b:v}.h[{LANE:0..=3}], {a:w}"]
pub fn vset_lane_s16<const LANE: i32>(a: i16, b: int16x4_t) -> int16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {b:v}.s[{LANE:0..=1}], {a:w}"]
pub fn vset_lane_s32<const LANE: i32>(a: i32, b: int32x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {a:x} // {LANE:0..=0}"]
pub fn vset_lane_s64<const LANE: i32>(a: i64, b: int64x1_t) -> int64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {b:v}.b[{LANE:0..=7}], {a:w}"]
pub fn vset_lane_s8<const LANE: i32>(a: i8, b: int8x8_t) -> int8x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {b:v}.h[{LANE:0..=3}], {a:w}"]
pub fn vset_lane_u16<const LANE: i32>(a: u16, b: uint16x4_t) -> uint16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {b:v}.s[{LANE:0..=1}], {a:w}"]
pub fn vset_lane_u32<const LANE: i32>(a: u32, b: uint32x2_t) -> uint32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fmov {r:d}, {a:x} // {LANE:0..=0}"]
pub fn vset_lane_u64<const LANE: i32>(a: u64, b: uint64x1_t) -> uint64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {b:v}.b[{LANE:0..=7}], {a:w}"]
pub fn vset_lane_u8<const LANE: i32>(a: u8, b: uint8x8_t) -> uint8x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub fn vsetq_lane_f32<const LANE: i32>(a: f32, b: float32x4_t) -> float32x4_t {
    let r0: float32x4_t;
    unsafe { asm!("mov v1.s[{n0}], v0.s[0]", "mov v0.16b, v1.16b", in("v0") a, lateout("v0") r0, inlateout("v1") b => _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub fn vsetq_lane_f64<const LANE: i32>(a: f64, b: float64x2_t) -> float64x2_t {
    let r0: float64x2_t;
    unsafe { asm!("mov v1.d[{n0}], v0.d[0]", "mov v0.16b, v1.16b", in("v0") a, lateout("v0") r0, inlateout("v1") b => _, n0 = const LANE, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {b:v}.h[{LANE:0..=7}], {a:w}"]
pub fn vsetq_lane_p16<const LANE: i32>(a: u16, b: poly16x8_t) -> poly16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,aes")]
#[rustc_intrinsic = "mov {b:v}.d[{LANE:0..=1}], {a:x}"]
pub fn vsetq_lane_p64<const LANE: i32>(a: u64, b: poly64x2_t) -> poly64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {b:v}.b[{LANE:0..=15}], {a:w}"]
pub fn vsetq_lane_p8<const LANE: i32>(a: u8, b: poly8x16_t) -> poly8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {b:v}.h[{LANE:0..=7}], {a:w}"]
pub fn vsetq_lane_s16<const LANE: i32>(a: i16, b: int16x8_t) -> int16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {b:v}.s[{LANE:0..=3}], {a:w}"]
pub fn vsetq_lane_s32<const LANE: i32>(a: i32, b: int32x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {b:v}.d[{LANE:0..=1}], {a:x}"]
pub fn vsetq_lane_s64<const LANE: i32>(a: i64, b: int64x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {b:v}.b[{LANE:0..=15}], {a:w}"]
pub fn vsetq_lane_s8<const LANE: i32>(a: i8, b: int8x16_t) -> int8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {b:v}.h[{LANE:0..=7}], {a:w}"]
pub fn vsetq_lane_u16<const LANE: i32>(a: u16, b: uint16x8_t) -> uint16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {b:v}.s[{LANE:0..=3}], {a:w}"]
pub fn vsetq_lane_u32<const LANE: i32>(a: u32, b: uint32x4_t) -> uint32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {b:v}.d[{LANE:0..=1}], {a:x}"]
pub fn vsetq_lane_u64<const LANE: i32>(a: u64, b: uint64x2_t) -> uint64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "mov {b:v}.b[{LANE:0..=15}], {a:w}"]
pub fn vsetq_lane_u8<const LANE: i32>(a: u8, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "sha2")]
pub fn vsha1cq_u32(hash_abcd: uint32x4_t, hash_e: u32, wk: uint32x4_t) -> uint32x4_t {
    let r0: uint32x4_t;
    unsafe { asm!("fmov {v2:s}, {x0:w}", "sha1c {v0:q}, {v2:s}, {v1:v}.4s", v0 = inlateout(vreg) hash_abcd => r0, x0 = inlateout(reg) hash_e => _, v1 = inlateout(vreg) wk => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "sha2")]
pub fn vsha1h_u32(hash_e: u32) -> u32 {
    let r0: u32;
    unsafe { asm!("fmov {v0:s}, {x0:w}", "sha1h {v0:s}, {v0:s}", "fmov {x0:w}, {v0:s}", x0 = inlateout(reg) hash_e => r0, v0 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "sha2")]
pub fn vsha1mq_u32(hash_abcd: uint32x4_t, hash_e: u32, wk: uint32x4_t) -> uint32x4_t {
    let r0: uint32x4_t;
    unsafe { asm!("fmov {v2:s}, {x0:w}", "sha1m {v0:q}, {v2:s}, {v1:v}.4s", v0 = inlateout(vreg) hash_abcd => r0, x0 = inlateout(reg) hash_e => _, v1 = inlateout(vreg) wk => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "sha2")]
pub fn vsha1pq_u32(hash_abcd: uint32x4_t, hash_e: u32, wk: uint32x4_t) -> uint32x4_t {
    let r0: uint32x4_t;
    unsafe { asm!("fmov {v2:s}, {x0:w}", "sha1p {v0:q}, {v2:s}, {v1:v}.4s", v0 = inlateout(vreg) hash_abcd => r0, x0 = inlateout(reg) hash_e => _, v1 = inlateout(vreg) wk => _, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "sha2")]
#[rustc_intrinsic = "sha1su0 {w0_3:v}.4s, {w4_7:v}.4s, {w8_11:v}.4s"]
pub fn vsha1su0q_u32(w0_3: uint32x4_t, w4_7: uint32x4_t, w8_11: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "sha2")]
#[rustc_intrinsic = "sha1su1 {tw0_3:v}.4s, {w12_15:v}.4s"]
pub fn vsha1su1q_u32(tw0_3: uint32x4_t, w12_15: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "sha2")]
#[rustc_intrinsic = "sha256h2 {hash_abcd:q}, {hash_efgh:q}, {wk:v}.4s"]
pub fn vsha256h2q_u32(hash_abcd: uint32x4_t, hash_efgh: uint32x4_t, wk: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "sha2")]
#[rustc_intrinsic = "sha256h {hash_abcd:q}, {hash_efgh:q}, {wk:v}.4s"]
pub fn vsha256hq_u32(hash_abcd: uint32x4_t, hash_efgh: uint32x4_t, wk: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "sha2")]
#[rustc_intrinsic = "sha256su0 {w0_3:v}.4s, {w4_7:v}.4s"]
pub fn vsha256su0q_u32(w0_3: uint32x4_t, w4_7: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "sha2")]
#[rustc_intrinsic = "sha256su1 {tw0_3:v}.4s, {w8_11:v}.4s, {w12_15:v}.4s"]
pub fn vsha256su1q_u32(tw0_3: uint32x4_t, w8_11: uint32x4_t, w12_15: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon,sha3")]
#[rustc_intrinsic = "sha512h2 {a:q}, {b:q}, {c:v}.2d"]
pub fn vsha512h2q_u64(a: uint64x2_t, b: uint64x2_t, c: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon,sha3")]
#[rustc_intrinsic = "sha512h {a:q}, {b:q}, {c:v}.2d"]
pub fn vsha512hq_u64(a: uint64x2_t, b: uint64x2_t, c: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon,sha3")]
#[rustc_intrinsic = "sha512su0 {a:v}.2d, {b:v}.2d"]
pub fn vsha512su0q_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon,sha3")]
#[rustc_intrinsic = "sha512su1 {a:v}.2d, {b:v}.2d, {c:v}.2d"]
pub fn vsha512su1q_u64(a: uint64x2_t, b: uint64x2_t, c: uint64x2_t) -> uint64x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shl {r:v}.4h, {a:v}.4h, #{N:0..=15}"]
pub fn vshl_n_s16<const N: i32>(a: int16x4_t) -> int16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shl {r:v}.2s, {a:v}.2s, #{N:0..=31}"]
pub fn vshl_n_s32<const N: i32>(a: int32x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shl {r:d}, {a:d}, #{N:0..=63}"]
pub fn vshl_n_s64<const N: i32>(a: int64x1_t) -> int64x1_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shl {r:v}.8b, {a:v}.8b, #{N:0..=7}"]
pub fn vshl_n_s8<const N: i32>(a: int8x8_t) -> int8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shl {r:v}.4h, {a:v}.4h, #{N:0..=15}"]
pub fn vshl_n_u16<const N: i32>(a: uint16x4_t) -> uint16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shl {r:v}.2s, {a:v}.2s, #{N:0..=31}"]
pub fn vshl_n_u32<const N: i32>(a: uint32x2_t) -> uint32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shl {r:d}, {a:d}, #{N:0..=63}"]
pub fn vshl_n_u64<const N: i32>(a: uint64x1_t) -> uint64x1_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shl {r:v}.8b, {a:v}.8b, #{N:0..=7}"]
pub fn vshl_n_u8<const N: i32>(a: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sshl {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vshl_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sshl {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vshl_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sshl {r:d}, {a:d}, {b:d}"]
pub fn vshl_s64(a: int64x1_t, b: int64x1_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sshl {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vshl_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ushl {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vshl_u16(a: uint16x4_t, b: int16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ushl {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vshl_u32(a: uint32x2_t, b: int32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ushl {r:d}, {a:d}, {b:d}"]
pub fn vshl_u64(a: uint64x1_t, b: int64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ushl {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vshl_u8(a: uint8x8_t, b: int8x8_t) -> uint8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "lsl {r:x}, {a:x}, #{N:0..=63}"]
pub fn vshld_n_s64<const N: i32>(a: i64) -> i64;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "lsl {r:x}, {a:x}, #{N:0..=63}"]
pub fn vshld_n_u64<const N: i32>(a: u64) -> u64;

#[target_feature(enable = "neon")]
pub fn vshld_s64(a: i64, b: i64) -> i64 {
    let r0: i64;
    unsafe { asm!("fmov {v0:d}, {x1:x}", "fmov {v1:d}, {x0:x}", "sshl {v0:d}, {v1:d}, {v0:d}", "fmov {x0:x}, {v0:d}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vshld_u64(a: u64, b: i64) -> u64 {
    let r0: u64;
    unsafe { asm!("fmov {v0:d}, {x1:x}", "fmov {v1:d}, {x0:x}", "ushl {v0:d}, {v1:d}, {v0:d}", "fmov {x0:x}, {v0:d}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vshll_high_n_s16<const N: i32>(a: int16x8_t) -> int32x4_t {
    let r;
    if N == 16 {
        unsafe { asm!("shll2 {r:v}.4s, {a:v}.8h, #16", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    } else {
        unsafe { asm!("sshll2 {r:v}.4s, {a:v}.8h, #{n}", r = lateout(vreg) r, a = in(vreg) a, n = const N & 15, options(pure, nomem, nostack, preserves_flags)) };
    }
    r
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vshll_high_n_s32<const N: i32>(a: int32x4_t) -> int64x2_t {
    let r;
    if N == 32 {
        unsafe { asm!("shll2 {r:v}.2d, {a:v}.4s, #32", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    } else {
        unsafe { asm!("sshll2 {r:v}.2d, {a:v}.4s, #{n}", r = lateout(vreg) r, a = in(vreg) a, n = const N & 31, options(pure, nomem, nostack, preserves_flags)) };
    }
    r
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vshll_high_n_s8<const N: i32>(a: int8x16_t) -> int16x8_t {
    let r;
    if N == 8 {
        unsafe { asm!("shll2 {r:v}.8h, {a:v}.16b, #8", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    } else {
        unsafe { asm!("sshll2 {r:v}.8h, {a:v}.16b, #{n}", r = lateout(vreg) r, a = in(vreg) a, n = const N & 7, options(pure, nomem, nostack, preserves_flags)) };
    }
    r
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vshll_high_n_u16<const N: i32>(a: uint16x8_t) -> uint32x4_t {
    let r;
    if N == 16 {
        unsafe { asm!("shll2 {r:v}.4s, {a:v}.8h, #16", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    } else {
        unsafe { asm!("ushll2 {r:v}.4s, {a:v}.8h, #{n}", r = lateout(vreg) r, a = in(vreg) a, n = const N & 15, options(pure, nomem, nostack, preserves_flags)) };
    }
    r
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vshll_high_n_u32<const N: i32>(a: uint32x4_t) -> uint64x2_t {
    let r;
    if N == 32 {
        unsafe { asm!("shll2 {r:v}.2d, {a:v}.4s, #32", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    } else {
        unsafe { asm!("ushll2 {r:v}.2d, {a:v}.4s, #{n}", r = lateout(vreg) r, a = in(vreg) a, n = const N & 31, options(pure, nomem, nostack, preserves_flags)) };
    }
    r
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vshll_high_n_u8<const N: i32>(a: uint8x16_t) -> uint16x8_t {
    let r;
    if N == 8 {
        unsafe { asm!("shll2 {r:v}.8h, {a:v}.16b, #8", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    } else {
        unsafe { asm!("ushll2 {r:v}.8h, {a:v}.16b, #{n}", r = lateout(vreg) r, a = in(vreg) a, n = const N & 7, options(pure, nomem, nostack, preserves_flags)) };
    }
    r
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vshll_n_s16<const N: i32>(a: int16x4_t) -> int32x4_t {
    let r;
    if N == 16 {
        unsafe { asm!("shll {r:v}.4s, {a:v}.4h, #16", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    } else {
        unsafe { asm!("sshll {r:v}.4s, {a:v}.4h, #{n}", r = lateout(vreg) r, a = in(vreg) a, n = const N & 15, options(pure, nomem, nostack, preserves_flags)) };
    }
    r
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vshll_n_s32<const N: i32>(a: int32x2_t) -> int64x2_t {
    let r;
    if N == 32 {
        unsafe { asm!("shll {r:v}.2d, {a:v}.2s, #32", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    } else {
        unsafe { asm!("sshll {r:v}.2d, {a:v}.2s, #{n}", r = lateout(vreg) r, a = in(vreg) a, n = const N & 31, options(pure, nomem, nostack, preserves_flags)) };
    }
    r
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vshll_n_s8<const N: i32>(a: int8x8_t) -> int16x8_t {
    let r;
    if N == 8 {
        unsafe { asm!("shll {r:v}.8h, {a:v}.8b, #8", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    } else {
        unsafe { asm!("sshll {r:v}.8h, {a:v}.8b, #{n}", r = lateout(vreg) r, a = in(vreg) a, n = const N & 7, options(pure, nomem, nostack, preserves_flags)) };
    }
    r
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vshll_n_u16<const N: i32>(a: uint16x4_t) -> uint32x4_t {
    let r;
    if N == 16 {
        unsafe { asm!("shll {r:v}.4s, {a:v}.4h, #16", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    } else {
        unsafe { asm!("ushll {r:v}.4s, {a:v}.4h, #{n}", r = lateout(vreg) r, a = in(vreg) a, n = const N & 15, options(pure, nomem, nostack, preserves_flags)) };
    }
    r
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vshll_n_u32<const N: i32>(a: uint32x2_t) -> uint64x2_t {
    let r;
    if N == 32 {
        unsafe { asm!("shll {r:v}.2d, {a:v}.2s, #32", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    } else {
        unsafe { asm!("ushll {r:v}.2d, {a:v}.2s, #{n}", r = lateout(vreg) r, a = in(vreg) a, n = const N & 31, options(pure, nomem, nostack, preserves_flags)) };
    }
    r
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vshll_n_u8<const N: i32>(a: uint8x8_t) -> uint16x8_t {
    let r;
    if N == 8 {
        unsafe { asm!("shll {r:v}.8h, {a:v}.8b, #8", r = lateout(vreg) r, a = in(vreg) a, options(pure, nomem, nostack, preserves_flags)) };
    } else {
        unsafe { asm!("ushll {r:v}.8h, {a:v}.8b, #{n}", r = lateout(vreg) r, a = in(vreg) a, n = const N & 7, options(pure, nomem, nostack, preserves_flags)) };
    }
    r
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shl {r:v}.8h, {a:v}.8h, #{N:0..=15}"]
pub fn vshlq_n_s16<const N: i32>(a: int16x8_t) -> int16x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shl {r:v}.4s, {a:v}.4s, #{N:0..=31}"]
pub fn vshlq_n_s32<const N: i32>(a: int32x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shl {r:v}.2d, {a:v}.2d, #{N:0..=63}"]
pub fn vshlq_n_s64<const N: i32>(a: int64x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shl {r:v}.16b, {a:v}.16b, #{N:0..=7}"]
pub fn vshlq_n_s8<const N: i32>(a: int8x16_t) -> int8x16_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shl {r:v}.8h, {a:v}.8h, #{N:0..=15}"]
pub fn vshlq_n_u16<const N: i32>(a: uint16x8_t) -> uint16x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shl {r:v}.4s, {a:v}.4s, #{N:0..=31}"]
pub fn vshlq_n_u32<const N: i32>(a: uint32x4_t) -> uint32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shl {r:v}.2d, {a:v}.2d, #{N:0..=63}"]
pub fn vshlq_n_u64<const N: i32>(a: uint64x2_t) -> uint64x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shl {r:v}.16b, {a:v}.16b, #{N:0..=7}"]
pub fn vshlq_n_u8<const N: i32>(a: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sshl {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vshlq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sshl {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vshlq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sshl {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vshlq_s64(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sshl {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vshlq_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ushl {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vshlq_u16(a: uint16x8_t, b: int16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ushl {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vshlq_u32(a: uint32x4_t, b: int32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ushl {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vshlq_u64(a: uint64x2_t, b: int64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ushl {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vshlq_u8(a: uint8x16_t, b: int8x16_t) -> uint8x16_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sshr {r:v}.4h, {a:v}.4h, #{N:1..=16}"]
pub fn vshr_n_s16<const N: i32>(a: int16x4_t) -> int16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sshr {r:v}.2s, {a:v}.2s, #{N:1..=32}"]
pub fn vshr_n_s32<const N: i32>(a: int32x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sshr {r:d}, {a:d}, #{N:1..=64}"]
pub fn vshr_n_s64<const N: i32>(a: int64x1_t) -> int64x1_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sshr {r:v}.8b, {a:v}.8b, #{N:1..=8}"]
pub fn vshr_n_s8<const N: i32>(a: int8x8_t) -> int8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ushr {r:v}.4h, {a:v}.4h, #{N:1..=16}"]
pub fn vshr_n_u16<const N: i32>(a: uint16x4_t) -> uint16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ushr {r:v}.2s, {a:v}.2s, #{N:1..=32}"]
pub fn vshr_n_u32<const N: i32>(a: uint32x2_t) -> uint32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ushr {r:d}, {a:d}, #{N:1..=64}"]
pub fn vshr_n_u64<const N: i32>(a: uint64x1_t) -> uint64x1_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ushr {r:v}.8b, {a:v}.8b, #{N:1..=8}"]
pub fn vshr_n_u8<const N: i32>(a: uint8x8_t) -> uint8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vshrd_n_s64<const N: i32>(a: i64) -> i64 {
    const { assert!(N >= 1 && N <= 64, "N must be in 1..=64") };
    a >> if N == 64 { 63 } else { N }
}

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
pub fn vshrd_n_u64<const N: i32>(a: u64) -> u64 {
    const { assert!(N >= 1 && N <= 64, "N must be in 1..=64") };
    if N == 64 { 0 } else { a >> N }
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shrn2 {a:v}.16b, {b:v}.8h, #{N:1..=8}"]
pub fn vshrn_high_n_s16<const N: i32>(a: int8x8_t, b: int16x8_t) -> int8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shrn2 {a:v}.8h, {b:v}.4s, #{N:1..=16}"]
pub fn vshrn_high_n_s32<const N: i32>(a: int16x4_t, b: int32x4_t) -> int16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shrn2 {a:v}.4s, {b:v}.2d, #{N:1..=32}"]
pub fn vshrn_high_n_s64<const N: i32>(a: int32x2_t, b: int64x2_t) -> int32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shrn2 {a:v}.16b, {b:v}.8h, #{N:1..=8}"]
pub fn vshrn_high_n_u16<const N: i32>(a: uint8x8_t, b: uint16x8_t) -> uint8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shrn2 {a:v}.8h, {b:v}.4s, #{N:1..=16}"]
pub fn vshrn_high_n_u32<const N: i32>(a: uint16x4_t, b: uint32x4_t) -> uint16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shrn2 {a:v}.4s, {b:v}.2d, #{N:1..=32}"]
pub fn vshrn_high_n_u64<const N: i32>(a: uint32x2_t, b: uint64x2_t) -> uint32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shrn {r:v}.8b, {a:v}.8h, #{N:1..=8}"]
pub fn vshrn_n_s16<const N: i32>(a: int16x8_t) -> int8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shrn {r:v}.4h, {a:v}.4s, #{N:1..=16}"]
pub fn vshrn_n_s32<const N: i32>(a: int32x4_t) -> int16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shrn {r:v}.2s, {a:v}.2d, #{N:1..=32}"]
pub fn vshrn_n_s64<const N: i32>(a: int64x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shrn {r:v}.8b, {a:v}.8h, #{N:1..=8}"]
pub fn vshrn_n_u16<const N: i32>(a: uint16x8_t) -> uint8x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shrn {r:v}.4h, {a:v}.4s, #{N:1..=16}"]
pub fn vshrn_n_u32<const N: i32>(a: uint32x4_t) -> uint16x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "shrn {r:v}.2s, {a:v}.2d, #{N:1..=32}"]
pub fn vshrn_n_u64<const N: i32>(a: uint64x2_t) -> uint32x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sshr {r:v}.8h, {a:v}.8h, #{N:1..=16}"]
pub fn vshrq_n_s16<const N: i32>(a: int16x8_t) -> int16x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sshr {r:v}.4s, {a:v}.4s, #{N:1..=32}"]
pub fn vshrq_n_s32<const N: i32>(a: int32x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sshr {r:v}.2d, {a:v}.2d, #{N:1..=64}"]
pub fn vshrq_n_s64<const N: i32>(a: int64x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sshr {r:v}.16b, {a:v}.16b, #{N:1..=8}"]
pub fn vshrq_n_s8<const N: i32>(a: int8x16_t) -> int8x16_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ushr {r:v}.8h, {a:v}.8h, #{N:1..=16}"]
pub fn vshrq_n_u16<const N: i32>(a: uint16x8_t) -> uint16x8_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ushr {r:v}.4s, {a:v}.4s, #{N:1..=32}"]
pub fn vshrq_n_u32<const N: i32>(a: uint32x4_t) -> uint32x4_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ushr {r:v}.2d, {a:v}.2d, #{N:1..=64}"]
pub fn vshrq_n_u64<const N: i32>(a: uint64x2_t) -> uint64x2_t;

#[rustc_legacy_const_generics(1)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ushr {r:v}.16b, {a:v}.16b, #{N:1..=8}"]
pub fn vshrq_n_u8<const N: i32>(a: uint8x16_t) -> uint8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sli {a:v}.4h, {b:v}.4h, #{N:0..=15}"]
pub fn vsli_n_p16<const N: i32>(a: poly16x4_t, b: poly16x4_t) -> poly16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,aes")]
#[rustc_intrinsic = "sli {a:d}, {b:d}, #{N:0..=63}"]
pub fn vsli_n_p64<const N: i32>(a: poly64x1_t, b: poly64x1_t) -> poly64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sli {a:v}.8b, {b:v}.8b, #{N:0..=7}"]
pub fn vsli_n_p8<const N: i32>(a: poly8x8_t, b: poly8x8_t) -> poly8x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sli {a:v}.4h, {b:v}.4h, #{N:0..=15}"]
pub fn vsli_n_s16<const N: i32>(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sli {a:v}.2s, {b:v}.2s, #{N:0..=31}"]
pub fn vsli_n_s32<const N: i32>(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sli {a:d}, {b:d}, #{N:0..=63}"]
pub fn vsli_n_s64<const N: i32>(a: int64x1_t, b: int64x1_t) -> int64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sli {a:v}.8b, {b:v}.8b, #{N:0..=7}"]
pub fn vsli_n_s8<const N: i32>(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sli {a:v}.4h, {b:v}.4h, #{N:0..=15}"]
pub fn vsli_n_u16<const N: i32>(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sli {a:v}.2s, {b:v}.2s, #{N:0..=31}"]
pub fn vsli_n_u32<const N: i32>(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sli {a:d}, {b:d}, #{N:0..=63}"]
pub fn vsli_n_u64<const N: i32>(a: uint64x1_t, b: uint64x1_t) -> uint64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sli {a:v}.8b, {b:v}.8b, #{N:0..=7}"]
pub fn vsli_n_u8<const N: i32>(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub fn vslid_n_s64<const N: i32>(a: i64, b: i64) -> i64 {
    let r0: i64;
    unsafe { asm!("fmov {v0:d}, {x1:x}", "fmov {v1:d}, {x0:x}", "sli {v1:d}, {v0:d}, #{n0}", "fmov {x0:x}, {v1:d}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub fn vslid_n_u64<const N: i32>(a: u64, b: u64) -> u64 {
    let r0: u64;
    unsafe { asm!("fmov {v0:d}, {x1:x}", "fmov {v1:d}, {x0:x}", "sli {v1:d}, {v0:d}, #{n0}", "fmov {x0:x}, {v1:d}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, n0 = const N, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sli {a:v}.8h, {b:v}.8h, #{N:0..=15}"]
pub fn vsliq_n_p16<const N: i32>(a: poly16x8_t, b: poly16x8_t) -> poly16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,aes")]
#[rustc_intrinsic = "sli {a:v}.2d, {b:v}.2d, #{N:0..=63}"]
pub fn vsliq_n_p64<const N: i32>(a: poly64x2_t, b: poly64x2_t) -> poly64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sli {a:v}.16b, {b:v}.16b, #{N:0..=7}"]
pub fn vsliq_n_p8<const N: i32>(a: poly8x16_t, b: poly8x16_t) -> poly8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sli {a:v}.8h, {b:v}.8h, #{N:0..=15}"]
pub fn vsliq_n_s16<const N: i32>(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sli {a:v}.4s, {b:v}.4s, #{N:0..=31}"]
pub fn vsliq_n_s32<const N: i32>(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sli {a:v}.2d, {b:v}.2d, #{N:0..=63}"]
pub fn vsliq_n_s64<const N: i32>(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sli {a:v}.16b, {b:v}.16b, #{N:0..=7}"]
pub fn vsliq_n_s8<const N: i32>(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sli {a:v}.8h, {b:v}.8h, #{N:0..=15}"]
pub fn vsliq_n_u16<const N: i32>(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sli {a:v}.4s, {b:v}.4s, #{N:0..=31}"]
pub fn vsliq_n_u32<const N: i32>(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sli {a:v}.2d, {b:v}.2d, #{N:0..=63}"]
pub fn vsliq_n_u64<const N: i32>(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sli {a:v}.16b, {b:v}.16b, #{N:0..=7}"]
pub fn vsliq_n_u8<const N: i32>(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usqadd {a:v}.4h, {b:v}.4h"]
pub fn vsqadd_u16(a: uint16x4_t, b: int16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usqadd {a:v}.2s, {b:v}.2s"]
pub fn vsqadd_u32(a: uint32x2_t, b: int32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usqadd {a:d}, {b:d}"]
pub fn vsqadd_u64(a: uint64x1_t, b: int64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usqadd {a:v}.8b, {b:v}.8b"]
pub fn vsqadd_u8(a: uint8x8_t, b: int8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
pub fn vsqaddb_u8(a: u8, b: i8) -> u8 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.8b, {x0:w}", "dup {v1:v}.8b, {x1:w}", "usqadd {v0:v}.8b, {v1:v}.8b", "umov {x0:w}, {v0:v}.b[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u8
}

#[target_feature(enable = "neon")]
pub fn vsqaddd_u64(a: u64, b: i64) -> u64 {
    let r0: u64;
    unsafe { asm!("fmov {v0:d}, {x1:x}", "fmov {v1:d}, {x0:x}", "usqadd {v1:d}, {v0:d}", "fmov {x0:x}, {v1:d}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vsqaddh_u16(a: u16, b: i16) -> u16 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.4h, {x0:w}", "dup {v1:v}.4h, {x1:w}", "usqadd {v0:v}.4h, {v1:v}.4h", "umov {x0:w}, {v0:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = out(vreg_low16) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as u16
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usqadd {a:v}.8h, {b:v}.8h"]
pub fn vsqaddq_u16(a: uint16x8_t, b: int16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usqadd {a:v}.4s, {b:v}.4s"]
pub fn vsqaddq_u32(a: uint32x4_t, b: int32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usqadd {a:v}.2d, {b:v}.2d"]
pub fn vsqaddq_u64(a: uint64x2_t, b: int64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usqadd {a:v}.16b, {b:v}.16b"]
pub fn vsqaddq_u8(a: uint8x16_t, b: int8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
pub fn vsqadds_u32(a: u32, b: i32) -> u32 {
    let r0: u32;
    unsafe { asm!("fmov {v0:s}, {x1:w}", "fmov {v1:s}, {x0:w}", "usqadd {v1:s}, {v0:s}", "fmov {x0:w}, {v1:s}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fsqrt {r:v}.4h, {a:v}.4h"]
pub fn vsqrt_f16(a: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fsqrt {r:v}.2s, {a:v}.2s"]
pub fn vsqrt_f32(a: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fsqrt {r:d}, {a:d}"]
pub fn vsqrt_f64(a: float64x1_t) -> float64x1_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fsqrt {r:v}.8h, {a:v}.8h"]
pub fn vsqrtq_f16(a: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fsqrt {r:v}.4s, {a:v}.4s"]
pub fn vsqrtq_f32(a: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fsqrt {r:v}.2d, {a:v}.2d"]
pub fn vsqrtq_f64(a: float64x2_t) -> float64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ssra {a:v}.4h, {b:v}.4h, #{N:1..=16}"]
pub fn vsra_n_s16<const N: i32>(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ssra {a:v}.2s, {b:v}.2s, #{N:1..=32}"]
pub fn vsra_n_s32<const N: i32>(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ssra {a:d}, {b:d}, #{N:1..=64}"]
pub fn vsra_n_s64<const N: i32>(a: int64x1_t, b: int64x1_t) -> int64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ssra {a:v}.8b, {b:v}.8b, #{N:1..=8}"]
pub fn vsra_n_s8<const N: i32>(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usra {a:v}.4h, {b:v}.4h, #{N:1..=16}"]
pub fn vsra_n_u16<const N: i32>(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usra {a:v}.2s, {b:v}.2s, #{N:1..=32}"]
pub fn vsra_n_u32<const N: i32>(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usra {a:d}, {b:d}, #{N:1..=64}"]
pub fn vsra_n_u64<const N: i32>(a: uint64x1_t, b: uint64x1_t) -> uint64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usra {a:v}.8b, {b:v}.8b, #{N:1..=8}"]
pub fn vsra_n_u8<const N: i32>(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub fn vsrad_n_s64<const N: i32>(a: i64, b: i64) -> i64 {
    const { assert!(N >= 1 && N <= 64, "N must be in 1..=64") };
    a.wrapping_add(vshrd_n_s64::<N>(b))
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub fn vsrad_n_u64<const N: i32>(a: u64, b: u64) -> u64 {
    const { assert!(N >= 1 && N <= 64, "N must be in 1..=64") };
    a.wrapping_add(vshrd_n_u64::<N>(b))
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ssra {a:v}.8h, {b:v}.8h, #{N:1..=16}"]
pub fn vsraq_n_s16<const N: i32>(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ssra {a:v}.4s, {b:v}.4s, #{N:1..=32}"]
pub fn vsraq_n_s32<const N: i32>(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ssra {a:v}.2d, {b:v}.2d, #{N:1..=64}"]
pub fn vsraq_n_s64<const N: i32>(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ssra {a:v}.16b, {b:v}.16b, #{N:1..=8}"]
pub fn vsraq_n_s8<const N: i32>(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usra {a:v}.8h, {b:v}.8h, #{N:1..=16}"]
pub fn vsraq_n_u16<const N: i32>(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usra {a:v}.4s, {b:v}.4s, #{N:1..=32}"]
pub fn vsraq_n_u32<const N: i32>(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usra {a:v}.2d, {b:v}.2d, #{N:1..=64}"]
pub fn vsraq_n_u64<const N: i32>(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usra {a:v}.16b, {b:v}.16b, #{N:1..=8}"]
pub fn vsraq_n_u8<const N: i32>(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sri {a:v}.4h, {b:v}.4h, #{N:1..=16}"]
pub fn vsri_n_p16<const N: i32>(a: poly16x4_t, b: poly16x4_t) -> poly16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,aes")]
#[rustc_intrinsic = "sri {a:d}, {b:d}, #{N:1..=64}"]
pub fn vsri_n_p64<const N: i32>(a: poly64x1_t, b: poly64x1_t) -> poly64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sri {a:v}.8b, {b:v}.8b, #{N:1..=8}"]
pub fn vsri_n_p8<const N: i32>(a: poly8x8_t, b: poly8x8_t) -> poly8x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sri {a:v}.4h, {b:v}.4h, #{N:1..=16}"]
pub fn vsri_n_s16<const N: i32>(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sri {a:v}.2s, {b:v}.2s, #{N:1..=32}"]
pub fn vsri_n_s32<const N: i32>(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sri {a:d}, {b:d}, #{N:1..=64}"]
pub fn vsri_n_s64<const N: i32>(a: int64x1_t, b: int64x1_t) -> int64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sri {a:v}.8b, {b:v}.8b, #{N:1..=8}"]
pub fn vsri_n_s8<const N: i32>(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sri {a:v}.4h, {b:v}.4h, #{N:1..=16}"]
pub fn vsri_n_u16<const N: i32>(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sri {a:v}.2s, {b:v}.2s, #{N:1..=32}"]
pub fn vsri_n_u32<const N: i32>(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sri {a:d}, {b:d}, #{N:1..=64}"]
pub fn vsri_n_u64<const N: i32>(a: uint64x1_t, b: uint64x1_t) -> uint64x1_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sri {a:v}.8b, {b:v}.8b, #{N:1..=8}"]
pub fn vsri_n_u8<const N: i32>(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub fn vsrid_n_s64<const N: i32>(a: i64, b: i64) -> i64 {
    const { assert!(N >= 1 && N <= 64, "N must be in 1..=64") };
    unsafe { transmute(vsri_n_s64::<N>(transmute(a), transmute(b))) }
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub fn vsrid_n_u64<const N: i32>(a: u64, b: u64) -> u64 {
    const { assert!(N >= 1 && N <= 64, "N must be in 1..=64") };
    unsafe { transmute(vsri_n_u64::<N>(transmute(a), transmute(b))) }
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sri {a:v}.8h, {b:v}.8h, #{N:1..=16}"]
pub fn vsriq_n_p16<const N: i32>(a: poly16x8_t, b: poly16x8_t) -> poly16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,aes")]
#[rustc_intrinsic = "sri {a:v}.2d, {b:v}.2d, #{N:1..=64}"]
pub fn vsriq_n_p64<const N: i32>(a: poly64x2_t, b: poly64x2_t) -> poly64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sri {a:v}.16b, {b:v}.16b, #{N:1..=8}"]
pub fn vsriq_n_p8<const N: i32>(a: poly8x16_t, b: poly8x16_t) -> poly8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sri {a:v}.8h, {b:v}.8h, #{N:1..=16}"]
pub fn vsriq_n_s16<const N: i32>(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sri {a:v}.4s, {b:v}.4s, #{N:1..=32}"]
pub fn vsriq_n_s32<const N: i32>(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sri {a:v}.2d, {b:v}.2d, #{N:1..=64}"]
pub fn vsriq_n_s64<const N: i32>(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sri {a:v}.16b, {b:v}.16b, #{N:1..=8}"]
pub fn vsriq_n_s8<const N: i32>(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sri {a:v}.8h, {b:v}.8h, #{N:1..=16}"]
pub fn vsriq_n_u16<const N: i32>(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sri {a:v}.4s, {b:v}.4s, #{N:1..=32}"]
pub fn vsriq_n_u32<const N: i32>(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sri {a:v}.2d, {b:v}.2d, #{N:1..=64}"]
pub fn vsriq_n_u64<const N: i32>(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sri {a:v}.16b, {b:v}.16b, #{N:1..=8}"]
pub fn vsriq_n_u8<const N: i32>(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {a:d}, [{ptr:x}]"]
pub unsafe fn vst1_f32(ptr: *mut f32, a: float32x2_t);

#[target_feature(enable = "neon")]
pub unsafe fn vst1_f32_x2(a: *mut f32, b: float32x2x2_t) {
    unsafe { asm!("st1 {{ v0.2s, v1.2s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1_f32_x3(a: *mut f32, b: float32x2x3_t) {
    unsafe { asm!("st1 {{ v0.2s, v1.2s, v2.2s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1_f32_x4(a: *mut f32, b: float32x2x4_t) {
    unsafe { asm!("st1 {{ v0.2s, v1.2s, v2.2s, v3.2s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {a:d}, [{ptr:x}]"]
pub unsafe fn vst1_f64(ptr: *mut f64, a: float64x1_t);

#[target_feature(enable = "neon")]
pub unsafe fn vst1_f64_x2(a: *mut f64, b: float64x1x2_t) {
    unsafe { asm!("st1 {{ v0.1d, v1.1d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1_f64_x3(a: *mut f64, b: float64x1x3_t) {
    unsafe { asm!("st1 {{ v0.1d, v1.1d, v2.1d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1_f64_x4(a: *mut f64, b: float64x1x4_t) {
    unsafe { asm!("st1 {{ v0.1d, v1.1d, v2.1d, v3.1d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "st1 {{ {b:v}.s }}[{LANE:0..=1}], [{a:x}]"]
pub unsafe fn vst1_lane_f32<const LANE: i32>(a: *mut f32, b: float32x2_t);

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {b:d}, [{a:x}] // {LANE:0..=0}"]
pub unsafe fn vst1_lane_f64<const LANE: i32>(a: *mut f64, b: float64x1_t);

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "st1 {{ {b:v}.h }}[{LANE:0..=3}], [{a:x}]"]
pub unsafe fn vst1_lane_p16<const LANE: i32>(a: *mut u16, b: poly16x4_t);

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,aes")]
#[rustc_intrinsic = "str {b:d}, [{a:x}] // {LANE:0..=0}"]
pub unsafe fn vst1_lane_p64<const LANE: i32>(a: *mut u64, b: poly64x1_t);

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "st1 {{ {b:v}.b }}[{LANE:0..=7}], [{a:x}]"]
pub unsafe fn vst1_lane_p8<const LANE: i32>(a: *mut u8, b: poly8x8_t);

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "st1 {{ {b:v}.h }}[{LANE:0..=3}], [{a:x}]"]
pub unsafe fn vst1_lane_s16<const LANE: i32>(a: *mut i16, b: int16x4_t);

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "st1 {{ {b:v}.s }}[{LANE:0..=1}], [{a:x}]"]
pub unsafe fn vst1_lane_s32<const LANE: i32>(a: *mut i32, b: int32x2_t);

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {b:d}, [{a:x}] // {LANE:0..=0}"]
pub unsafe fn vst1_lane_s64<const LANE: i32>(a: *mut i64, b: int64x1_t);

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "st1 {{ {b:v}.b }}[{LANE:0..=7}], [{a:x}]"]
pub unsafe fn vst1_lane_s8<const LANE: i32>(a: *mut i8, b: int8x8_t);

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "st1 {{ {b:v}.h }}[{LANE:0..=3}], [{a:x}]"]
pub unsafe fn vst1_lane_u16<const LANE: i32>(a: *mut u16, b: uint16x4_t);

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "st1 {{ {b:v}.s }}[{LANE:0..=1}], [{a:x}]"]
pub unsafe fn vst1_lane_u32<const LANE: i32>(a: *mut u32, b: uint32x2_t);

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {b:d}, [{a:x}] // {LANE:0..=0}"]
pub unsafe fn vst1_lane_u64<const LANE: i32>(a: *mut u64, b: uint64x1_t);

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "st1 {{ {b:v}.b }}[{LANE:0..=7}], [{a:x}]"]
pub unsafe fn vst1_lane_u8<const LANE: i32>(a: *mut u8, b: uint8x8_t);

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {a:d}, [{ptr:x}]"]
pub unsafe fn vst1_p16(ptr: *mut u16, a: poly16x4_t);

#[target_feature(enable = "neon")]
pub unsafe fn vst1_p16_x2(a: *mut u16, b: poly16x4x2_t) {
    unsafe { asm!("st1 {{ v0.4h, v1.4h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1_p16_x3(a: *mut u16, b: poly16x4x3_t) {
    unsafe { asm!("st1 {{ v0.4h, v1.4h, v2.4h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1_p16_x4(a: *mut u16, b: poly16x4x4_t) {
    unsafe { asm!("st1 {{ v0.4h, v1.4h, v2.4h, v3.4h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon,aes")]
#[rustc_intrinsic = "str {a:d}, [{ptr:x}]"]
pub unsafe fn vst1_p64(ptr: *mut u64, a: poly64x1_t);

#[target_feature(enable = "neon,aes")]
pub unsafe fn vst1_p64_x2(a: *mut u64, b: poly64x1x2_t) {
    unsafe { asm!("st1 {{ v0.1d, v1.1d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vst1_p64_x3(a: *mut u64, b: poly64x1x3_t) {
    unsafe { asm!("st1 {{ v0.1d, v1.1d, v2.1d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vst1_p64_x4(a: *mut u64, b: poly64x1x4_t) {
    unsafe { asm!("st1 {{ v0.1d, v1.1d, v2.1d, v3.1d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {a:d}, [{ptr:x}]"]
pub unsafe fn vst1_p8(ptr: *mut u8, a: poly8x8_t);

#[target_feature(enable = "neon")]
pub unsafe fn vst1_p8_x2(a: *mut u8, b: poly8x8x2_t) {
    unsafe { asm!("st1 {{ v0.8b, v1.8b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1_p8_x3(a: *mut u8, b: poly8x8x3_t) {
    unsafe { asm!("st1 {{ v0.8b, v1.8b, v2.8b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1_p8_x4(a: *mut u8, b: poly8x8x4_t) {
    unsafe { asm!("st1 {{ v0.8b, v1.8b, v2.8b, v3.8b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {a:d}, [{ptr:x}]"]
pub unsafe fn vst1_s16(ptr: *mut i16, a: int16x4_t);

#[target_feature(enable = "neon")]
pub unsafe fn vst1_s16_x2(a: *mut i16, b: int16x4x2_t) {
    unsafe { asm!("st1 {{ v0.4h, v1.4h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1_s16_x3(a: *mut i16, b: int16x4x3_t) {
    unsafe { asm!("st1 {{ v0.4h, v1.4h, v2.4h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1_s16_x4(a: *mut i16, b: int16x4x4_t) {
    unsafe { asm!("st1 {{ v0.4h, v1.4h, v2.4h, v3.4h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {a:d}, [{ptr:x}]"]
pub unsafe fn vst1_s32(ptr: *mut i32, a: int32x2_t);

#[target_feature(enable = "neon")]
pub unsafe fn vst1_s32_x2(a: *mut i32, b: int32x2x2_t) {
    unsafe { asm!("st1 {{ v0.2s, v1.2s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1_s32_x3(a: *mut i32, b: int32x2x3_t) {
    unsafe { asm!("st1 {{ v0.2s, v1.2s, v2.2s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1_s32_x4(a: *mut i32, b: int32x2x4_t) {
    unsafe { asm!("st1 {{ v0.2s, v1.2s, v2.2s, v3.2s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {a:d}, [{ptr:x}]"]
pub unsafe fn vst1_s64(ptr: *mut i64, a: int64x1_t);

#[target_feature(enable = "neon")]
pub unsafe fn vst1_s64_x2(a: *mut i64, b: int64x1x2_t) {
    unsafe { asm!("st1 {{ v0.1d, v1.1d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1_s64_x3(a: *mut i64, b: int64x1x3_t) {
    unsafe { asm!("st1 {{ v0.1d, v1.1d, v2.1d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1_s64_x4(a: *mut i64, b: int64x1x4_t) {
    unsafe { asm!("st1 {{ v0.1d, v1.1d, v2.1d, v3.1d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {a:d}, [{ptr:x}]"]
pub unsafe fn vst1_s8(ptr: *mut i8, a: int8x8_t);

#[target_feature(enable = "neon")]
pub unsafe fn vst1_s8_x2(a: *mut i8, b: int8x8x2_t) {
    unsafe { asm!("st1 {{ v0.8b, v1.8b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1_s8_x3(a: *mut i8, b: int8x8x3_t) {
    unsafe { asm!("st1 {{ v0.8b, v1.8b, v2.8b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1_s8_x4(a: *mut i8, b: int8x8x4_t) {
    unsafe { asm!("st1 {{ v0.8b, v1.8b, v2.8b, v3.8b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {a:d}, [{ptr:x}]"]
pub unsafe fn vst1_u16(ptr: *mut u16, a: uint16x4_t);

#[target_feature(enable = "neon")]
pub unsafe fn vst1_u16_x2(a: *mut u16, b: uint16x4x2_t) {
    unsafe { asm!("st1 {{ v0.4h, v1.4h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1_u16_x3(a: *mut u16, b: uint16x4x3_t) {
    unsafe { asm!("st1 {{ v0.4h, v1.4h, v2.4h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1_u16_x4(a: *mut u16, b: uint16x4x4_t) {
    unsafe { asm!("st1 {{ v0.4h, v1.4h, v2.4h, v3.4h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {a:d}, [{ptr:x}]"]
pub unsafe fn vst1_u32(ptr: *mut u32, a: uint32x2_t);

#[target_feature(enable = "neon")]
pub unsafe fn vst1_u32_x2(a: *mut u32, b: uint32x2x2_t) {
    unsafe { asm!("st1 {{ v0.2s, v1.2s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1_u32_x3(a: *mut u32, b: uint32x2x3_t) {
    unsafe { asm!("st1 {{ v0.2s, v1.2s, v2.2s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1_u32_x4(a: *mut u32, b: uint32x2x4_t) {
    unsafe { asm!("st1 {{ v0.2s, v1.2s, v2.2s, v3.2s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {a:d}, [{ptr:x}]"]
pub unsafe fn vst1_u64(ptr: *mut u64, a: uint64x1_t);

#[target_feature(enable = "neon")]
pub unsafe fn vst1_u64_x2(a: *mut u64, b: uint64x1x2_t) {
    unsafe { asm!("st1 {{ v0.1d, v1.1d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1_u64_x3(a: *mut u64, b: uint64x1x3_t) {
    unsafe { asm!("st1 {{ v0.1d, v1.1d, v2.1d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1_u64_x4(a: *mut u64, b: uint64x1x4_t) {
    unsafe { asm!("st1 {{ v0.1d, v1.1d, v2.1d, v3.1d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {a:d}, [{ptr:x}]"]
pub unsafe fn vst1_u8(ptr: *mut u8, a: uint8x8_t);

#[target_feature(enable = "neon")]
pub unsafe fn vst1_u8_x2(a: *mut u8, b: uint8x8x2_t) {
    unsafe { asm!("st1 {{ v0.8b, v1.8b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1_u8_x3(a: *mut u8, b: uint8x8x3_t) {
    unsafe { asm!("st1 {{ v0.8b, v1.8b, v2.8b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1_u8_x4(a: *mut u8, b: uint8x8x4_t) {
    unsafe { asm!("st1 {{ v0.8b, v1.8b, v2.8b, v3.8b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {a:q}, [{ptr:x}]"]
pub unsafe fn vst1q_f32(ptr: *mut f32, a: float32x4_t);

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_f32_x2(a: *mut f32, b: float32x4x2_t) {
    unsafe { asm!("st1 {{ v0.4s, v1.4s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_f32_x3(a: *mut f32, b: float32x4x3_t) {
    unsafe { asm!("st1 {{ v0.4s, v1.4s, v2.4s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_f32_x4(a: *mut f32, b: float32x4x4_t) {
    unsafe { asm!("st1 {{ v0.4s, v1.4s, v2.4s, v3.4s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {a:q}, [{ptr:x}]"]
pub unsafe fn vst1q_f64(ptr: *mut f64, a: float64x2_t);

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_f64_x2(a: *mut f64, b: float64x2x2_t) {
    unsafe { asm!("st1 {{ v0.2d, v1.2d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_f64_x3(a: *mut f64, b: float64x2x3_t) {
    unsafe { asm!("st1 {{ v0.2d, v1.2d, v2.2d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_f64_x4(a: *mut f64, b: float64x2x4_t) {
    unsafe { asm!("st1 {{ v0.2d, v1.2d, v2.2d, v3.2d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "st1 {{ {b:v}.s }}[{LANE:0..=3}], [{a:x}]"]
pub unsafe fn vst1q_lane_f32<const LANE: i32>(a: *mut f32, b: float32x4_t);

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "st1 {{ {b:v}.d }}[{LANE:0..=1}], [{a:x}]"]
pub unsafe fn vst1q_lane_f64<const LANE: i32>(a: *mut f64, b: float64x2_t);

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "st1 {{ {b:v}.h }}[{LANE:0..=7}], [{a:x}]"]
pub unsafe fn vst1q_lane_p16<const LANE: i32>(a: *mut u16, b: poly16x8_t);

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,aes")]
#[rustc_intrinsic = "st1 {{ {b:v}.d }}[{LANE:0..=1}], [{a:x}]"]
pub unsafe fn vst1q_lane_p64<const LANE: i32>(a: *mut u64, b: poly64x2_t);

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "st1 {{ {b:v}.b }}[{LANE:0..=15}], [{a:x}]"]
pub unsafe fn vst1q_lane_p8<const LANE: i32>(a: *mut u8, b: poly8x16_t);

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "st1 {{ {b:v}.h }}[{LANE:0..=7}], [{a:x}]"]
pub unsafe fn vst1q_lane_s16<const LANE: i32>(a: *mut i16, b: int16x8_t);

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "st1 {{ {b:v}.s }}[{LANE:0..=3}], [{a:x}]"]
pub unsafe fn vst1q_lane_s32<const LANE: i32>(a: *mut i32, b: int32x4_t);

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "st1 {{ {b:v}.d }}[{LANE:0..=1}], [{a:x}]"]
pub unsafe fn vst1q_lane_s64<const LANE: i32>(a: *mut i64, b: int64x2_t);

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "st1 {{ {b:v}.b }}[{LANE:0..=15}], [{a:x}]"]
pub unsafe fn vst1q_lane_s8<const LANE: i32>(a: *mut i8, b: int8x16_t);

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "st1 {{ {b:v}.h }}[{LANE:0..=7}], [{a:x}]"]
pub unsafe fn vst1q_lane_u16<const LANE: i32>(a: *mut u16, b: uint16x8_t);

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "st1 {{ {b:v}.s }}[{LANE:0..=3}], [{a:x}]"]
pub unsafe fn vst1q_lane_u32<const LANE: i32>(a: *mut u32, b: uint32x4_t);

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "st1 {{ {b:v}.d }}[{LANE:0..=1}], [{a:x}]"]
pub unsafe fn vst1q_lane_u64<const LANE: i32>(a: *mut u64, b: uint64x2_t);

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
#[rustc_intrinsic = "st1 {{ {b:v}.b }}[{LANE:0..=15}], [{a:x}]"]
pub unsafe fn vst1q_lane_u8<const LANE: i32>(a: *mut u8, b: uint8x16_t);

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {a:q}, [{ptr:x}]"]
pub unsafe fn vst1q_p16(ptr: *mut u16, a: poly16x8_t);

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_p16_x2(a: *mut u16, b: poly16x8x2_t) {
    unsafe { asm!("st1 {{ v0.8h, v1.8h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_p16_x3(a: *mut u16, b: poly16x8x3_t) {
    unsafe { asm!("st1 {{ v0.8h, v1.8h, v2.8h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_p16_x4(a: *mut u16, b: poly16x8x4_t) {
    unsafe { asm!("st1 {{ v0.8h, v1.8h, v2.8h, v3.8h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon,aes")]
#[rustc_intrinsic = "str {a:q}, [{ptr:x}]"]
pub unsafe fn vst1q_p64(ptr: *mut u64, a: poly64x2_t);

#[target_feature(enable = "neon,aes")]
pub unsafe fn vst1q_p64_x2(a: *mut u64, b: poly64x2x2_t) {
    unsafe { asm!("st1 {{ v0.2d, v1.2d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vst1q_p64_x3(a: *mut u64, b: poly64x2x3_t) {
    unsafe { asm!("st1 {{ v0.2d, v1.2d, v2.2d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vst1q_p64_x4(a: *mut u64, b: poly64x2x4_t) {
    unsafe { asm!("st1 {{ v0.2d, v1.2d, v2.2d, v3.2d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {a:q}, [{ptr:x}]"]
pub unsafe fn vst1q_p8(ptr: *mut u8, a: poly8x16_t);

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_p8_x2(a: *mut u8, b: poly8x16x2_t) {
    unsafe { asm!("st1 {{ v0.16b, v1.16b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_p8_x3(a: *mut u8, b: poly8x16x3_t) {
    unsafe { asm!("st1 {{ v0.16b, v1.16b, v2.16b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_p8_x4(a: *mut u8, b: poly8x16x4_t) {
    unsafe { asm!("st1 {{ v0.16b, v1.16b, v2.16b, v3.16b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {a:q}, [{ptr:x}]"]
pub unsafe fn vst1q_s16(ptr: *mut i16, a: int16x8_t);

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_s16_x2(a: *mut i16, b: int16x8x2_t) {
    unsafe { asm!("st1 {{ v0.8h, v1.8h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_s16_x3(a: *mut i16, b: int16x8x3_t) {
    unsafe { asm!("st1 {{ v0.8h, v1.8h, v2.8h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_s16_x4(a: *mut i16, b: int16x8x4_t) {
    unsafe { asm!("st1 {{ v0.8h, v1.8h, v2.8h, v3.8h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {a:q}, [{ptr:x}]"]
pub unsafe fn vst1q_s32(ptr: *mut i32, a: int32x4_t);

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_s32_x2(a: *mut i32, b: int32x4x2_t) {
    unsafe { asm!("st1 {{ v0.4s, v1.4s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_s32_x3(a: *mut i32, b: int32x4x3_t) {
    unsafe { asm!("st1 {{ v0.4s, v1.4s, v2.4s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_s32_x4(a: *mut i32, b: int32x4x4_t) {
    unsafe { asm!("st1 {{ v0.4s, v1.4s, v2.4s, v3.4s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {a:q}, [{ptr:x}]"]
pub unsafe fn vst1q_s64(ptr: *mut i64, a: int64x2_t);

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_s64_x2(a: *mut i64, b: int64x2x2_t) {
    unsafe { asm!("st1 {{ v0.2d, v1.2d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_s64_x3(a: *mut i64, b: int64x2x3_t) {
    unsafe { asm!("st1 {{ v0.2d, v1.2d, v2.2d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_s64_x4(a: *mut i64, b: int64x2x4_t) {
    unsafe { asm!("st1 {{ v0.2d, v1.2d, v2.2d, v3.2d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {a:q}, [{ptr:x}]"]
pub unsafe fn vst1q_s8(ptr: *mut i8, a: int8x16_t);

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_s8_x2(a: *mut i8, b: int8x16x2_t) {
    unsafe { asm!("st1 {{ v0.16b, v1.16b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_s8_x3(a: *mut i8, b: int8x16x3_t) {
    unsafe { asm!("st1 {{ v0.16b, v1.16b, v2.16b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_s8_x4(a: *mut i8, b: int8x16x4_t) {
    unsafe { asm!("st1 {{ v0.16b, v1.16b, v2.16b, v3.16b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {a:q}, [{ptr:x}]"]
pub unsafe fn vst1q_u16(ptr: *mut u16, a: uint16x8_t);

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_u16_x2(a: *mut u16, b: uint16x8x2_t) {
    unsafe { asm!("st1 {{ v0.8h, v1.8h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_u16_x3(a: *mut u16, b: uint16x8x3_t) {
    unsafe { asm!("st1 {{ v0.8h, v1.8h, v2.8h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_u16_x4(a: *mut u16, b: uint16x8x4_t) {
    unsafe { asm!("st1 {{ v0.8h, v1.8h, v2.8h, v3.8h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {a:q}, [{ptr:x}]"]
pub unsafe fn vst1q_u32(ptr: *mut u32, a: uint32x4_t);

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_u32_x2(a: *mut u32, b: uint32x4x2_t) {
    unsafe { asm!("st1 {{ v0.4s, v1.4s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_u32_x3(a: *mut u32, b: uint32x4x3_t) {
    unsafe { asm!("st1 {{ v0.4s, v1.4s, v2.4s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_u32_x4(a: *mut u32, b: uint32x4x4_t) {
    unsafe { asm!("st1 {{ v0.4s, v1.4s, v2.4s, v3.4s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {a:q}, [{ptr:x}]"]
pub unsafe fn vst1q_u64(ptr: *mut u64, a: uint64x2_t);

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_u64_x2(a: *mut u64, b: uint64x2x2_t) {
    unsafe { asm!("st1 {{ v0.2d, v1.2d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_u64_x3(a: *mut u64, b: uint64x2x3_t) {
    unsafe { asm!("st1 {{ v0.2d, v1.2d, v2.2d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_u64_x4(a: *mut u64, b: uint64x2x4_t) {
    unsafe { asm!("st1 {{ v0.2d, v1.2d, v2.2d, v3.2d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "str {a:q}, [{ptr:x}]"]
pub unsafe fn vst1q_u8(ptr: *mut u8, a: uint8x16_t);

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_u8_x2(a: *mut u8, b: uint8x16x2_t) {
    unsafe { asm!("st1 {{ v0.16b, v1.16b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_u8_x3(a: *mut u8, b: uint8x16x3_t) {
    unsafe { asm!("st1 {{ v0.16b, v1.16b, v2.16b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst1q_u8_x4(a: *mut u8, b: uint8x16x4_t) {
    unsafe { asm!("st1 {{ v0.16b, v1.16b, v2.16b, v3.16b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst2_f32(a: *mut f32, b: float32x2x2_t) {
    unsafe { asm!("st2 {{ v0.2s, v1.2s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst2_f64(a: *mut f64, b: float64x1x2_t) {
    unsafe { asm!("stp {v0:d}, {v1:d}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = inlateout(vreg) b.0 => _, v1 = inlateout(vreg) b.1 => _, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst2_lane_f32<const LANE: i32>(a: *mut f32, b: float32x2x2_t) {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    unsafe { asm!("st2 {{ v0.s, v1.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst2_lane_f64<const LANE: i32>(a: *mut f64, b: float64x1x2_t) {
    const { assert!(LANE >= 0 && LANE <= 0, "LANE must be in 0..=0") };
    unsafe { asm!("st2 {{ v0.d, v1.d }}[0], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst2_lane_p16<const LANE: i32>(a: *mut u16, b: poly16x4x2_t) {
    const { assert!(LANE >= 0 && LANE <= 3, "LANE must be in 0..=3") };
    unsafe { asm!("st2 {{ v0.h, v1.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,aes")]
pub unsafe fn vst2_lane_p64<const LANE: i32>(a: *mut u64, b: poly64x1x2_t) {
    const { assert!(LANE >= 0 && LANE <= 0, "LANE must be in 0..=0") };
    unsafe { asm!("st2 {{ v0.d, v1.d }}[0], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst2_lane_p8<const LANE: i32>(a: *mut u8, b: poly8x8x2_t) {
    const { assert!(LANE >= 0 && LANE <= 7, "LANE must be in 0..=7") };
    unsafe { asm!("st2 {{ v0.b, v1.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst2_lane_s16<const LANE: i32>(a: *mut i16, b: int16x4x2_t) {
    const { assert!(LANE >= 0 && LANE <= 3, "LANE must be in 0..=3") };
    unsafe { asm!("st2 {{ v0.h, v1.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst2_lane_s32<const LANE: i32>(a: *mut i32, b: int32x2x2_t) {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    unsafe { asm!("st2 {{ v0.s, v1.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst2_lane_s64<const LANE: i32>(a: *mut i64, b: int64x1x2_t) {
    const { assert!(LANE >= 0 && LANE <= 0, "LANE must be in 0..=0") };
    unsafe { asm!("st2 {{ v0.d, v1.d }}[0], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst2_lane_s8<const LANE: i32>(a: *mut i8, b: int8x8x2_t) {
    const { assert!(LANE >= 0 && LANE <= 7, "LANE must be in 0..=7") };
    unsafe { asm!("st2 {{ v0.b, v1.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst2_lane_u16<const LANE: i32>(a: *mut u16, b: uint16x4x2_t) {
    const { assert!(LANE >= 0 && LANE <= 3, "LANE must be in 0..=3") };
    unsafe { asm!("st2 {{ v0.h, v1.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst2_lane_u32<const LANE: i32>(a: *mut u32, b: uint32x2x2_t) {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    unsafe { asm!("st2 {{ v0.s, v1.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst2_lane_u64<const LANE: i32>(a: *mut u64, b: uint64x1x2_t) {
    const { assert!(LANE >= 0 && LANE <= 0, "LANE must be in 0..=0") };
    unsafe { asm!("st2 {{ v0.d, v1.d }}[0], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst2_lane_u8<const LANE: i32>(a: *mut u8, b: uint8x8x2_t) {
    const { assert!(LANE >= 0 && LANE <= 7, "LANE must be in 0..=7") };
    unsafe { asm!("st2 {{ v0.b, v1.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst2_p16(a: *mut u16, b: poly16x4x2_t) {
    unsafe { asm!("st2 {{ v0.4h, v1.4h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vst2_p64(a: *mut u64, b: poly64x1x2_t) {
    unsafe { asm!("stp {v0:d}, {v1:d}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = inlateout(vreg) b.0 => _, v1 = inlateout(vreg) b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst2_p8(a: *mut u8, b: poly8x8x2_t) {
    unsafe { asm!("st2 {{ v0.8b, v1.8b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst2_s16(a: *mut i16, b: int16x4x2_t) {
    unsafe { asm!("st2 {{ v0.4h, v1.4h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst2_s32(a: *mut i32, b: int32x2x2_t) {
    unsafe { asm!("st2 {{ v0.2s, v1.2s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst2_s64(a: *mut i64, b: int64x1x2_t) {
    unsafe { asm!("stp {v0:d}, {v1:d}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = inlateout(vreg) b.0 => _, v1 = inlateout(vreg) b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst2_s8(a: *mut i8, b: int8x8x2_t) {
    unsafe { asm!("st2 {{ v0.8b, v1.8b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst2_u16(a: *mut u16, b: uint16x4x2_t) {
    unsafe { asm!("st2 {{ v0.4h, v1.4h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst2_u32(a: *mut u32, b: uint32x2x2_t) {
    unsafe { asm!("st2 {{ v0.2s, v1.2s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst2_u64(a: *mut u64, b: uint64x1x2_t) {
    unsafe { asm!("stp {v0:d}, {v1:d}, [{x0:x}]", x0 = inlateout(reg) a => _, v0 = inlateout(vreg) b.0 => _, v1 = inlateout(vreg) b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst2_u8(a: *mut u8, b: uint8x8x2_t) {
    unsafe { asm!("st2 {{ v0.8b, v1.8b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst2q_f32(a: *mut f32, b: float32x4x2_t) {
    unsafe { asm!("st2 {{ v0.4s, v1.4s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst2q_f64(a: *mut f64, b: float64x2x2_t) {
    unsafe { asm!("st2 {{ v0.2d, v1.2d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst2q_lane_f32<const LANE: i32>(a: *mut f32, b: float32x4x2_t) {
    unsafe { asm!("st2 {{ v0.s, v1.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst2q_lane_f64<const LANE: i32>(a: *mut f64, b: float64x2x2_t) {
    unsafe { asm!("st2 {{ v0.d, v1.d }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst2q_lane_p16<const LANE: i32>(a: *mut u16, b: poly16x8x2_t) {
    unsafe { asm!("st2 {{ v0.h, v1.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,aes")]
pub unsafe fn vst2q_lane_p64<const LANE: i32>(a: *mut u64, b: poly64x2x2_t) {
    unsafe { asm!("st2 {{ v0.d, v1.d }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst2q_lane_p8<const LANE: i32>(a: *mut u8, b: poly8x16x2_t) {
    unsafe { asm!("st2 {{ v0.b, v1.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst2q_lane_s16<const LANE: i32>(a: *mut i16, b: int16x8x2_t) {
    unsafe { asm!("st2 {{ v0.h, v1.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst2q_lane_s32<const LANE: i32>(a: *mut i32, b: int32x4x2_t) {
    unsafe { asm!("st2 {{ v0.s, v1.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst2q_lane_s64<const LANE: i32>(a: *mut i64, b: int64x2x2_t) {
    unsafe { asm!("st2 {{ v0.d, v1.d }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst2q_lane_s8<const LANE: i32>(a: *mut i8, b: int8x16x2_t) {
    unsafe { asm!("st2 {{ v0.b, v1.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst2q_lane_u16<const LANE: i32>(a: *mut u16, b: uint16x8x2_t) {
    unsafe { asm!("st2 {{ v0.h, v1.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst2q_lane_u32<const LANE: i32>(a: *mut u32, b: uint32x4x2_t) {
    unsafe { asm!("st2 {{ v0.s, v1.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst2q_lane_u64<const LANE: i32>(a: *mut u64, b: uint64x2x2_t) {
    unsafe { asm!("st2 {{ v0.d, v1.d }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst2q_lane_u8<const LANE: i32>(a: *mut u8, b: uint8x16x2_t) {
    unsafe { asm!("st2 {{ v0.b, v1.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst2q_p16(a: *mut u16, b: poly16x8x2_t) {
    unsafe { asm!("st2 {{ v0.8h, v1.8h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vst2q_p64(a: *mut u64, b: poly64x2x2_t) {
    unsafe { asm!("st2 {{ v0.2d, v1.2d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst2q_p8(a: *mut u8, b: poly8x16x2_t) {
    unsafe { asm!("st2 {{ v0.16b, v1.16b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst2q_s16(a: *mut i16, b: int16x8x2_t) {
    unsafe { asm!("st2 {{ v0.8h, v1.8h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst2q_s32(a: *mut i32, b: int32x4x2_t) {
    unsafe { asm!("st2 {{ v0.4s, v1.4s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst2q_s64(a: *mut i64, b: int64x2x2_t) {
    unsafe { asm!("st2 {{ v0.2d, v1.2d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst2q_s8(a: *mut i8, b: int8x16x2_t) {
    unsafe { asm!("st2 {{ v0.16b, v1.16b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst2q_u16(a: *mut u16, b: uint16x8x2_t) {
    unsafe { asm!("st2 {{ v0.8h, v1.8h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst2q_u32(a: *mut u32, b: uint32x4x2_t) {
    unsafe { asm!("st2 {{ v0.4s, v1.4s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst2q_u64(a: *mut u64, b: uint64x2x2_t) {
    unsafe { asm!("st2 {{ v0.2d, v1.2d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst2q_u8(a: *mut u8, b: uint8x16x2_t) {
    unsafe { asm!("st2 {{ v0.16b, v1.16b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst3_f32(a: *mut f32, b: float32x2x3_t) {
    unsafe { asm!("st3 {{ v0.2s, v1.2s, v2.2s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst3_f64(a: *mut f64, b: float64x1x3_t) {
    unsafe { asm!("stp {v0:d}, {v1:d}, [{x0:x}]", "str {v2:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = inlateout(vreg) b.0 => _, v1 = inlateout(vreg) b.1 => _, v2 = inlateout(vreg) b.2 => _, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst3_lane_f32<const LANE: i32>(a: *mut f32, b: float32x2x3_t) {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    unsafe { asm!("st3 {{ v0.s, v1.s, v2.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst3_lane_f64<const LANE: i32>(a: *mut f64, b: float64x1x3_t) {
    const { assert!(LANE >= 0 && LANE <= 0, "LANE must be in 0..=0") };
    unsafe { asm!("st3 {{ v0.d, v1.d, v2.d }}[0], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst3_lane_p16<const LANE: i32>(a: *mut u16, b: poly16x4x3_t) {
    const { assert!(LANE >= 0 && LANE <= 3, "LANE must be in 0..=3") };
    unsafe { asm!("st3 {{ v0.h, v1.h, v2.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,aes")]
pub unsafe fn vst3_lane_p64<const LANE: i32>(a: *mut u64, b: poly64x1x3_t) {
    const { assert!(LANE >= 0 && LANE <= 0, "LANE must be in 0..=0") };
    unsafe { asm!("st3 {{ v0.d, v1.d, v2.d }}[0], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst3_lane_p8<const LANE: i32>(a: *mut u8, b: poly8x8x3_t) {
    const { assert!(LANE >= 0 && LANE <= 7, "LANE must be in 0..=7") };
    unsafe { asm!("st3 {{ v0.b, v1.b, v2.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst3_lane_s16<const LANE: i32>(a: *mut i16, b: int16x4x3_t) {
    const { assert!(LANE >= 0 && LANE <= 3, "LANE must be in 0..=3") };
    unsafe { asm!("st3 {{ v0.h, v1.h, v2.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst3_lane_s32<const LANE: i32>(a: *mut i32, b: int32x2x3_t) {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    unsafe { asm!("st3 {{ v0.s, v1.s, v2.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst3_lane_s64<const LANE: i32>(a: *mut i64, b: int64x1x3_t) {
    const { assert!(LANE >= 0 && LANE <= 0, "LANE must be in 0..=0") };
    unsafe { asm!("st3 {{ v0.d, v1.d, v2.d }}[0], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst3_lane_s8<const LANE: i32>(a: *mut i8, b: int8x8x3_t) {
    const { assert!(LANE >= 0 && LANE <= 7, "LANE must be in 0..=7") };
    unsafe { asm!("st3 {{ v0.b, v1.b, v2.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst3_lane_u16<const LANE: i32>(a: *mut u16, b: uint16x4x3_t) {
    const { assert!(LANE >= 0 && LANE <= 3, "LANE must be in 0..=3") };
    unsafe { asm!("st3 {{ v0.h, v1.h, v2.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst3_lane_u32<const LANE: i32>(a: *mut u32, b: uint32x2x3_t) {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    unsafe { asm!("st3 {{ v0.s, v1.s, v2.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst3_lane_u64<const LANE: i32>(a: *mut u64, b: uint64x1x3_t) {
    const { assert!(LANE >= 0 && LANE <= 0, "LANE must be in 0..=0") };
    unsafe { asm!("st3 {{ v0.d, v1.d, v2.d }}[0], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst3_lane_u8<const LANE: i32>(a: *mut u8, b: uint8x8x3_t) {
    const { assert!(LANE >= 0 && LANE <= 7, "LANE must be in 0..=7") };
    unsafe { asm!("st3 {{ v0.b, v1.b, v2.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst3_p16(a: *mut u16, b: poly16x4x3_t) {
    unsafe { asm!("st3 {{ v0.4h, v1.4h, v2.4h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vst3_p64(a: *mut u64, b: poly64x1x3_t) {
    unsafe { asm!("stp {v0:d}, {v1:d}, [{x0:x}]", "str {v2:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = inlateout(vreg) b.0 => _, v1 = inlateout(vreg) b.1 => _, v2 = inlateout(vreg) b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst3_p8(a: *mut u8, b: poly8x8x3_t) {
    unsafe { asm!("st3 {{ v0.8b, v1.8b, v2.8b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst3_s16(a: *mut i16, b: int16x4x3_t) {
    unsafe { asm!("st3 {{ v0.4h, v1.4h, v2.4h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst3_s32(a: *mut i32, b: int32x2x3_t) {
    unsafe { asm!("st3 {{ v0.2s, v1.2s, v2.2s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst3_s64(a: *mut i64, b: int64x1x3_t) {
    unsafe { asm!("stp {v0:d}, {v1:d}, [{x0:x}]", "str {v2:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = inlateout(vreg) b.0 => _, v1 = inlateout(vreg) b.1 => _, v2 = inlateout(vreg) b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst3_s8(a: *mut i8, b: int8x8x3_t) {
    unsafe { asm!("st3 {{ v0.8b, v1.8b, v2.8b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst3_u16(a: *mut u16, b: uint16x4x3_t) {
    unsafe { asm!("st3 {{ v0.4h, v1.4h, v2.4h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst3_u32(a: *mut u32, b: uint32x2x3_t) {
    unsafe { asm!("st3 {{ v0.2s, v1.2s, v2.2s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst3_u64(a: *mut u64, b: uint64x1x3_t) {
    unsafe { asm!("stp {v0:d}, {v1:d}, [{x0:x}]", "str {v2:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = inlateout(vreg) b.0 => _, v1 = inlateout(vreg) b.1 => _, v2 = inlateout(vreg) b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst3_u8(a: *mut u8, b: uint8x8x3_t) {
    unsafe { asm!("st3 {{ v0.8b, v1.8b, v2.8b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst3q_f32(a: *mut f32, b: float32x4x3_t) {
    unsafe { asm!("st3 {{ v0.4s, v1.4s, v2.4s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst3q_f64(a: *mut f64, b: float64x2x3_t) {
    unsafe { asm!("st3 {{ v0.2d, v1.2d, v2.2d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst3q_lane_f32<const LANE: i32>(a: *mut f32, b: float32x4x3_t) {
    unsafe { asm!("st3 {{ v0.s, v1.s, v2.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst3q_lane_f64<const LANE: i32>(a: *mut f64, b: float64x2x3_t) {
    unsafe { asm!("st3 {{ v0.d, v1.d, v2.d }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst3q_lane_p16<const LANE: i32>(a: *mut u16, b: poly16x8x3_t) {
    unsafe { asm!("st3 {{ v0.h, v1.h, v2.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,aes")]
pub unsafe fn vst3q_lane_p64<const LANE: i32>(a: *mut u64, b: poly64x2x3_t) {
    unsafe { asm!("st3 {{ v0.d, v1.d, v2.d }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst3q_lane_p8<const LANE: i32>(a: *mut u8, b: poly8x16x3_t) {
    unsafe { asm!("st3 {{ v0.b, v1.b, v2.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst3q_lane_s16<const LANE: i32>(a: *mut i16, b: int16x8x3_t) {
    unsafe { asm!("st3 {{ v0.h, v1.h, v2.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst3q_lane_s32<const LANE: i32>(a: *mut i32, b: int32x4x3_t) {
    unsafe { asm!("st3 {{ v0.s, v1.s, v2.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst3q_lane_s64<const LANE: i32>(a: *mut i64, b: int64x2x3_t) {
    unsafe { asm!("st3 {{ v0.d, v1.d, v2.d }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst3q_lane_s8<const LANE: i32>(a: *mut i8, b: int8x16x3_t) {
    unsafe { asm!("st3 {{ v0.b, v1.b, v2.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst3q_lane_u16<const LANE: i32>(a: *mut u16, b: uint16x8x3_t) {
    unsafe { asm!("st3 {{ v0.h, v1.h, v2.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst3q_lane_u32<const LANE: i32>(a: *mut u32, b: uint32x4x3_t) {
    unsafe { asm!("st3 {{ v0.s, v1.s, v2.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst3q_lane_u64<const LANE: i32>(a: *mut u64, b: uint64x2x3_t) {
    unsafe { asm!("st3 {{ v0.d, v1.d, v2.d }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst3q_lane_u8<const LANE: i32>(a: *mut u8, b: uint8x16x3_t) {
    unsafe { asm!("st3 {{ v0.b, v1.b, v2.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst3q_p16(a: *mut u16, b: poly16x8x3_t) {
    unsafe { asm!("st3 {{ v0.8h, v1.8h, v2.8h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vst3q_p64(a: *mut u64, b: poly64x2x3_t) {
    unsafe { asm!("st3 {{ v0.2d, v1.2d, v2.2d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst3q_p8(a: *mut u8, b: poly8x16x3_t) {
    unsafe { asm!("st3 {{ v0.16b, v1.16b, v2.16b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst3q_s16(a: *mut i16, b: int16x8x3_t) {
    unsafe { asm!("st3 {{ v0.8h, v1.8h, v2.8h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst3q_s32(a: *mut i32, b: int32x4x3_t) {
    unsafe { asm!("st3 {{ v0.4s, v1.4s, v2.4s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst3q_s64(a: *mut i64, b: int64x2x3_t) {
    unsafe { asm!("st3 {{ v0.2d, v1.2d, v2.2d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst3q_s8(a: *mut i8, b: int8x16x3_t) {
    unsafe { asm!("st3 {{ v0.16b, v1.16b, v2.16b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst3q_u16(a: *mut u16, b: uint16x8x3_t) {
    unsafe { asm!("st3 {{ v0.8h, v1.8h, v2.8h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst3q_u32(a: *mut u32, b: uint32x4x3_t) {
    unsafe { asm!("st3 {{ v0.4s, v1.4s, v2.4s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst3q_u64(a: *mut u64, b: uint64x2x3_t) {
    unsafe { asm!("st3 {{ v0.2d, v1.2d, v2.2d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst3q_u8(a: *mut u8, b: uint8x16x3_t) {
    unsafe { asm!("st3 {{ v0.16b, v1.16b, v2.16b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst4_f32(a: *mut f32, b: float32x2x4_t) {
    unsafe { asm!("st4 {{ v0.2s, v1.2s, v2.2s, v3.2s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst4_f64(a: *mut f64, b: float64x1x4_t) {
    unsafe { asm!("stp {v0:d}, {v1:d}, [{x0:x}]", "stp {v2:d}, {v3:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = inlateout(vreg) b.0 => _, v1 = inlateout(vreg) b.1 => _, v2 = inlateout(vreg) b.2 => _, v3 = inlateout(vreg) b.3 => _, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst4_lane_f32<const LANE: i32>(a: *mut f32, b: float32x2x4_t) {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    unsafe { asm!("st4 {{ v0.s, v1.s, v2.s, v3.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst4_lane_f64<const LANE: i32>(a: *mut f64, b: float64x1x4_t) {
    const { assert!(LANE >= 0 && LANE <= 0, "LANE must be in 0..=0") };
    unsafe { asm!("st4 {{ v0.d, v1.d, v2.d, v3.d }}[0], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst4_lane_p16<const LANE: i32>(a: *mut u16, b: poly16x4x4_t) {
    const { assert!(LANE >= 0 && LANE <= 3, "LANE must be in 0..=3") };
    unsafe { asm!("st4 {{ v0.h, v1.h, v2.h, v3.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,aes")]
pub unsafe fn vst4_lane_p64<const LANE: i32>(a: *mut u64, b: poly64x1x4_t) {
    const { assert!(LANE >= 0 && LANE <= 0, "LANE must be in 0..=0") };
    unsafe { asm!("st4 {{ v0.d, v1.d, v2.d, v3.d }}[0], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst4_lane_p8<const LANE: i32>(a: *mut u8, b: poly8x8x4_t) {
    const { assert!(LANE >= 0 && LANE <= 7, "LANE must be in 0..=7") };
    unsafe { asm!("st4 {{ v0.b, v1.b, v2.b, v3.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst4_lane_s16<const LANE: i32>(a: *mut i16, b: int16x4x4_t) {
    const { assert!(LANE >= 0 && LANE <= 3, "LANE must be in 0..=3") };
    unsafe { asm!("st4 {{ v0.h, v1.h, v2.h, v3.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst4_lane_s32<const LANE: i32>(a: *mut i32, b: int32x2x4_t) {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    unsafe { asm!("st4 {{ v0.s, v1.s, v2.s, v3.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst4_lane_s64<const LANE: i32>(a: *mut i64, b: int64x1x4_t) {
    const { assert!(LANE >= 0 && LANE <= 0, "LANE must be in 0..=0") };
    unsafe { asm!("st4 {{ v0.d, v1.d, v2.d, v3.d }}[0], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst4_lane_s8<const LANE: i32>(a: *mut i8, b: int8x8x4_t) {
    const { assert!(LANE >= 0 && LANE <= 7, "LANE must be in 0..=7") };
    unsafe { asm!("st4 {{ v0.b, v1.b, v2.b, v3.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst4_lane_u16<const LANE: i32>(a: *mut u16, b: uint16x4x4_t) {
    const { assert!(LANE >= 0 && LANE <= 3, "LANE must be in 0..=3") };
    unsafe { asm!("st4 {{ v0.h, v1.h, v2.h, v3.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst4_lane_u32<const LANE: i32>(a: *mut u32, b: uint32x2x4_t) {
    const { assert!(LANE >= 0 && LANE <= 1, "LANE must be in 0..=1") };
    unsafe { asm!("st4 {{ v0.s, v1.s, v2.s, v3.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst4_lane_u64<const LANE: i32>(a: *mut u64, b: uint64x1x4_t) {
    const { assert!(LANE >= 0 && LANE <= 0, "LANE must be in 0..=0") };
    unsafe { asm!("st4 {{ v0.d, v1.d, v2.d, v3.d }}[0], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst4_lane_u8<const LANE: i32>(a: *mut u8, b: uint8x8x4_t) {
    const { assert!(LANE >= 0 && LANE <= 7, "LANE must be in 0..=7") };
    unsafe { asm!("st4 {{ v0.b, v1.b, v2.b, v3.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst4_p16(a: *mut u16, b: poly16x4x4_t) {
    unsafe { asm!("st4 {{ v0.4h, v1.4h, v2.4h, v3.4h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vst4_p64(a: *mut u64, b: poly64x1x4_t) {
    unsafe { asm!("stp {v0:d}, {v1:d}, [{x0:x}]", "stp {v2:d}, {v3:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = inlateout(vreg) b.0 => _, v1 = inlateout(vreg) b.1 => _, v2 = inlateout(vreg) b.2 => _, v3 = inlateout(vreg) b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst4_p8(a: *mut u8, b: poly8x8x4_t) {
    unsafe { asm!("st4 {{ v0.8b, v1.8b, v2.8b, v3.8b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst4_s16(a: *mut i16, b: int16x4x4_t) {
    unsafe { asm!("st4 {{ v0.4h, v1.4h, v2.4h, v3.4h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst4_s32(a: *mut i32, b: int32x2x4_t) {
    unsafe { asm!("st4 {{ v0.2s, v1.2s, v2.2s, v3.2s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst4_s64(a: *mut i64, b: int64x1x4_t) {
    unsafe { asm!("stp {v0:d}, {v1:d}, [{x0:x}]", "stp {v2:d}, {v3:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = inlateout(vreg) b.0 => _, v1 = inlateout(vreg) b.1 => _, v2 = inlateout(vreg) b.2 => _, v3 = inlateout(vreg) b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst4_s8(a: *mut i8, b: int8x8x4_t) {
    unsafe { asm!("st4 {{ v0.8b, v1.8b, v2.8b, v3.8b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst4_u16(a: *mut u16, b: uint16x4x4_t) {
    unsafe { asm!("st4 {{ v0.4h, v1.4h, v2.4h, v3.4h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst4_u32(a: *mut u32, b: uint32x2x4_t) {
    unsafe { asm!("st4 {{ v0.2s, v1.2s, v2.2s, v3.2s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst4_u64(a: *mut u64, b: uint64x1x4_t) {
    unsafe { asm!("stp {v0:d}, {v1:d}, [{x0:x}]", "stp {v2:d}, {v3:d}, [{x0:x}, #16]", x0 = inlateout(reg) a => _, v0 = inlateout(vreg) b.0 => _, v1 = inlateout(vreg) b.1 => _, v2 = inlateout(vreg) b.2 => _, v3 = inlateout(vreg) b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst4_u8(a: *mut u8, b: uint8x8x4_t) {
    unsafe { asm!("st4 {{ v0.8b, v1.8b, v2.8b, v3.8b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst4q_f32(a: *mut f32, b: float32x4x4_t) {
    unsafe { asm!("st4 {{ v0.4s, v1.4s, v2.4s, v3.4s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst4q_f64(a: *mut f64, b: float64x2x4_t) {
    unsafe { asm!("st4 {{ v0.2d, v1.2d, v2.2d, v3.2d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst4q_lane_f32<const LANE: i32>(a: *mut f32, b: float32x4x4_t) {
    unsafe { asm!("st4 {{ v0.s, v1.s, v2.s, v3.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst4q_lane_f64<const LANE: i32>(a: *mut f64, b: float64x2x4_t) {
    unsafe { asm!("st4 {{ v0.d, v1.d, v2.d, v3.d }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst4q_lane_p16<const LANE: i32>(a: *mut u16, b: poly16x8x4_t) {
    unsafe { asm!("st4 {{ v0.h, v1.h, v2.h, v3.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,aes")]
pub unsafe fn vst4q_lane_p64<const LANE: i32>(a: *mut u64, b: poly64x2x4_t) {
    unsafe { asm!("st4 {{ v0.d, v1.d, v2.d, v3.d }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst4q_lane_p8<const LANE: i32>(a: *mut u8, b: poly8x16x4_t) {
    unsafe { asm!("st4 {{ v0.b, v1.b, v2.b, v3.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst4q_lane_s16<const LANE: i32>(a: *mut i16, b: int16x8x4_t) {
    unsafe { asm!("st4 {{ v0.h, v1.h, v2.h, v3.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst4q_lane_s32<const LANE: i32>(a: *mut i32, b: int32x4x4_t) {
    unsafe { asm!("st4 {{ v0.s, v1.s, v2.s, v3.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst4q_lane_s64<const LANE: i32>(a: *mut i64, b: int64x2x4_t) {
    unsafe { asm!("st4 {{ v0.d, v1.d, v2.d, v3.d }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst4q_lane_s8<const LANE: i32>(a: *mut i8, b: int8x16x4_t) {
    unsafe { asm!("st4 {{ v0.b, v1.b, v2.b, v3.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst4q_lane_u16<const LANE: i32>(a: *mut u16, b: uint16x8x4_t) {
    unsafe { asm!("st4 {{ v0.h, v1.h, v2.h, v3.h }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst4q_lane_u32<const LANE: i32>(a: *mut u32, b: uint32x4x4_t) {
    unsafe { asm!("st4 {{ v0.s, v1.s, v2.s, v3.s }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst4q_lane_u64<const LANE: i32>(a: *mut u64, b: uint64x2x4_t) {
    unsafe { asm!("st4 {{ v0.d, v1.d, v2.d, v3.d }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon")]
pub unsafe fn vst4q_lane_u8<const LANE: i32>(a: *mut u8, b: uint8x16x4_t) {
    unsafe { asm!("st4 {{ v0.b, v1.b, v2.b, v3.b }}[{n0}], [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, n0 = const LANE, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst4q_p16(a: *mut u16, b: poly16x8x4_t) {
    unsafe { asm!("st4 {{ v0.8h, v1.8h, v2.8h, v3.8h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon,aes")]
pub unsafe fn vst4q_p64(a: *mut u64, b: poly64x2x4_t) {
    unsafe { asm!("st4 {{ v0.2d, v1.2d, v2.2d, v3.2d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst4q_p8(a: *mut u8, b: poly8x16x4_t) {
    unsafe { asm!("st4 {{ v0.16b, v1.16b, v2.16b, v3.16b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst4q_s16(a: *mut i16, b: int16x8x4_t) {
    unsafe { asm!("st4 {{ v0.8h, v1.8h, v2.8h, v3.8h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst4q_s32(a: *mut i32, b: int32x4x4_t) {
    unsafe { asm!("st4 {{ v0.4s, v1.4s, v2.4s, v3.4s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst4q_s64(a: *mut i64, b: int64x2x4_t) {
    unsafe { asm!("st4 {{ v0.2d, v1.2d, v2.2d, v3.2d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst4q_s8(a: *mut i8, b: int8x16x4_t) {
    unsafe { asm!("st4 {{ v0.16b, v1.16b, v2.16b, v3.16b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst4q_u16(a: *mut u16, b: uint16x8x4_t) {
    unsafe { asm!("st4 {{ v0.8h, v1.8h, v2.8h, v3.8h }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst4q_u32(a: *mut u32, b: uint32x4x4_t) {
    unsafe { asm!("st4 {{ v0.4s, v1.4s, v2.4s, v3.4s }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst4q_u64(a: *mut u64, b: uint64x2x4_t) {
    unsafe { asm!("st4 {{ v0.2d, v1.2d, v2.2d, v3.2d }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vst4q_u8(a: *mut u8, b: uint8x16x4_t) {
    unsafe { asm!("st4 {{ v0.16b, v1.16b, v2.16b, v3.16b }}, [x0]", inlateout("x0") a => _, inlateout("v0") b.0 => _, inlateout("v1") b.1 => _, inlateout("v2") b.2 => _, inlateout("v3") b.3 => _, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon")]
pub unsafe fn vstrq_p128(a: *mut u128, b: u128) {
    let b: uint8x16_t = unsafe { transmute(b) };
    unsafe { asm!("str {b:q}, [{a:x}]", a = in(reg) a, b = in(vreg) b, options(nostack, preserves_flags)) };
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fsub {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vsub_f16(a: float16x4_t, b: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fsub {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vsub_f32(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fsub {r:d}, {a:d}, {b:d}"]
pub fn vsub_f64(a: float64x1_t, b: float64x1_t) -> float64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sub {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vsub_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sub {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vsub_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sub {r:d}, {a:d}, {b:d}"]
pub fn vsub_s64(a: int64x1_t, b: int64x1_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sub {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vsub_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sub {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vsub_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sub {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vsub_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sub {r:d}, {a:d}, {b:d}"]
pub fn vsub_u64(a: uint64x1_t, b: uint64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sub {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vsub_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sub {r:x}, {a:x}, {b:x}"]
pub fn vsubd_s64(a: i64, b: i64) -> i64;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sub {r:x}, {a:x}, {b:x}"]
pub fn vsubd_u64(a: u64, b: u64) -> u64;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "subhn2 {a:v}.16b, {b:v}.8h, {c:v}.8h"]
pub fn vsubhn_high_s16(a: int8x8_t, b: int16x8_t, c: int16x8_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "subhn2 {a:v}.8h, {b:v}.4s, {c:v}.4s"]
pub fn vsubhn_high_s32(a: int16x4_t, b: int32x4_t, c: int32x4_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "subhn2 {a:v}.4s, {b:v}.2d, {c:v}.2d"]
pub fn vsubhn_high_s64(a: int32x2_t, b: int64x2_t, c: int64x2_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "subhn2 {a:v}.16b, {b:v}.8h, {c:v}.8h"]
pub fn vsubhn_high_u16(a: uint8x8_t, b: uint16x8_t, c: uint16x8_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "subhn2 {a:v}.8h, {b:v}.4s, {c:v}.4s"]
pub fn vsubhn_high_u32(a: uint16x4_t, b: uint32x4_t, c: uint32x4_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "subhn2 {a:v}.4s, {b:v}.2d, {c:v}.2d"]
pub fn vsubhn_high_u64(a: uint32x2_t, b: uint64x2_t, c: uint64x2_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "subhn {r:v}.8b, {a:v}.8h, {b:v}.8h"]
pub fn vsubhn_s16(a: int16x8_t, b: int16x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "subhn {r:v}.4h, {a:v}.4s, {b:v}.4s"]
pub fn vsubhn_s32(a: int32x4_t, b: int32x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "subhn {r:v}.2s, {a:v}.2d, {b:v}.2d"]
pub fn vsubhn_s64(a: int64x2_t, b: int64x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "subhn {r:v}.8b, {a:v}.8h, {b:v}.8h"]
pub fn vsubhn_u16(a: uint16x8_t, b: uint16x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "subhn {r:v}.4h, {a:v}.4s, {b:v}.4s"]
pub fn vsubhn_u32(a: uint32x4_t, b: uint32x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "subhn {r:v}.2s, {a:v}.2d, {b:v}.2d"]
pub fn vsubhn_u64(a: uint64x2_t, b: uint64x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ssubl2 {r:v}.4s, {a:v}.8h, {b:v}.8h"]
pub fn vsubl_high_s16(a: int16x8_t, b: int16x8_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ssubl2 {r:v}.2d, {a:v}.4s, {b:v}.4s"]
pub fn vsubl_high_s32(a: int32x4_t, b: int32x4_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ssubl2 {r:v}.8h, {a:v}.16b, {b:v}.16b"]
pub fn vsubl_high_s8(a: int8x16_t, b: int8x16_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usubl2 {r:v}.4s, {a:v}.8h, {b:v}.8h"]
pub fn vsubl_high_u16(a: uint16x8_t, b: uint16x8_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usubl2 {r:v}.2d, {a:v}.4s, {b:v}.4s"]
pub fn vsubl_high_u32(a: uint32x4_t, b: uint32x4_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usubl2 {r:v}.8h, {a:v}.16b, {b:v}.16b"]
pub fn vsubl_high_u8(a: uint8x16_t, b: uint8x16_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ssubl {r:v}.4s, {a:v}.4h, {b:v}.4h"]
pub fn vsubl_s16(a: int16x4_t, b: int16x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ssubl {r:v}.2d, {a:v}.2s, {b:v}.2s"]
pub fn vsubl_s32(a: int32x2_t, b: int32x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ssubl {r:v}.8h, {a:v}.8b, {b:v}.8b"]
pub fn vsubl_s8(a: int8x8_t, b: int8x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usubl {r:v}.4s, {a:v}.4h, {b:v}.4h"]
pub fn vsubl_u16(a: uint16x4_t, b: uint16x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usubl {r:v}.2d, {a:v}.2s, {b:v}.2s"]
pub fn vsubl_u32(a: uint32x2_t, b: uint32x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usubl {r:v}.8h, {a:v}.8b, {b:v}.8b"]
pub fn vsubl_u8(a: uint8x8_t, b: uint8x8_t) -> uint16x8_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "fsub {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vsubq_f16(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fsub {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vsubq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "fsub {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vsubq_f64(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sub {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vsubq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sub {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vsubq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sub {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vsubq_s64(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sub {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vsubq_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sub {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vsubq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sub {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vsubq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sub {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vsubq_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "sub {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vsubq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ssubw2 {r:v}.4s, {a:v}.4s, {b:v}.8h"]
pub fn vsubw_high_s16(a: int32x4_t, b: int16x8_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ssubw2 {r:v}.2d, {a:v}.2d, {b:v}.4s"]
pub fn vsubw_high_s32(a: int64x2_t, b: int32x4_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ssubw2 {r:v}.8h, {a:v}.8h, {b:v}.16b"]
pub fn vsubw_high_s8(a: int16x8_t, b: int8x16_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usubw2 {r:v}.4s, {a:v}.4s, {b:v}.8h"]
pub fn vsubw_high_u16(a: uint32x4_t, b: uint16x8_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usubw2 {r:v}.2d, {a:v}.2d, {b:v}.4s"]
pub fn vsubw_high_u32(a: uint64x2_t, b: uint32x4_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usubw2 {r:v}.8h, {a:v}.8h, {b:v}.16b"]
pub fn vsubw_high_u8(a: uint16x8_t, b: uint8x16_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ssubw {r:v}.4s, {a:v}.4s, {b:v}.4h"]
pub fn vsubw_s16(a: int32x4_t, b: int16x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ssubw {r:v}.2d, {a:v}.2d, {b:v}.2s"]
pub fn vsubw_s32(a: int64x2_t, b: int32x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "ssubw {r:v}.8h, {a:v}.8h, {b:v}.8b"]
pub fn vsubw_s8(a: int16x8_t, b: int8x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usubw {r:v}.4s, {a:v}.4s, {b:v}.4h"]
pub fn vsubw_u16(a: uint32x4_t, b: uint16x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usubw {r:v}.2d, {a:v}.2d, {b:v}.2s"]
pub fn vsubw_u32(a: uint64x2_t, b: uint32x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "usubw {r:v}.8h, {a:v}.8h, {b:v}.8b"]
pub fn vsubw_u8(a: uint16x8_t, b: uint8x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
pub fn vtbl1_p8(a: poly8x8_t, b: uint8x8_t) -> poly8x8_t {
    let r0: poly8x8_t;
    unsafe { asm!("fmov d0, d0", "tbl v0.8b, {{ v0.16b }}, v1.8b", inlateout("v0") a => r0, inlateout("v1") b => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vtbl1_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t {
    let r0: int8x8_t;
    unsafe { asm!("fmov d0, d0", "tbl v0.8b, {{ v0.16b }}, v1.8b", inlateout("v0") a => r0, inlateout("v1") b => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vtbl1_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t {
    let r0: uint8x8_t;
    unsafe { asm!("fmov d0, d0", "tbl v0.8b, {{ v0.16b }}, v1.8b", inlateout("v0") a => r0, inlateout("v1") b => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vtbl2_p8(a: poly8x8x2_t, b: uint8x8_t) -> poly8x8_t {
    let r0: poly8x8_t;
    unsafe { asm!("mov v0.d[1], v1.d[0]", "tbl v0.8b, {{ v0.16b }}, v2.8b", inlateout("v0") a.0 => r0, inlateout("v1") a.1 => _, inlateout("v2") b => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vtbl2_s8(a: int8x8x2_t, b: int8x8_t) -> int8x8_t {
    let r0: int8x8_t;
    unsafe { asm!("mov v0.d[1], v1.d[0]", "tbl v0.8b, {{ v0.16b }}, v2.8b", inlateout("v0") a.0 => r0, inlateout("v1") a.1 => _, inlateout("v2") b => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vtbl2_u8(a: uint8x8x2_t, b: uint8x8_t) -> uint8x8_t {
    let r0: uint8x8_t;
    unsafe { asm!("mov v0.d[1], v1.d[0]", "tbl v0.8b, {{ v0.16b }}, v2.8b", inlateout("v0") a.0 => r0, inlateout("v1") a.1 => _, inlateout("v2") b => _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vtbl3_p8(a: poly8x8x3_t, b: uint8x8_t) -> poly8x8_t {
    let r0: poly8x8_t;
    unsafe { asm!("fmov d4, d0", "mov v4.d[1], v1.d[0]", "fmov d5, d2", "tbl v0.8b, {{ v4.16b, v5.16b }}, v3.8b", inlateout("v0") a.0 => r0, inlateout("v1") a.1 => _, inlateout("v2") a.2 => _, inlateout("v3") b => _, out("v4") _, out("v5") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vtbl3_s8(a: int8x8x3_t, b: int8x8_t) -> int8x8_t {
    let r0: int8x8_t;
    unsafe { asm!("fmov d4, d0", "mov v4.d[1], v1.d[0]", "fmov d5, d2", "tbl v0.8b, {{ v4.16b, v5.16b }}, v3.8b", inlateout("v0") a.0 => r0, inlateout("v1") a.1 => _, inlateout("v2") a.2 => _, inlateout("v3") b => _, out("v4") _, out("v5") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vtbl3_u8(a: uint8x8x3_t, b: uint8x8_t) -> uint8x8_t {
    let r0: uint8x8_t;
    unsafe { asm!("fmov d4, d0", "mov v4.d[1], v1.d[0]", "fmov d5, d2", "tbl v0.8b, {{ v4.16b, v5.16b }}, v3.8b", inlateout("v0") a.0 => r0, inlateout("v1") a.1 => _, inlateout("v2") a.2 => _, inlateout("v3") b => _, out("v4") _, out("v5") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vtbl4_p8(a: poly8x8x4_t, b: uint8x8_t) -> poly8x8_t {
    let r0: poly8x8_t;
    unsafe { asm!("fmov d6, d2", "fmov d5, d0", "mov v5.d[1], v1.d[0]", "mov v6.d[1], v3.d[0]", "tbl v0.8b, {{ v5.16b, v6.16b }}, v4.8b", inlateout("v0") a.0 => r0, inlateout("v1") a.1 => _, inlateout("v2") a.2 => _, inlateout("v3") a.3 => _, inlateout("v4") b => _, out("v5") _, out("v6") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vtbl4_s8(a: int8x8x4_t, b: int8x8_t) -> int8x8_t {
    let r0: int8x8_t;
    unsafe { asm!("fmov d6, d2", "fmov d5, d0", "mov v5.d[1], v1.d[0]", "mov v6.d[1], v3.d[0]", "tbl v0.8b, {{ v5.16b, v6.16b }}, v4.8b", inlateout("v0") a.0 => r0, inlateout("v1") a.1 => _, inlateout("v2") a.2 => _, inlateout("v3") a.3 => _, inlateout("v4") b => _, out("v5") _, out("v6") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vtbl4_u8(a: uint8x8x4_t, b: uint8x8_t) -> uint8x8_t {
    let r0: uint8x8_t;
    unsafe { asm!("fmov d6, d2", "fmov d5, d0", "mov v5.d[1], v1.d[0]", "mov v6.d[1], v3.d[0]", "tbl v0.8b, {{ v5.16b, v6.16b }}, v4.8b", inlateout("v0") a.0 => r0, inlateout("v1") a.1 => _, inlateout("v2") a.2 => _, inlateout("v3") a.3 => _, inlateout("v4") b => _, out("v5") _, out("v6") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vtbx1_p8(a: poly8x8_t, b: poly8x8_t, c: uint8x8_t) -> poly8x8_t {
    let r0: poly8x8_t;
    unsafe { asm!("fmov d1, d1", "fmov d4, d0", "movi v3.8b, #8", "tbx v4.8b, {{ v1.16b }}, v2.8b", "cmhi v1.8b, v3.8b, v2.8b", "bit v0.8b, v4.8b, v1.8b", inlateout("v0") a => r0, inlateout("v1") b => _, inlateout("v2") c => _, out("v3") _, out("v4") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vtbx1_s8(a: int8x8_t, b: int8x8_t, c: int8x8_t) -> int8x8_t {
    let r0: int8x8_t;
    unsafe { asm!("fmov d1, d1", "fmov d4, d0", "movi v3.8b, #8", "tbx v4.8b, {{ v1.16b }}, v2.8b", "cmgt v1.8b, v3.8b, v2.8b", "bit v0.8b, v4.8b, v1.8b", inlateout("v0") a => r0, inlateout("v1") b => _, inlateout("v2") c => _, out("v3") _, out("v4") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vtbx1_u8(a: uint8x8_t, b: uint8x8_t, c: uint8x8_t) -> uint8x8_t {
    let r0: uint8x8_t;
    unsafe { asm!("fmov d1, d1", "fmov d4, d0", "movi v3.8b, #8", "tbx v4.8b, {{ v1.16b }}, v2.8b", "cmhi v1.8b, v3.8b, v2.8b", "bit v0.8b, v4.8b, v1.8b", inlateout("v0") a => r0, inlateout("v1") b => _, inlateout("v2") c => _, out("v3") _, out("v4") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vtbx2_p8(a: poly8x8_t, b: poly8x8x2_t, c: uint8x8_t) -> poly8x8_t {
    let r0: poly8x8_t;
    unsafe { asm!("fmov d4, d0", "mov v1.d[1], v2.d[0]", "movi v2.8b, #16", "tbx v4.8b, {{ v1.16b }}, v3.8b", "cmhi v1.8b, v2.8b, v3.8b", "bit v0.8b, v4.8b, v1.8b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") c => _, out("v4") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vtbx2_s8(a: int8x8_t, b: int8x8x2_t, c: int8x8_t) -> int8x8_t {
    let r0: int8x8_t;
    unsafe { asm!("fmov d4, d0", "mov v1.d[1], v2.d[0]", "movi v2.8b, #16", "tbx v4.8b, {{ v1.16b }}, v3.8b", "cmgt v1.8b, v2.8b, v3.8b", "bit v0.8b, v4.8b, v1.8b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") c => _, out("v4") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vtbx2_u8(a: uint8x8_t, b: uint8x8x2_t, c: uint8x8_t) -> uint8x8_t {
    let r0: uint8x8_t;
    unsafe { asm!("fmov d4, d0", "mov v1.d[1], v2.d[0]", "movi v2.8b, #16", "tbx v4.8b, {{ v1.16b }}, v3.8b", "cmhi v1.8b, v2.8b, v3.8b", "bit v0.8b, v4.8b, v1.8b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") c => _, out("v4") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vtbx3_p8(a: poly8x8_t, b: poly8x8x3_t, c: uint8x8_t) -> poly8x8_t {
    let r0: poly8x8_t;
    unsafe { asm!("fmov d5, d1", "movi v1.8b, #24", "mov v5.d[1], v2.d[0]", "fmov d2, d0", "cmhi v1.8b, v1.8b, v4.8b", "fmov d6, d3", "tbx v2.8b, {{ v5.16b, v6.16b }}, v4.8b", "bit v0.8b, v2.8b, v1.8b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") b.2 => _, inlateout("v4") c => _, out("v5") _, out("v6") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vtbx3_s8(a: int8x8_t, b: int8x8x3_t, c: int8x8_t) -> int8x8_t {
    let r0: int8x8_t;
    unsafe { asm!("fmov d5, d1", "movi v1.8b, #24", "mov v5.d[1], v2.d[0]", "fmov d2, d0", "cmgt v1.8b, v1.8b, v4.8b", "fmov d6, d3", "tbx v2.8b, {{ v5.16b, v6.16b }}, v4.8b", "bit v0.8b, v2.8b, v1.8b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") b.2 => _, inlateout("v4") c => _, out("v5") _, out("v6") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vtbx3_u8(a: uint8x8_t, b: uint8x8x3_t, c: uint8x8_t) -> uint8x8_t {
    let r0: uint8x8_t;
    unsafe { asm!("fmov d5, d1", "movi v1.8b, #24", "mov v5.d[1], v2.d[0]", "fmov d2, d0", "cmhi v1.8b, v1.8b, v4.8b", "fmov d6, d3", "tbx v2.8b, {{ v5.16b, v6.16b }}, v4.8b", "bit v0.8b, v2.8b, v1.8b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") b.2 => _, inlateout("v4") c => _, out("v5") _, out("v6") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vtbx4_p8(a: poly8x8_t, b: poly8x8x4_t, c: uint8x8_t) -> poly8x8_t {
    let r0: poly8x8_t;
    unsafe { asm!("fmov d7, d3", "fmov d6, d1", "movi v1.8b, #32", "mov v6.d[1], v2.d[0]", "fmov d2, d0", "cmhi v1.8b, v1.8b, v5.8b", "mov v7.d[1], v4.d[0]", "tbx v2.8b, {{ v6.16b, v7.16b }}, v5.8b", "bit v0.8b, v2.8b, v1.8b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") b.2 => _, inlateout("v4") b.3 => _, inlateout("v5") c => _, out("v6") _, out("v7") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vtbx4_s8(a: int8x8_t, b: int8x8x4_t, c: int8x8_t) -> int8x8_t {
    let r0: int8x8_t;
    unsafe { asm!("fmov d7, d3", "fmov d6, d1", "movi v1.8b, #32", "mov v7.d[1], v4.d[0]", "mov v6.d[1], v2.d[0]", "fmov d2, d0", "cmgt v1.8b, v1.8b, v5.8b", "tbx v2.8b, {{ v6.16b, v7.16b }}, v5.8b", "bit v0.8b, v2.8b, v1.8b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") b.2 => _, inlateout("v4") b.3 => _, inlateout("v5") c => _, out("v6") _, out("v7") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vtbx4_u8(a: uint8x8_t, b: uint8x8x4_t, c: uint8x8_t) -> uint8x8_t {
    let r0: uint8x8_t;
    unsafe { asm!("fmov d7, d3", "fmov d6, d1", "movi v1.8b, #32", "mov v6.d[1], v2.d[0]", "fmov d2, d0", "cmhi v1.8b, v1.8b, v5.8b", "mov v7.d[1], v4.d[0]", "tbx v2.8b, {{ v6.16b, v7.16b }}, v5.8b", "bit v0.8b, v2.8b, v1.8b", inlateout("v0") a => r0, inlateout("v1") b.0 => _, inlateout("v2") b.1 => _, inlateout("v3") b.2 => _, inlateout("v4") b.3 => _, inlateout("v5") c => _, out("v6") _, out("v7") _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "trn1 {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vtrn1_f16(a: float16x4_t, b: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vtrn1_f32(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn1 {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vtrn1_p16(a: poly16x4_t, b: poly16x4_t) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn1 {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vtrn1_p8(a: poly8x8_t, b: poly8x8_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn1 {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vtrn1_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vtrn1_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn1 {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vtrn1_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn1 {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vtrn1_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vtrn1_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn1 {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vtrn1_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "trn1 {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vtrn1q_f16(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn1 {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vtrn1q_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vtrn1q_f64(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn1 {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vtrn1q_p16(a: poly16x8_t, b: poly16x8_t) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vtrn1q_p64(a: poly64x2_t, b: poly64x2_t) -> poly64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn1 {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vtrn1q_p8(a: poly8x16_t, b: poly8x16_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn1 {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vtrn1q_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn1 {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vtrn1q_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vtrn1q_s64(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn1 {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vtrn1q_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn1 {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vtrn1q_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn1 {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vtrn1q_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vtrn1q_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn1 {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vtrn1q_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "trn2 {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vtrn2_f16(a: float16x4_t, b: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vtrn2_f32(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn2 {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vtrn2_p16(a: poly16x4_t, b: poly16x4_t) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn2 {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vtrn2_p8(a: poly8x8_t, b: poly8x8_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn2 {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vtrn2_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vtrn2_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn2 {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vtrn2_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn2 {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vtrn2_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vtrn2_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn2 {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vtrn2_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "trn2 {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vtrn2q_f16(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn2 {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vtrn2q_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vtrn2q_f64(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn2 {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vtrn2q_p16(a: poly16x8_t, b: poly16x8_t) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vtrn2q_p64(a: poly64x2_t, b: poly64x2_t) -> poly64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn2 {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vtrn2q_p8(a: poly8x16_t, b: poly8x16_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn2 {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vtrn2q_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn2 {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vtrn2q_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vtrn2q_s64(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn2 {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vtrn2q_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn2 {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vtrn2q_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn2 {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vtrn2q_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vtrn2q_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "trn2 {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vtrn2q_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon,fp16")]
pub fn vtrn_f16(a: float16x4_t, b: float16x4_t) -> float16x4x2_t {
    let r0: float16x4_t;
    let r1: float16x4_t;
    unsafe { asm!("trn1 {v2:v}.4h, {v0:v}.4h, {v1:v}.4h", "trn2 {v1:v}.4h, {v0:v}.4h, {v1:v}.4h", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    float16x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vtrn_f32(a: float32x2_t, b: float32x2_t) -> float32x2x2_t {
    let r0: float32x2_t;
    let r1: float32x2_t;
    unsafe { asm!("zip1 {v2:v}.2s, {v0:v}.2s, {v1:v}.2s", "zip2 {v1:v}.2s, {v0:v}.2s, {v1:v}.2s", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    float32x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vtrn_p16(a: poly16x4_t, b: poly16x4_t) -> poly16x4x2_t {
    let r0: poly16x4_t;
    let r1: poly16x4_t;
    unsafe { asm!("trn1 {v2:v}.4h, {v0:v}.4h, {v1:v}.4h", "trn2 {v1:v}.4h, {v0:v}.4h, {v1:v}.4h", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    poly16x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vtrn_p8(a: poly8x8_t, b: poly8x8_t) -> poly8x8x2_t {
    let r0: poly8x8_t;
    let r1: poly8x8_t;
    unsafe { asm!("trn1 {v2:v}.8b, {v0:v}.8b, {v1:v}.8b", "trn2 {v1:v}.8b, {v0:v}.8b, {v1:v}.8b", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    poly8x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vtrn_s16(a: int16x4_t, b: int16x4_t) -> int16x4x2_t {
    let r0: int16x4_t;
    let r1: int16x4_t;
    unsafe { asm!("trn1 {v2:v}.4h, {v0:v}.4h, {v1:v}.4h", "trn2 {v1:v}.4h, {v0:v}.4h, {v1:v}.4h", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    int16x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vtrn_s32(a: int32x2_t, b: int32x2_t) -> int32x2x2_t {
    let r0: int32x2_t;
    let r1: int32x2_t;
    unsafe { asm!("zip1 {v2:v}.2s, {v0:v}.2s, {v1:v}.2s", "zip2 {v1:v}.2s, {v0:v}.2s, {v1:v}.2s", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    int32x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vtrn_s8(a: int8x8_t, b: int8x8_t) -> int8x8x2_t {
    let r0: int8x8_t;
    let r1: int8x8_t;
    unsafe { asm!("trn1 {v2:v}.8b, {v0:v}.8b, {v1:v}.8b", "trn2 {v1:v}.8b, {v0:v}.8b, {v1:v}.8b", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    int8x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vtrn_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4x2_t {
    let r0: uint16x4_t;
    let r1: uint16x4_t;
    unsafe { asm!("trn1 {v2:v}.4h, {v0:v}.4h, {v1:v}.4h", "trn2 {v1:v}.4h, {v0:v}.4h, {v1:v}.4h", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    uint16x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vtrn_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2x2_t {
    let r0: uint32x2_t;
    let r1: uint32x2_t;
    unsafe { asm!("zip1 {v2:v}.2s, {v0:v}.2s, {v1:v}.2s", "zip2 {v1:v}.2s, {v0:v}.2s, {v1:v}.2s", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    uint32x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vtrn_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8x2_t {
    let r0: uint8x8_t;
    let r1: uint8x8_t;
    unsafe { asm!("trn1 {v2:v}.8b, {v0:v}.8b, {v1:v}.8b", "trn2 {v1:v}.8b, {v0:v}.8b, {v1:v}.8b", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    uint8x8x2_t(r0, r1)
}

#[target_feature(enable = "neon,fp16")]
pub fn vtrnq_f16(a: float16x8_t, b: float16x8_t) -> float16x8x2_t {
    let r0: float16x8_t;
    let r1: float16x8_t;
    unsafe { asm!("trn1 {v2:v}.8h, {v0:v}.8h, {v1:v}.8h", "trn2 {v1:v}.8h, {v0:v}.8h, {v1:v}.8h", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    float16x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vtrnq_f32(a: float32x4_t, b: float32x4_t) -> float32x4x2_t {
    let r0: float32x4_t;
    let r1: float32x4_t;
    unsafe { asm!("trn1 {v2:v}.4s, {v0:v}.4s, {v1:v}.4s", "trn2 {v1:v}.4s, {v0:v}.4s, {v1:v}.4s", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    float32x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vtrnq_p16(a: poly16x8_t, b: poly16x8_t) -> poly16x8x2_t {
    let r0: poly16x8_t;
    let r1: poly16x8_t;
    unsafe { asm!("trn1 {v2:v}.8h, {v0:v}.8h, {v1:v}.8h", "trn2 {v1:v}.8h, {v0:v}.8h, {v1:v}.8h", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    poly16x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vtrnq_p8(a: poly8x16_t, b: poly8x16_t) -> poly8x16x2_t {
    let r0: poly8x16_t;
    let r1: poly8x16_t;
    unsafe { asm!("trn1 {v2:v}.16b, {v0:v}.16b, {v1:v}.16b", "trn2 {v1:v}.16b, {v0:v}.16b, {v1:v}.16b", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    poly8x16x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vtrnq_s16(a: int16x8_t, b: int16x8_t) -> int16x8x2_t {
    let r0: int16x8_t;
    let r1: int16x8_t;
    unsafe { asm!("trn1 {v2:v}.8h, {v0:v}.8h, {v1:v}.8h", "trn2 {v1:v}.8h, {v0:v}.8h, {v1:v}.8h", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    int16x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vtrnq_s32(a: int32x4_t, b: int32x4_t) -> int32x4x2_t {
    let r0: int32x4_t;
    let r1: int32x4_t;
    unsafe { asm!("trn1 {v2:v}.4s, {v0:v}.4s, {v1:v}.4s", "trn2 {v1:v}.4s, {v0:v}.4s, {v1:v}.4s", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    int32x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vtrnq_s8(a: int8x16_t, b: int8x16_t) -> int8x16x2_t {
    let r0: int8x16_t;
    let r1: int8x16_t;
    unsafe { asm!("trn1 {v2:v}.16b, {v0:v}.16b, {v1:v}.16b", "trn2 {v1:v}.16b, {v0:v}.16b, {v1:v}.16b", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    int8x16x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vtrnq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8x2_t {
    let r0: uint16x8_t;
    let r1: uint16x8_t;
    unsafe { asm!("trn1 {v2:v}.8h, {v0:v}.8h, {v1:v}.8h", "trn2 {v1:v}.8h, {v0:v}.8h, {v1:v}.8h", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    uint16x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vtrnq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4x2_t {
    let r0: uint32x4_t;
    let r1: uint32x4_t;
    unsafe { asm!("trn1 {v2:v}.4s, {v0:v}.4s, {v1:v}.4s", "trn2 {v1:v}.4s, {v0:v}.4s, {v1:v}.4s", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    uint32x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vtrnq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16x2_t {
    let r0: uint8x16_t;
    let r1: uint8x16_t;
    unsafe { asm!("trn1 {v2:v}.16b, {v0:v}.16b, {v1:v}.16b", "trn2 {v1:v}.16b, {v0:v}.16b, {v1:v}.16b", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    uint8x16x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmtst {r:v}.4h, {b:v}.4h, {a:v}.4h"]
pub fn vtst_p16(a: poly16x4_t, b: poly16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmtst {r:d}, {b:d}, {a:d}"]
pub fn vtst_p64(a: poly64x1_t, b: poly64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmtst {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vtst_p8(a: poly8x8_t, b: poly8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmtst {r:v}.4h, {b:v}.4h, {a:v}.4h"]
pub fn vtst_s16(a: int16x4_t, b: int16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmtst {r:v}.2s, {b:v}.2s, {a:v}.2s"]
pub fn vtst_s32(a: int32x2_t, b: int32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmtst {r:d}, {b:d}, {a:d}"]
pub fn vtst_s64(a: int64x1_t, b: int64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmtst {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vtst_s8(a: int8x8_t, b: int8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmtst {r:v}.4h, {b:v}.4h, {a:v}.4h"]
pub fn vtst_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmtst {r:v}.2s, {b:v}.2s, {a:v}.2s"]
pub fn vtst_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmtst {r:d}, {b:d}, {a:d}"]
pub fn vtst_u64(a: uint64x1_t, b: uint64x1_t) -> uint64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmtst {r:v}.8b, {b:v}.8b, {a:v}.8b"]
pub fn vtst_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon")]
pub fn vtstd_s64(a: i64, b: i64) -> u64 {
    let r0: u64;
    unsafe { asm!("tst {x1:x}, {x0:x}", "csetm {x0:x}, ne", x0 = inlateout(reg) a as u64 => r0, x1 = inlateout(reg) b => _, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vtstd_u64(a: u64, b: u64) -> u64 {
    let r0: u64;
    unsafe { asm!("tst {x1:x}, {x0:x}", "csetm {x0:x}, ne", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, options(pure, nomem, nostack)) };
    r0
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmtst {r:v}.8h, {b:v}.8h, {a:v}.8h"]
pub fn vtstq_p16(a: poly16x8_t, b: poly16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmtst {r:v}.2d, {b:v}.2d, {a:v}.2d"]
pub fn vtstq_p64(a: poly64x2_t, b: poly64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmtst {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vtstq_p8(a: poly8x16_t, b: poly8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmtst {r:v}.8h, {b:v}.8h, {a:v}.8h"]
pub fn vtstq_s16(a: int16x8_t, b: int16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmtst {r:v}.4s, {b:v}.4s, {a:v}.4s"]
pub fn vtstq_s32(a: int32x4_t, b: int32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmtst {r:v}.2d, {b:v}.2d, {a:v}.2d"]
pub fn vtstq_s64(a: int64x2_t, b: int64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmtst {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vtstq_s8(a: int8x16_t, b: int8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmtst {r:v}.8h, {b:v}.8h, {a:v}.8h"]
pub fn vtstq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmtst {r:v}.4s, {b:v}.4s, {a:v}.4s"]
pub fn vtstq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmtst {r:v}.2d, {b:v}.2d, {a:v}.2d"]
pub fn vtstq_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "cmtst {r:v}.16b, {b:v}.16b, {a:v}.16b"]
pub fn vtstq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "suqadd {a:v}.4h, {b:v}.4h"]
pub fn vuqadd_s16(a: int16x4_t, b: uint16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "suqadd {a:v}.2s, {b:v}.2s"]
pub fn vuqadd_s32(a: int32x2_t, b: uint32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "suqadd {a:d}, {b:d}"]
pub fn vuqadd_s64(a: int64x1_t, b: uint64x1_t) -> int64x1_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "suqadd {a:v}.8b, {b:v}.8b"]
pub fn vuqadd_s8(a: int8x8_t, b: uint8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
pub fn vuqaddb_s8(a: i8, b: u8) -> i8 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.8b, {x0:w}", "dup {v1:v}.8b, {x1:w}", "suqadd {v0:v}.8b, {v1:v}.8b", "smov {x0:w}, {v0:v}.b[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i8
}

#[target_feature(enable = "neon")]
pub fn vuqaddd_s64(a: i64, b: u64) -> i64 {
    let r0: i64;
    unsafe { asm!("fmov {v0:d}, {x1:x}", "fmov {v1:d}, {x0:x}", "suqadd {v1:d}, {v0:d}", "fmov {x0:x}, {v1:d}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon")]
pub fn vuqaddh_s16(a: i16, b: u16) -> i16 {
    let r0: u32;
    unsafe { asm!("dup {v0:v}.4h, {x0:w}", "dup {v1:v}.4h, {x1:w}", "suqadd {v0:v}.4h, {v1:v}.4h", "smov {x0:w}, {v0:v}.h[0]", x0 = inlateout(reg) a as u32 => r0, x1 = inlateout(reg) b as u32 => _, v0 = out(vreg_low16) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0 as i16
}

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "suqadd {a:v}.8h, {b:v}.8h"]
pub fn vuqaddq_s16(a: int16x8_t, b: uint16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "suqadd {a:v}.4s, {b:v}.4s"]
pub fn vuqaddq_s32(a: int32x4_t, b: uint32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "suqadd {a:v}.2d, {b:v}.2d"]
pub fn vuqaddq_s64(a: int64x2_t, b: uint64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "suqadd {a:v}.16b, {b:v}.16b"]
pub fn vuqaddq_s8(a: int8x16_t, b: uint8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
pub fn vuqadds_s32(a: i32, b: u32) -> i32 {
    let r0: i32;
    unsafe { asm!("fmov {v0:s}, {x1:w}", "fmov {v1:s}, {x0:w}", "suqadd {v1:s}, {v0:s}", "fmov {x0:w}, {v1:s}", x0 = inlateout(reg) a => r0, x1 = inlateout(reg) b => _, v0 = out(vreg) _, v1 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    r0
}

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "uzp1 {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vuzp1_f16(a: float16x4_t, b: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vuzp1_f32(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp1 {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vuzp1_p16(a: poly16x4_t, b: poly16x4_t) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp1 {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vuzp1_p8(a: poly8x8_t, b: poly8x8_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp1 {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vuzp1_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vuzp1_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp1 {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vuzp1_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp1 {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vuzp1_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vuzp1_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp1 {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vuzp1_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "uzp1 {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vuzp1q_f16(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp1 {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vuzp1q_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vuzp1q_f64(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp1 {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vuzp1q_p16(a: poly16x8_t, b: poly16x8_t) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vuzp1q_p64(a: poly64x2_t, b: poly64x2_t) -> poly64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp1 {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vuzp1q_p8(a: poly8x16_t, b: poly8x16_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp1 {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vuzp1q_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp1 {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vuzp1q_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vuzp1q_s64(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp1 {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vuzp1q_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp1 {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vuzp1q_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp1 {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vuzp1q_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vuzp1q_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp1 {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vuzp1q_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "uzp2 {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vuzp2_f16(a: float16x4_t, b: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vuzp2_f32(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp2 {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vuzp2_p16(a: poly16x4_t, b: poly16x4_t) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp2 {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vuzp2_p8(a: poly8x8_t, b: poly8x8_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp2 {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vuzp2_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vuzp2_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp2 {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vuzp2_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp2 {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vuzp2_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vuzp2_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp2 {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vuzp2_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "uzp2 {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vuzp2q_f16(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp2 {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vuzp2q_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vuzp2q_f64(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp2 {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vuzp2q_p16(a: poly16x8_t, b: poly16x8_t) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vuzp2q_p64(a: poly64x2_t, b: poly64x2_t) -> poly64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp2 {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vuzp2q_p8(a: poly8x16_t, b: poly8x16_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp2 {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vuzp2q_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp2 {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vuzp2q_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vuzp2q_s64(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp2 {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vuzp2q_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp2 {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vuzp2q_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp2 {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vuzp2q_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vuzp2q_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "uzp2 {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vuzp2q_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon,fp16")]
pub fn vuzp_f16(a: float16x4_t, b: float16x4_t) -> float16x4x2_t {
    let r0: float16x4_t;
    let r1: float16x4_t;
    unsafe { asm!("uzp1 {v2:v}.4h, {v0:v}.4h, {v1:v}.4h", "uzp2 {v1:v}.4h, {v0:v}.4h, {v1:v}.4h", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    float16x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vuzp_f32(a: float32x2_t, b: float32x2_t) -> float32x2x2_t {
    let r0: float32x2_t;
    let r1: float32x2_t;
    unsafe { asm!("zip1 {v2:v}.2s, {v0:v}.2s, {v1:v}.2s", "zip2 {v1:v}.2s, {v0:v}.2s, {v1:v}.2s", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    float32x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vuzp_p16(a: poly16x4_t, b: poly16x4_t) -> poly16x4x2_t {
    let r0: poly16x4_t;
    let r1: poly16x4_t;
    unsafe { asm!("uzp1 {v2:v}.4h, {v0:v}.4h, {v1:v}.4h", "uzp2 {v1:v}.4h, {v0:v}.4h, {v1:v}.4h", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    poly16x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vuzp_p8(a: poly8x8_t, b: poly8x8_t) -> poly8x8x2_t {
    let r0: poly8x8_t;
    let r1: poly8x8_t;
    unsafe { asm!("uzp1 {v2:v}.8b, {v0:v}.8b, {v1:v}.8b", "uzp2 {v1:v}.8b, {v0:v}.8b, {v1:v}.8b", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    poly8x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vuzp_s16(a: int16x4_t, b: int16x4_t) -> int16x4x2_t {
    let r0: int16x4_t;
    let r1: int16x4_t;
    unsafe { asm!("uzp1 {v2:v}.4h, {v0:v}.4h, {v1:v}.4h", "uzp2 {v1:v}.4h, {v0:v}.4h, {v1:v}.4h", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    int16x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vuzp_s32(a: int32x2_t, b: int32x2_t) -> int32x2x2_t {
    let r0: int32x2_t;
    let r1: int32x2_t;
    unsafe { asm!("zip1 {v2:v}.2s, {v0:v}.2s, {v1:v}.2s", "zip2 {v1:v}.2s, {v0:v}.2s, {v1:v}.2s", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    int32x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vuzp_s8(a: int8x8_t, b: int8x8_t) -> int8x8x2_t {
    let r0: int8x8_t;
    let r1: int8x8_t;
    unsafe { asm!("uzp1 {v2:v}.8b, {v0:v}.8b, {v1:v}.8b", "uzp2 {v1:v}.8b, {v0:v}.8b, {v1:v}.8b", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    int8x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vuzp_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4x2_t {
    let r0: uint16x4_t;
    let r1: uint16x4_t;
    unsafe { asm!("uzp1 {v2:v}.4h, {v0:v}.4h, {v1:v}.4h", "uzp2 {v1:v}.4h, {v0:v}.4h, {v1:v}.4h", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    uint16x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vuzp_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2x2_t {
    let r0: uint32x2_t;
    let r1: uint32x2_t;
    unsafe { asm!("zip1 {v2:v}.2s, {v0:v}.2s, {v1:v}.2s", "zip2 {v1:v}.2s, {v0:v}.2s, {v1:v}.2s", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    uint32x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vuzp_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8x2_t {
    let r0: uint8x8_t;
    let r1: uint8x8_t;
    unsafe { asm!("uzp1 {v2:v}.8b, {v0:v}.8b, {v1:v}.8b", "uzp2 {v1:v}.8b, {v0:v}.8b, {v1:v}.8b", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    uint8x8x2_t(r0, r1)
}

#[target_feature(enable = "neon,fp16")]
pub fn vuzpq_f16(a: float16x8_t, b: float16x8_t) -> float16x8x2_t {
    let r0: float16x8_t;
    let r1: float16x8_t;
    unsafe { asm!("uzp1 {v2:v}.8h, {v0:v}.8h, {v1:v}.8h", "uzp2 {v1:v}.8h, {v0:v}.8h, {v1:v}.8h", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    float16x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vuzpq_f32(a: float32x4_t, b: float32x4_t) -> float32x4x2_t {
    let r0: float32x4_t;
    let r1: float32x4_t;
    unsafe { asm!("uzp1 {v2:v}.4s, {v0:v}.4s, {v1:v}.4s", "uzp2 {v1:v}.4s, {v0:v}.4s, {v1:v}.4s", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    float32x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vuzpq_p16(a: poly16x8_t, b: poly16x8_t) -> poly16x8x2_t {
    let r0: poly16x8_t;
    let r1: poly16x8_t;
    unsafe { asm!("uzp1 {v2:v}.8h, {v0:v}.8h, {v1:v}.8h", "uzp2 {v1:v}.8h, {v0:v}.8h, {v1:v}.8h", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    poly16x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vuzpq_p8(a: poly8x16_t, b: poly8x16_t) -> poly8x16x2_t {
    let r0: poly8x16_t;
    let r1: poly8x16_t;
    unsafe { asm!("uzp1 {v2:v}.16b, {v0:v}.16b, {v1:v}.16b", "uzp2 {v1:v}.16b, {v0:v}.16b, {v1:v}.16b", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    poly8x16x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vuzpq_s16(a: int16x8_t, b: int16x8_t) -> int16x8x2_t {
    let r0: int16x8_t;
    let r1: int16x8_t;
    unsafe { asm!("uzp1 {v2:v}.8h, {v0:v}.8h, {v1:v}.8h", "uzp2 {v1:v}.8h, {v0:v}.8h, {v1:v}.8h", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    int16x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vuzpq_s32(a: int32x4_t, b: int32x4_t) -> int32x4x2_t {
    let r0: int32x4_t;
    let r1: int32x4_t;
    unsafe { asm!("uzp1 {v2:v}.4s, {v0:v}.4s, {v1:v}.4s", "uzp2 {v1:v}.4s, {v0:v}.4s, {v1:v}.4s", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    int32x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vuzpq_s8(a: int8x16_t, b: int8x16_t) -> int8x16x2_t {
    let r0: int8x16_t;
    let r1: int8x16_t;
    unsafe { asm!("uzp1 {v2:v}.16b, {v0:v}.16b, {v1:v}.16b", "uzp2 {v1:v}.16b, {v0:v}.16b, {v1:v}.16b", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    int8x16x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vuzpq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8x2_t {
    let r0: uint16x8_t;
    let r1: uint16x8_t;
    unsafe { asm!("uzp1 {v2:v}.8h, {v0:v}.8h, {v1:v}.8h", "uzp2 {v1:v}.8h, {v0:v}.8h, {v1:v}.8h", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    uint16x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vuzpq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4x2_t {
    let r0: uint32x4_t;
    let r1: uint32x4_t;
    unsafe { asm!("uzp1 {v2:v}.4s, {v0:v}.4s, {v1:v}.4s", "uzp2 {v1:v}.4s, {v0:v}.4s, {v1:v}.4s", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    uint32x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vuzpq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16x2_t {
    let r0: uint8x16_t;
    let r1: uint8x16_t;
    unsafe { asm!("uzp1 {v2:v}.16b, {v0:v}.16b, {v1:v}.16b", "uzp2 {v1:v}.16b, {v0:v}.16b, {v1:v}.16b", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    uint8x16x2_t(r0, r1)
}

#[rustc_legacy_const_generics(2)]
#[target_feature(enable = "neon,sha3")]
#[rustc_intrinsic = "xar {r:v}.2d, {a:v}.2d, {b:v}.2d, #{IMM6:0..=63}"]
pub fn vxarq_u64<const IMM6: i32>(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "zip1 {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vzip1_f16(a: float16x4_t, b: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vzip1_f32(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vzip1_p16(a: poly16x4_t, b: poly16x4_t) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vzip1_p8(a: poly8x8_t, b: poly8x8_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vzip1_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vzip1_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vzip1_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vzip1_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vzip1_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vzip1_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "zip1 {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vzip1q_f16(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vzip1q_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vzip1q_f64(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vzip1q_p16(a: poly16x8_t, b: poly16x8_t) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vzip1q_p64(a: poly64x2_t, b: poly64x2_t) -> poly64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vzip1q_p8(a: poly8x16_t, b: poly8x16_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vzip1q_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vzip1q_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vzip1q_s64(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vzip1q_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vzip1q_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vzip1q_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vzip1q_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip1 {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vzip1q_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "zip2 {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vzip2_f16(a: float16x4_t, b: float16x4_t) -> float16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vzip2_f32(a: float32x2_t, b: float32x2_t) -> float32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vzip2_p16(a: poly16x4_t, b: poly16x4_t) -> poly16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vzip2_p8(a: poly8x8_t, b: poly8x8_t) -> poly8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vzip2_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vzip2_s32(a: int32x2_t, b: int32x2_t) -> int32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vzip2_s8(a: int8x8_t, b: int8x8_t) -> int8x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.4h, {a:v}.4h, {b:v}.4h"]
pub fn vzip2_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.2s, {a:v}.2s, {b:v}.2s"]
pub fn vzip2_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.8b, {a:v}.8b, {b:v}.8b"]
pub fn vzip2_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t;

#[target_feature(enable = "neon,fp16")]
#[rustc_intrinsic = "zip2 {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vzip2q_f16(a: float16x8_t, b: float16x8_t) -> float16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vzip2q_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vzip2q_f64(a: float64x2_t, b: float64x2_t) -> float64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vzip2q_p16(a: poly16x8_t, b: poly16x8_t) -> poly16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vzip2q_p64(a: poly64x2_t, b: poly64x2_t) -> poly64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vzip2q_p8(a: poly8x16_t, b: poly8x16_t) -> poly8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vzip2q_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vzip2q_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vzip2q_s64(a: int64x2_t, b: int64x2_t) -> int64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vzip2q_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.8h, {a:v}.8h, {b:v}.8h"]
pub fn vzip2q_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.4s, {a:v}.4s, {b:v}.4s"]
pub fn vzip2q_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.2d, {a:v}.2d, {b:v}.2d"]
pub fn vzip2q_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t;

#[target_feature(enable = "neon")]
#[rustc_intrinsic = "zip2 {r:v}.16b, {a:v}.16b, {b:v}.16b"]
pub fn vzip2q_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t;

#[target_feature(enable = "neon,fp16")]
pub fn vzip_f16(a: float16x4_t, b: float16x4_t) -> float16x4x2_t {
    let r0: float16x4_t;
    let r1: float16x4_t;
    unsafe { asm!("zip1 {v2:v}.4h, {v0:v}.4h, {v1:v}.4h", "zip2 {v1:v}.4h, {v0:v}.4h, {v1:v}.4h", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    float16x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vzip_f32(a: float32x2_t, b: float32x2_t) -> float32x2x2_t {
    let r0: float32x2_t;
    let r1: float32x2_t;
    unsafe { asm!("zip1 {v2:v}.2s, {v0:v}.2s, {v1:v}.2s", "zip2 {v1:v}.2s, {v0:v}.2s, {v1:v}.2s", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    float32x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vzip_p16(a: poly16x4_t, b: poly16x4_t) -> poly16x4x2_t {
    let r0: poly16x4_t;
    let r1: poly16x4_t;
    unsafe { asm!("zip1 {v2:v}.4h, {v0:v}.4h, {v1:v}.4h", "zip2 {v1:v}.4h, {v0:v}.4h, {v1:v}.4h", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    poly16x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vzip_p8(a: poly8x8_t, b: poly8x8_t) -> poly8x8x2_t {
    let r0: poly8x8_t;
    let r1: poly8x8_t;
    unsafe { asm!("zip1 {v2:v}.8b, {v0:v}.8b, {v1:v}.8b", "zip2 {v1:v}.8b, {v0:v}.8b, {v1:v}.8b", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    poly8x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vzip_s16(a: int16x4_t, b: int16x4_t) -> int16x4x2_t {
    let r0: int16x4_t;
    let r1: int16x4_t;
    unsafe { asm!("zip1 {v2:v}.4h, {v0:v}.4h, {v1:v}.4h", "zip2 {v1:v}.4h, {v0:v}.4h, {v1:v}.4h", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    int16x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vzip_s32(a: int32x2_t, b: int32x2_t) -> int32x2x2_t {
    let r0: int32x2_t;
    let r1: int32x2_t;
    unsafe { asm!("zip1 {v2:v}.2s, {v0:v}.2s, {v1:v}.2s", "zip2 {v1:v}.2s, {v0:v}.2s, {v1:v}.2s", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    int32x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vzip_s8(a: int8x8_t, b: int8x8_t) -> int8x8x2_t {
    let r0: int8x8_t;
    let r1: int8x8_t;
    unsafe { asm!("zip1 {v2:v}.8b, {v0:v}.8b, {v1:v}.8b", "zip2 {v1:v}.8b, {v0:v}.8b, {v1:v}.8b", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    int8x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vzip_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4x2_t {
    let r0: uint16x4_t;
    let r1: uint16x4_t;
    unsafe { asm!("zip1 {v2:v}.4h, {v0:v}.4h, {v1:v}.4h", "zip2 {v1:v}.4h, {v0:v}.4h, {v1:v}.4h", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    uint16x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vzip_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2x2_t {
    let r0: uint32x2_t;
    let r1: uint32x2_t;
    unsafe { asm!("zip1 {v2:v}.2s, {v0:v}.2s, {v1:v}.2s", "zip2 {v1:v}.2s, {v0:v}.2s, {v1:v}.2s", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    uint32x2x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vzip_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8x2_t {
    let r0: uint8x8_t;
    let r1: uint8x8_t;
    unsafe { asm!("zip1 {v2:v}.8b, {v0:v}.8b, {v1:v}.8b", "zip2 {v1:v}.8b, {v0:v}.8b, {v1:v}.8b", "fmov {v0:d}, {v2:d}", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    uint8x8x2_t(r0, r1)
}

#[target_feature(enable = "neon,fp16")]
pub fn vzipq_f16(a: float16x8_t, b: float16x8_t) -> float16x8x2_t {
    let r0: float16x8_t;
    let r1: float16x8_t;
    unsafe { asm!("zip1 {v2:v}.8h, {v0:v}.8h, {v1:v}.8h", "zip2 {v1:v}.8h, {v0:v}.8h, {v1:v}.8h", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    float16x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vzipq_f32(a: float32x4_t, b: float32x4_t) -> float32x4x2_t {
    let r0: float32x4_t;
    let r1: float32x4_t;
    unsafe { asm!("zip1 {v2:v}.4s, {v0:v}.4s, {v1:v}.4s", "zip2 {v1:v}.4s, {v0:v}.4s, {v1:v}.4s", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    float32x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vzipq_p16(a: poly16x8_t, b: poly16x8_t) -> poly16x8x2_t {
    let r0: poly16x8_t;
    let r1: poly16x8_t;
    unsafe { asm!("zip1 {v2:v}.8h, {v0:v}.8h, {v1:v}.8h", "zip2 {v1:v}.8h, {v0:v}.8h, {v1:v}.8h", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    poly16x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vzipq_p8(a: poly8x16_t, b: poly8x16_t) -> poly8x16x2_t {
    let r0: poly8x16_t;
    let r1: poly8x16_t;
    unsafe { asm!("zip1 {v2:v}.16b, {v0:v}.16b, {v1:v}.16b", "zip2 {v1:v}.16b, {v0:v}.16b, {v1:v}.16b", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    poly8x16x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vzipq_s16(a: int16x8_t, b: int16x8_t) -> int16x8x2_t {
    let r0: int16x8_t;
    let r1: int16x8_t;
    unsafe { asm!("zip1 {v2:v}.8h, {v0:v}.8h, {v1:v}.8h", "zip2 {v1:v}.8h, {v0:v}.8h, {v1:v}.8h", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    int16x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vzipq_s32(a: int32x4_t, b: int32x4_t) -> int32x4x2_t {
    let r0: int32x4_t;
    let r1: int32x4_t;
    unsafe { asm!("zip1 {v2:v}.4s, {v0:v}.4s, {v1:v}.4s", "zip2 {v1:v}.4s, {v0:v}.4s, {v1:v}.4s", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    int32x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vzipq_s8(a: int8x16_t, b: int8x16_t) -> int8x16x2_t {
    let r0: int8x16_t;
    let r1: int8x16_t;
    unsafe { asm!("zip1 {v2:v}.16b, {v0:v}.16b, {v1:v}.16b", "zip2 {v1:v}.16b, {v0:v}.16b, {v1:v}.16b", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    int8x16x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vzipq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8x2_t {
    let r0: uint16x8_t;
    let r1: uint16x8_t;
    unsafe { asm!("zip1 {v2:v}.8h, {v0:v}.8h, {v1:v}.8h", "zip2 {v1:v}.8h, {v0:v}.8h, {v1:v}.8h", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    uint16x8x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vzipq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4x2_t {
    let r0: uint32x4_t;
    let r1: uint32x4_t;
    unsafe { asm!("zip1 {v2:v}.4s, {v0:v}.4s, {v1:v}.4s", "zip2 {v1:v}.4s, {v0:v}.4s, {v1:v}.4s", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    uint32x4x2_t(r0, r1)
}

#[target_feature(enable = "neon")]
pub fn vzipq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16x2_t {
    let r0: uint8x16_t;
    let r1: uint8x16_t;
    unsafe { asm!("zip1 {v2:v}.16b, {v0:v}.16b, {v1:v}.16b", "zip2 {v1:v}.16b, {v0:v}.16b, {v1:v}.16b", "mov {v0:v}.16b, {v2:v}.16b", v0 = inlateout(vreg) a => r0, v1 = inlateout(vreg) b => r1, v2 = out(vreg) _, options(pure, nomem, nostack, preserves_flags)) };
    uint8x16x2_t(r0, r1)
}
