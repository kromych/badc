#[cfg(not(badc_next))]
pub mod arch {
    pub mod aarch64 {
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct uint8x16_t(pub [u8; 16]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct uint8x8_t(pub [u8; 8]);
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct uint16x8_t(pub [u16; 8]);
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct uint32x4_t(pub [u32; 4]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct uint64x1_t(pub [u64; 1]);
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct uint64x2_t(pub [u64; 2]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct int32x2_t(pub [i32; 2]);
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct int32x4_t(pub [i32; 4]);
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct int64x2_t(pub [i64; 2]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct int8x8_t(pub [i8; 8]);
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct int8x16_t(pub [i8; 16]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct int16x4_t(pub [i16; 4]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct uint16x4_t(pub [u16; 4]);
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct int16x8_t(pub [i16; 8]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct int64x1_t(pub [i64; 1]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct uint32x2_t(pub [u32; 2]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct float32x2_t(pub [f32; 2]);
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct float32x4_t(pub [f32; 4]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct float64x1_t(pub [f64; 1]);
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct float64x2_t(pub [f64; 2]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct poly8x8_t(pub [u8; 8]);
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct poly8x16_t(pub [u8; 16]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct poly16x4_t(pub [u16; 4]);
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct poly16x8_t(pub [u16; 8]);
        #[repr(C, align(8))]
        #[derive(Copy, Clone, Debug)]
        pub struct poly64x1_t(pub [u64; 1]);
        #[repr(C, align(16))]
        #[derive(Copy, Clone, Debug)]
        pub struct poly64x2_t(pub [u64; 2]);
        macro_rules! __neon_tuple_tys {
            ($(($base:ident, $x2:ident, $x3:ident, $x4:ident)),* $(,)?) => {
                $(
                    #[repr(C)]
                    #[derive(Copy, Clone, Debug)]
                    pub struct $x2(pub $base, pub $base);
                    #[repr(C)]
                    #[derive(Copy, Clone, Debug)]
                    pub struct $x3(pub $base, pub $base, pub $base);
                    #[repr(C)]
                    #[derive(Copy, Clone, Debug)]
                    pub struct $x4(pub $base, pub $base, pub $base, pub $base);
                )*
            };
        }
        __neon_tuple_tys!(
            (float32x2_t, float32x2x2_t, float32x2x3_t, float32x2x4_t),
            (float32x4_t, float32x4x2_t, float32x4x3_t, float32x4x4_t),
            (float64x1_t, float64x1x2_t, float64x1x3_t, float64x1x4_t),
            (float64x2_t, float64x2x2_t, float64x2x3_t, float64x2x4_t),
            (int8x8_t, int8x8x2_t, int8x8x3_t, int8x8x4_t),
            (int16x4_t, int16x4x2_t, int16x4x3_t, int16x4x4_t),
            (int16x8_t, int16x8x2_t, int16x8x3_t, int16x8x4_t),
            (int32x2_t, int32x2x2_t, int32x2x3_t, int32x2x4_t),
            (int32x4_t, int32x4x2_t, int32x4x3_t, int32x4x4_t),
            (int64x1_t, int64x1x2_t, int64x1x3_t, int64x1x4_t),
            (int64x2_t, int64x2x2_t, int64x2x3_t, int64x2x4_t),
            (uint16x4_t, uint16x4x2_t, uint16x4x3_t, uint16x4x4_t),
            (uint32x2_t, uint32x2x2_t, uint32x2x3_t, uint32x2x4_t),
            (uint64x1_t, uint64x1x2_t, uint64x1x3_t, uint64x1x4_t),
            (poly8x8_t, poly8x8x2_t, poly8x8x3_t, poly8x8x4_t),
            (poly8x16_t, poly8x16x2_t, poly8x16x3_t, poly8x16x4_t),
            (poly16x4_t, poly16x4x2_t, poly16x4x3_t, poly16x4x4_t),
            (poly16x8_t, poly16x8x2_t, poly16x8x3_t, poly16x8x4_t),
            (poly64x1_t, poly64x1x2_t, poly64x1x3_t, poly64x1x4_t),
            (poly64x2_t, poly64x2x2_t, poly64x2x3_t, poly64x2x4_t),
        );
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint8x16x2_t(pub uint8x16_t, pub uint8x16_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint8x16x3_t(pub uint8x16_t, pub uint8x16_t, pub uint8x16_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint8x16x4_t(pub uint8x16_t, pub uint8x16_t, pub uint8x16_t, pub uint8x16_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint8x8x2_t(pub uint8x8_t, pub uint8x8_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint8x8x3_t(pub uint8x8_t, pub uint8x8_t, pub uint8x8_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint8x8x4_t(pub uint8x8_t, pub uint8x8_t, pub uint8x8_t, pub uint8x8_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct int8x16x2_t(pub int8x16_t, pub int8x16_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct int8x16x3_t(pub int8x16_t, pub int8x16_t, pub int8x16_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct int8x16x4_t(pub int8x16_t, pub int8x16_t, pub int8x16_t, pub int8x16_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint16x8x2_t(pub uint16x8_t, pub uint16x8_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint16x8x3_t(pub uint16x8_t, pub uint16x8_t, pub uint16x8_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint16x8x4_t(pub uint16x8_t, pub uint16x8_t, pub uint16x8_t, pub uint16x8_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint32x4x2_t(pub uint32x4_t, pub uint32x4_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint32x4x3_t(pub uint32x4_t, pub uint32x4_t, pub uint32x4_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint32x4x4_t(pub uint32x4_t, pub uint32x4_t, pub uint32x4_t, pub uint32x4_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint64x2x2_t(pub uint64x2_t, pub uint64x2_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint64x2x3_t(pub uint64x2_t, pub uint64x2_t, pub uint64x2_t);
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct uint64x2x4_t(pub uint64x2_t, pub uint64x2_t, pub uint64x2_t, pub uint64x2_t);

        pub unsafe fn vld1q_u8_x2(ptr: *const u8) -> uint8x16x2_t {
            uint8x16x2_t(vld1q_u8(ptr), vld1q_u8(ptr.add(16)))
        }
        pub unsafe fn vld1q_u8_x3(ptr: *const u8) -> uint8x16x3_t {
            uint8x16x3_t(vld1q_u8(ptr), vld1q_u8(ptr.add(16)), vld1q_u8(ptr.add(32)))
        }
        pub unsafe fn vld1q_u8_x4(ptr: *const u8) -> uint8x16x4_t {
            uint8x16x4_t(vld1q_u8(ptr), vld1q_u8(ptr.add(16)), vld1q_u8(ptr.add(32)), vld1q_u8(ptr.add(48)))
        }
        pub unsafe fn vld4q_u8(ptr: *const u8) -> uint8x16x4_t {
            let mut r0 = [0u8; 16];
            let mut r1 = [0u8; 16];
            let mut r2 = [0u8; 16];
            let mut r3 = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                r0[i] = *ptr.add(i * 4);
                r1[i] = *ptr.add(i * 4 + 1);
                r2[i] = *ptr.add(i * 4 + 2);
                r3[i] = *ptr.add(i * 4 + 3);
                i += 1;
            }
            uint8x16x4_t(uint8x16_t(r0), uint8x16_t(r1), uint8x16_t(r2), uint8x16_t(r3))
        }
        pub unsafe fn vst1q_u8_x2(ptr: *mut u8, a: uint8x16x2_t) {
            vst1q_u8(ptr, a.0);
            vst1q_u8(ptr.add(16), a.1);
        }
        pub unsafe fn vst1q_u8_x3(ptr: *mut u8, a: uint8x16x3_t) {
            vst1q_u8(ptr, a.0);
            vst1q_u8(ptr.add(16), a.1);
            vst1q_u8(ptr.add(32), a.2);
        }
        pub unsafe fn vst1q_u8_x4(ptr: *mut u8, a: uint8x16x4_t) {
            vst1q_u8(ptr, a.0);
            vst1q_u8(ptr.add(16), a.1);
            vst1q_u8(ptr.add(32), a.2);
            vst1q_u8(ptr.add(48), a.3);
        }

        pub unsafe fn vdupq_n_u8(val: u8) -> uint8x16_t {
            uint8x16_t([val; 16])
        }
        #[inline]
        fn __crc32_step(mut crc: u32, byte: u8, poly: u32) -> u32 {
            crc ^= byte as u32;
            let mut i = 0;
            while i < 8 {
                let mask = 0u32.wrapping_sub(crc & 1);
                crc = (crc >> 1) ^ (poly & mask);
                i += 1;
            }
            crc
        }
        pub unsafe fn __crc32b(crc: u32, data: u8) -> u32 {
            __crc32_step(crc, data, 0xEDB8_8320)
        }
        pub unsafe fn __crc32h(crc: u32, data: u16) -> u32 {
            let c = __crc32_step(crc, data as u8, 0xEDB8_8320);
            __crc32_step(c, (data >> 8) as u8, 0xEDB8_8320)
        }
        pub unsafe fn __crc32w(crc: u32, data: u32) -> u32 {
            let c = __crc32h(crc, data as u16);
            __crc32h(c, (data >> 16) as u16)
        }
        pub unsafe fn __crc32d(crc: u32, data: u64) -> u32 {
            let c = __crc32w(crc, data as u32);
            __crc32w(c, (data >> 32) as u32)
        }
        pub unsafe fn __crc32cb(crc: u32, data: u8) -> u32 {
            __crc32_step(crc, data, 0x82F6_3B78)
        }
        pub unsafe fn __crc32ch(crc: u32, data: u16) -> u32 {
            let c = __crc32_step(crc, data as u8, 0x82F6_3B78);
            __crc32_step(c, (data >> 8) as u8, 0x82F6_3B78)
        }
        pub unsafe fn __crc32cw(crc: u32, data: u32) -> u32 {
            let c = __crc32ch(crc, data as u16);
            __crc32ch(c, (data >> 16) as u16)
        }
        pub unsafe fn __crc32cd(crc: u32, data: u64) -> u32 {
            let c = __crc32cw(crc, data as u32);
            __crc32cw(c, (data >> 32) as u32)
        }
        pub unsafe fn vld1q_u8(ptr: *const u8) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = *ptr.add(i);
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vceqq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = if a.0[i] == b.0[i] { 0xFF } else { 0 };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vandq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = a.0[i] & b.0[i];
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vorrq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = a.0[i] | b.0[i];
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vbicq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = a.0[i] & !b.0[i];
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vmvnq_u8(a: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = !a.0[i];
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vcleq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = if a.0[i] <= b.0[i] { 0xff } else { 0 };
                i += 1;
            }
            uint8x16_t(out)
        }
        #[rustc_legacy_const_generics(1)]
        pub unsafe fn vshrq_n_u8<const N: i32>(a: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = a.0[i] >> (N as u32);
                i += 1;
            }
            uint8x16_t(out)
        }
        #[rustc_legacy_const_generics(2)]
        pub unsafe fn vsriq_n_u8<const N: i32>(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mask: u8 = if N <= 0 {
                0
            } else if N >= 8 {
                0xff
            } else {
                0xffu8 << ((8 - N) as u32)
            };
            let shift: u32 = if N < 0 { 0 } else { N as u32 };
            let mut i: usize = 0;
            while i < 16 {
                let lo = if shift >= 8 { 0u8 } else { b.0[i] >> shift };
                out[i] = (a.0[i] & mask) | lo;
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vqtbl1q_u8(t: uint8x16_t, idx: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                let k = idx.0[i] as usize;
                out[i] = if k < 16 { t.0[k] } else { 0 };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vrev16q_u8(a: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = a.0[i + 1];
                out[i + 1] = a.0[i];
                i += 2;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vpmaxq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 8 {
                let x = a.0[i * 2];
                let y = a.0[i * 2 + 1];
                out[i] = if x >= y { x } else { y };
                let u = b.0[i * 2];
                let v = b.0[i * 2 + 1];
                out[8 + i] = if u >= v { u } else { v };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vreinterpretq_u16_u8(a: uint8x16_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = (a.0[i * 2] as u16) | ((a.0[i * 2 + 1] as u16) << 8);
                i += 1;
            }
            uint16x8_t(out)
        }
        #[rustc_legacy_const_generics(1)]
        pub unsafe fn vshrn_n_u16<const N: i32>(a: uint16x8_t) -> uint8x8_t {
            let mut out = [0u8; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = (a.0[i] >> (N as u32)) as u8;
                i += 1;
            }
            uint8x8_t(out)
        }
        pub unsafe fn vreinterpret_u64_u8(a: uint8x8_t) -> uint64x1_t {
            let mut v: u64 = 0;
            let mut i: usize = 0;
            while i < 8 {
                v |= (a.0[i] as u64) << (i * 8);
                i += 1;
            }
            uint64x1_t([v])
        }
        pub unsafe fn vld1_u8(ptr: *const u8) -> uint8x8_t {
            let mut out = [0u8; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = *ptr.add(i);
                i += 1;
            }
            uint8x8_t(out)
        }
        pub unsafe fn vst1_u8(ptr: *mut u8, val: uint8x8_t) {
            let mut i: usize = 0;
            while i < 8 {
                *ptr.add(i) = val.0[i];
                i += 1;
            }
        }
        pub unsafe fn vdup_n_u8(value: u8) -> uint8x8_t {
            uint8x8_t([value; 8])
        }
        pub unsafe fn vceq_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t {
            let mut out = [0u8; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = if a.0[i] == b.0[i] { 0xFF } else { 0 };
                i += 1;
            }
            uint8x8_t(out)
        }
        pub unsafe fn vreinterpret_s8_u8(a: uint8x8_t) -> int8x8_t {
            let mut out = [0i8; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i] as i8;
                i += 1;
            }
            int8x8_t(out)
        }
        pub unsafe fn vreinterpret_u8_s8(a: int8x8_t) -> uint8x8_t {
            let mut out = [0u8; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i] as u8;
                i += 1;
            }
            uint8x8_t(out)
        }
        pub unsafe fn vcltz_s8(a: int8x8_t) -> uint8x8_t {
            let mut out = [0u8; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = if a.0[i] < 0 { 0xFF } else { 0 };
                i += 1;
            }
            uint8x8_t(out)
        }
        pub unsafe fn vcgez_s8(a: int8x8_t) -> uint8x8_t {
            let mut out = [0u8; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = if a.0[i] >= 0 { 0xFF } else { 0 };
                i += 1;
            }
            uint8x8_t(out)
        }
        pub unsafe fn vorr_u8(a: uint8x8_t, b: uint8x8_t) -> uint8x8_t {
            let mut out = [0u8; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i] | b.0[i];
                i += 1;
            }
            uint8x8_t(out)
        }
        pub fn vreinterpretq_u64_u8(a: uint8x16_t) -> uint64x2_t {
            let mut lo: u64 = 0;
            let mut hi: u64 = 0;
            let mut i: usize = 0;
            while i < 8 {
                lo |= (a.0[i] as u64) << (i * 8);
                hi |= (a.0[8 + i] as u64) << (i * 8);
                i += 1;
            }
            uint64x2_t([lo, hi])
        }
        pub fn vreinterpretq_u32_u8(a: uint8x16_t) -> uint32x4_t {
            let mut out = [0u32; 4];
            let mut i: usize = 0;
            while i < 4 {
                let b = i * 4;
                out[i] = (a.0[b] as u32)
                    | ((a.0[b + 1] as u32) << 8)
                    | ((a.0[b + 2] as u32) << 16)
                    | ((a.0[b + 3] as u32) << 24);
                i += 1;
            }
            uint32x4_t(out)
        }
        pub unsafe fn vld1q_u32(ptr: *const u32) -> uint32x4_t {
            uint32x4_t([*ptr, *ptr.add(1), *ptr.add(2), *ptr.add(3)])
        }
        pub unsafe fn vld1q_u64(ptr: *const u64) -> uint64x2_t {
            uint64x2_t([*ptr, *ptr.add(1)])
        }
        pub unsafe fn vst1q_u32(ptr: *mut u32, a: uint32x4_t) {
            *ptr = a.0[0];
            *ptr.add(1) = a.0[1];
            *ptr.add(2) = a.0[2];
            *ptr.add(3) = a.0[3];
        }
        pub unsafe fn vst1q_u64(ptr: *mut u64, a: uint64x2_t) {
            *ptr = a.0[0];
            *ptr.add(1) = a.0[1];
        }
        pub fn vaddq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([
                a.0[0].wrapping_add(b.0[0]),
                a.0[1].wrapping_add(b.0[1]),
                a.0[2].wrapping_add(b.0[2]),
                a.0[3].wrapping_add(b.0[3]),
            ])
        }
        pub unsafe fn vdupq_n_u32(val: u32) -> uint32x4_t {
            uint32x4_t([val, val, val, val])
        }
        #[rustc_legacy_const_generics(1)]
        pub unsafe fn vgetq_lane_u32<const IMM5: i32>(a: uint32x4_t) -> u32 {
            a.0[(IMM5 & 3) as usize]
        }
        pub unsafe fn vsha1h_u32(hash_e: u32) -> u32 {
            hash_e.rotate_left(30)
        }
        pub unsafe fn vsha1cq_u32(hash_abcd: uint32x4_t, mut e: u32, wk: uint32x4_t) -> uint32x4_t {
            let mut abcd = hash_abcd.0;
            let mut i = 0;
            while i < 4 {
                let f = ((abcd[2] ^ abcd[3]) & abcd[1]) ^ abcd[3];
                let t = f
                    .wrapping_add(abcd[0].rotate_left(5))
                    .wrapping_add(e)
                    .wrapping_add(wk.0[i]);
                e = abcd[3];
                abcd[3] = abcd[2];
                abcd[2] = abcd[1].rotate_left(30);
                abcd[1] = abcd[0];
                abcd[0] = t;
                i += 1;
            }
            uint32x4_t(abcd)
        }
        pub unsafe fn vsha1pq_u32(hash_abcd: uint32x4_t, mut e: u32, wk: uint32x4_t) -> uint32x4_t {
            let mut abcd = hash_abcd.0;
            let mut i = 0;
            while i < 4 {
                let f = abcd[1] ^ abcd[2] ^ abcd[3];
                let t = f
                    .wrapping_add(abcd[0].rotate_left(5))
                    .wrapping_add(e)
                    .wrapping_add(wk.0[i]);
                e = abcd[3];
                abcd[3] = abcd[2];
                abcd[2] = abcd[1].rotate_left(30);
                abcd[1] = abcd[0];
                abcd[0] = t;
                i += 1;
            }
            uint32x4_t(abcd)
        }
        pub unsafe fn vsha1mq_u32(hash_abcd: uint32x4_t, mut e: u32, wk: uint32x4_t) -> uint32x4_t {
            let mut abcd = hash_abcd.0;
            let mut i = 0;
            while i < 4 {
                let f = (abcd[1] & abcd[2]) | ((abcd[1] | abcd[2]) & abcd[3]);
                let t = f
                    .wrapping_add(abcd[0].rotate_left(5))
                    .wrapping_add(e)
                    .wrapping_add(wk.0[i]);
                e = abcd[3];
                abcd[3] = abcd[2];
                abcd[2] = abcd[1].rotate_left(30);
                abcd[1] = abcd[0];
                abcd[0] = t;
                i += 1;
            }
            uint32x4_t(abcd)
        }
        pub unsafe fn vsha1su0q_u32(
            w0_3: uint32x4_t,
            w4_7: uint32x4_t,
            w8_11: uint32x4_t,
        ) -> uint32x4_t {
            uint32x4_t([
                w0_3.0[0] ^ w0_3.0[2] ^ w8_11.0[0],
                w0_3.0[1] ^ w0_3.0[3] ^ w8_11.0[1],
                w0_3.0[2] ^ w4_7.0[0] ^ w8_11.0[2],
                w0_3.0[3] ^ w4_7.0[1] ^ w8_11.0[3],
            ])
        }
        pub unsafe fn vsha1su1q_u32(tw0_3: uint32x4_t, w12_15: uint32x4_t) -> uint32x4_t {
            let t0 = (tw0_3.0[0] ^ w12_15.0[1]).rotate_left(1);
            let t1 = (tw0_3.0[1] ^ w12_15.0[2]).rotate_left(1);
            let t2 = (tw0_3.0[2] ^ w12_15.0[3]).rotate_left(1);
            let t3 = (tw0_3.0[3] ^ t0).rotate_left(1);
            uint32x4_t([t0, t1, t2, t3])
        }
        pub fn vaddq_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t {
            uint64x2_t([
                a.0[0].wrapping_add(b.0[0]),
                a.0[1].wrapping_add(b.0[1]),
            ])
        }
        pub unsafe fn veorq_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t {
            uint64x2_t([a.0[0] ^ b.0[0], a.0[1] ^ b.0[1]])
        }
        #[rustc_legacy_const_generics(1)]
        pub unsafe fn vshrq_n_u64<const N: i32>(a: uint64x2_t) -> uint64x2_t {
            if N <= 0 {
                a
            } else if N >= 64 {
                uint64x2_t([0, 0])
            } else {
                let s = N as u32;
                uint64x2_t([a.0[0] >> s, a.0[1] >> s])
            }
        }
        #[rustc_legacy_const_generics(2)]
        pub unsafe fn vextq_u64<const N: i32>(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t {
            if (N & 1) == 0 {
                a
            } else {
                uint64x2_t([a.0[1], b.0[0]])
            }
        }
        pub unsafe fn vreinterpretq_u64_u32(a: uint32x4_t) -> uint64x2_t {
            crate::mem::transmute::<uint32x4_t, uint64x2_t>(a)
        }
        pub unsafe fn vuzp1q_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([a.0[0], a.0[2], b.0[0], b.0[2]])
        }
        pub unsafe fn vuzp2q_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([a.0[1], a.0[3], b.0[1], b.0[3]])
        }
        pub unsafe fn vuzpq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4x2_t {
            uint32x4x2_t(vuzp1q_u32(a, b), vuzp2q_u32(a, b))
        }
        pub unsafe fn vmov_n_u32(val: u32) -> uint32x2_t {
            uint32x2_t([val, val])
        }
        pub unsafe fn vmovq_n_u64(val: u64) -> uint64x2_t {
            uint64x2_t([val, val])
        }
        pub unsafe fn vmulq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([
                a.0[0].wrapping_mul(b.0[0]),
                a.0[1].wrapping_mul(b.0[1]),
                a.0[2].wrapping_mul(b.0[2]),
                a.0[3].wrapping_mul(b.0[3]),
            ])
        }
        pub unsafe fn vmovn_u64(a: uint64x2_t) -> uint32x2_t {
            uint32x2_t([a.0[0] as u32, a.0[1] as u32])
        }
        pub unsafe fn vmlal_u32(a: uint64x2_t, b: uint32x2_t, c: uint32x2_t) -> uint64x2_t {
            uint64x2_t([
                a.0[0].wrapping_add((b.0[0] as u64).wrapping_mul(c.0[0] as u64)),
                a.0[1].wrapping_add((b.0[1] as u64).wrapping_mul(c.0[1] as u64)),
            ])
        }
        pub unsafe fn vmlal_high_u32(a: uint64x2_t, b: uint32x4_t, c: uint32x4_t) -> uint64x2_t {
            uint64x2_t([
                a.0[0].wrapping_add((b.0[2] as u64).wrapping_mul(c.0[2] as u64)),
                a.0[1].wrapping_add((b.0[3] as u64).wrapping_mul(c.0[3] as u64)),
            ])
        }
        pub fn vrev32q_u8(a: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = a.0[i + 3];
                out[i + 1] = a.0[i + 2];
                out[i + 2] = a.0[i + 1];
                out[i + 3] = a.0[i];
                i += 4;
            }
            uint8x16_t(out)
        }
        pub fn vrev64q_u8(a: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[7 - i];
                out[8 + i] = a.0[15 - i];
                i += 1;
            }
            uint8x16_t(out)
        }
        pub fn vsha256hq_u32(hash_abcd: uint32x4_t, hash_efgh: uint32x4_t, wk: uint32x4_t) -> uint32x4_t {
            let mut a = hash_abcd.0[0];
            let mut b = hash_abcd.0[1];
            let mut c = hash_abcd.0[2];
            let mut d = hash_abcd.0[3];
            let mut e = hash_efgh.0[0];
            let mut f = hash_efgh.0[1];
            let mut g = hash_efgh.0[2];
            let mut h = hash_efgh.0[3];
            let mut i: usize = 0;
            while i < 4 {
                let ch = (e & f) ^ ((!e) & g);
                let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
                let t1 = h.wrapping_add(s1).wrapping_add(ch).wrapping_add(wk.0[i]);
                let maj = (a & b) ^ (a & c) ^ (b & c);
                let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
                let t2 = s0.wrapping_add(maj);
                h = g;
                g = f;
                f = e;
                e = d.wrapping_add(t1);
                d = c;
                c = b;
                b = a;
                a = t1.wrapping_add(t2);
                i += 1;
            }
            uint32x4_t([a, b, c, d])
        }
        pub fn vsha256h2q_u32(hash_efgh: uint32x4_t, hash_abcd: uint32x4_t, wk: uint32x4_t) -> uint32x4_t {
            let mut a = hash_abcd.0[0];
            let mut b = hash_abcd.0[1];
            let mut c = hash_abcd.0[2];
            let mut d = hash_abcd.0[3];
            let mut e = hash_efgh.0[0];
            let mut f = hash_efgh.0[1];
            let mut g = hash_efgh.0[2];
            let mut h = hash_efgh.0[3];
            let mut i: usize = 0;
            while i < 4 {
                let ch = (e & f) ^ ((!e) & g);
                let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
                let t1 = h.wrapping_add(s1).wrapping_add(ch).wrapping_add(wk.0[i]);
                let maj = (a & b) ^ (a & c) ^ (b & c);
                let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
                let t2 = s0.wrapping_add(maj);
                h = g;
                g = f;
                f = e;
                e = d.wrapping_add(t1);
                d = c;
                c = b;
                b = a;
                a = t1.wrapping_add(t2);
                i += 1;
            }
            uint32x4_t([e, f, g, h])
        }
        pub fn vsha256su0q_u32(w0_3: uint32x4_t, w4_7: uint32x4_t) -> uint32x4_t {
            let mut out = [0u32; 4];
            let t = [w0_3.0[1], w0_3.0[2], w0_3.0[3], w4_7.0[0]];
            let mut i: usize = 0;
            while i < 4 {
                let x = t[i];
                let s0 = x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3);
                out[i] = w0_3.0[i].wrapping_add(s0);
                i += 1;
            }
            uint32x4_t(out)
        }
        pub fn vsha256su1q_u32(tw0_3: uint32x4_t, w8_11: uint32x4_t, w12_15: uint32x4_t) -> uint32x4_t {
            let x0 = w12_15.0[2];
            let s1_0 = x0.rotate_right(17) ^ x0.rotate_right(19) ^ (x0 >> 10);
            let o0 = tw0_3.0[0].wrapping_add(w8_11.0[1]).wrapping_add(s1_0);
            let x1 = w12_15.0[3];
            let s1_1 = x1.rotate_right(17) ^ x1.rotate_right(19) ^ (x1 >> 10);
            let o1 = tw0_3.0[1].wrapping_add(w8_11.0[2]).wrapping_add(s1_1);
            let s1_2 = o0.rotate_right(17) ^ o0.rotate_right(19) ^ (o0 >> 10);
            let o2 = tw0_3.0[2].wrapping_add(w8_11.0[3]).wrapping_add(s1_2);
            let s1_3 = o1.rotate_right(17) ^ o1.rotate_right(19) ^ (o1 >> 10);
            let o3 = tw0_3.0[3].wrapping_add(w12_15.0[0]).wrapping_add(s1_3);
            uint32x4_t([o0, o1, o2, o3])
        }
        pub fn vsha512hq_u64(q: uint64x2_t, m: uint64x2_t, n: uint64x2_t) -> uint64x2_t {
            let e0 = n.0[1];
            let s1_0 = e0.rotate_right(14) ^ e0.rotate_right(18) ^ e0.rotate_right(41);
            let ch0 = (e0 & m.0[0]) ^ ((!e0) & m.0[1]);
            let o1 = q.0[1].wrapping_add(s1_0).wrapping_add(ch0);
            let e1 = n.0[0].wrapping_add(o1);
            let s1_1 = e1.rotate_right(14) ^ e1.rotate_right(18) ^ e1.rotate_right(41);
            let ch1 = (e1 & e0) ^ ((!e1) & m.0[0]);
            let o0 = q.0[0].wrapping_add(s1_1).wrapping_add(ch1);
            uint64x2_t([o0, o1])
        }
        pub fn vsha512h2q_u64(q: uint64x2_t, m: uint64x2_t, n: uint64x2_t) -> uint64x2_t {
            let a0 = n.0[0];
            let b0 = n.0[1];
            let c0 = m.0[0];
            let s0_0 = a0.rotate_right(28) ^ a0.rotate_right(34) ^ a0.rotate_right(39);
            let maj0 = (a0 & b0) ^ (a0 & c0) ^ (b0 & c0);
            let o1 = q.0[1].wrapping_add(s0_0).wrapping_add(maj0);
            let a1 = o1;
            let s0_1 = a1.rotate_right(28) ^ a1.rotate_right(34) ^ a1.rotate_right(39);
            let maj1 = (a1 & a0) ^ (a1 & b0) ^ (a0 & b0);
            let o0 = q.0[0].wrapping_add(s0_1).wrapping_add(maj1);
            uint64x2_t([o0, o1])
        }
        pub fn vsha512su0q_u64(w0_1: uint64x2_t, w2_3: uint64x2_t) -> uint64x2_t {
            let x0 = w0_1.0[1];
            let s0_0 = x0.rotate_right(1) ^ x0.rotate_right(8) ^ (x0 >> 7);
            let o0 = w0_1.0[0].wrapping_add(s0_0);
            let x1 = w2_3.0[0];
            let s0_1 = x1.rotate_right(1) ^ x1.rotate_right(8) ^ (x1 >> 7);
            let o1 = w0_1.0[1].wrapping_add(s0_1);
            uint64x2_t([o0, o1])
        }
        pub fn vsha512su1q_u64(tw0_1: uint64x2_t, w14_15: uint64x2_t, w9_10: uint64x2_t) -> uint64x2_t {
            let x0 = w14_15.0[0];
            let s1_0 = x0.rotate_right(19) ^ x0.rotate_right(61) ^ (x0 >> 6);
            let o0 = tw0_1.0[0].wrapping_add(w9_10.0[0]).wrapping_add(s1_0);
            let x1 = w14_15.0[1];
            let s1_1 = x1.rotate_right(19) ^ x1.rotate_right(61) ^ (x1 >> 6);
            let o1 = tw0_1.0[1].wrapping_add(w9_10.0[1]).wrapping_add(s1_1);
            uint64x2_t([o0, o1])
        }
        #[rustc_legacy_const_generics(1)]
        pub unsafe fn vget_lane_u64<const IMM5: i32>(a: uint64x1_t) -> u64 {
            a.0[0]
        }
        #[rustc_legacy_const_generics(1)]
        pub unsafe fn vgetq_lane_u64<const IMM5: i32>(a: uint64x2_t) -> u64 {
            a.0[(IMM5 & 1) as usize]
        }
        #[rustc_legacy_const_generics(1)]
        pub unsafe fn vgetq_lane_f32<const IMM5: i32>(a: float32x4_t) -> f32 {
            a.0[(IMM5 & 3) as usize]
        }
        #[rustc_legacy_const_generics(1)]
        pub unsafe fn vget_lane_f32<const IMM5: i32>(a: float32x2_t) -> f32 {
            a.0[(IMM5 & 1) as usize]
        }
        #[rustc_legacy_const_generics(1)]
        pub unsafe fn vdups_laneq_f32<const N: i32>(a: float32x4_t) -> f32 {
            a.0[(N & 3) as usize]
        }
        pub unsafe fn vget_low_f32(a: float32x4_t) -> float32x2_t {
            float32x2_t([a.0[0], a.0[1]])
        }
        pub unsafe fn vget_high_f32(a: float32x4_t) -> float32x2_t {
            float32x2_t([a.0[2], a.0[3]])
        }
        pub unsafe fn vdupq_n_f32(val: f32) -> float32x4_t {
            float32x4_t([val, val, val, val])
        }
        pub unsafe fn vdupq_n_s32(val: i32) -> int32x4_t {
            int32x4_t([val, val, val, val])
        }
        pub unsafe fn vdup_n_s16(val: i16) -> int16x4_t {
            int16x4_t([val, val, val, val])
        }
        pub unsafe fn vdupq_n_s16(val: i16) -> int16x8_t {
            int16x8_t([val, val, val, val, val, val, val, val])
        }
        pub unsafe fn vdup_n_u16(val: u16) -> uint16x4_t {
            uint16x4_t([val, val, val, val])
        }
        pub unsafe fn vld1_s16(ptr: *const i16) -> int16x4_t {
            int16x4_t([*ptr, *ptr.add(1), *ptr.add(2), *ptr.add(3)])
        }
        pub unsafe fn vld1_dup_s16(ptr: *const i16) -> int16x4_t {
            let v = *ptr;
            int16x4_t([v, v, v, v])
        }
        pub unsafe fn vld1q_dup_u16(ptr: *const u16) -> uint16x8_t {
            let v = *ptr;
            uint16x8_t([v, v, v, v, v, v, v, v])
        }
        pub unsafe fn vld1q_s32(ptr: *const i32) -> int32x4_t {
            int32x4_t([*ptr, *ptr.add(1), *ptr.add(2), *ptr.add(3)])
        }
        pub unsafe fn vld1q_dup_s32(ptr: *const i32) -> int32x4_t {
            let v = *ptr;
            int32x4_t([v, v, v, v])
        }
        pub unsafe fn vld1q_s32_x2(ptr: *const i32) -> int32x4x2_t {
            int32x4x2_t(vld1q_s32(ptr), vld1q_s32(ptr.add(4)))
        }
        pub unsafe fn vcombine_s16(low: int16x4_t, high: int16x4_t) -> int16x8_t {
            int16x8_t([
                low.0[0], low.0[1], low.0[2], low.0[3], high.0[0], high.0[1], high.0[2], high.0[3],
            ])
        }
        pub unsafe fn vget_low_s16(a: int16x8_t) -> int16x4_t {
            int16x4_t([a.0[0], a.0[1], a.0[2], a.0[3]])
        }
        pub unsafe fn vget_high_s16(a: int16x8_t) -> int16x4_t {
            int16x4_t([a.0[4], a.0[5], a.0[6], a.0[7]])
        }
        pub unsafe fn vadd_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t {
            int16x4_t([
                a.0[0].wrapping_add(b.0[0]),
                a.0[1].wrapping_add(b.0[1]),
                a.0[2].wrapping_add(b.0[2]),
                a.0[3].wrapping_add(b.0[3]),
            ])
        }
        pub unsafe fn vaddq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t {
            int16x8_t([
                a.0[0].wrapping_add(b.0[0]),
                a.0[1].wrapping_add(b.0[1]),
                a.0[2].wrapping_add(b.0[2]),
                a.0[3].wrapping_add(b.0[3]),
                a.0[4].wrapping_add(b.0[4]),
                a.0[5].wrapping_add(b.0[5]),
                a.0[6].wrapping_add(b.0[6]),
                a.0[7].wrapping_add(b.0[7]),
            ])
        }
        pub unsafe fn vsub_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t {
            int16x4_t([
                a.0[0].wrapping_sub(b.0[0]),
                a.0[1].wrapping_sub(b.0[1]),
                a.0[2].wrapping_sub(b.0[2]),
                a.0[3].wrapping_sub(b.0[3]),
            ])
        }
        pub unsafe fn vsubq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t {
            int16x8_t([
                a.0[0].wrapping_sub(b.0[0]),
                a.0[1].wrapping_sub(b.0[1]),
                a.0[2].wrapping_sub(b.0[2]),
                a.0[3].wrapping_sub(b.0[3]),
                a.0[4].wrapping_sub(b.0[4]),
                a.0[5].wrapping_sub(b.0[5]),
                a.0[6].wrapping_sub(b.0[6]),
                a.0[7].wrapping_sub(b.0[7]),
            ])
        }
        pub unsafe fn vmax_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t {
            int16x4_t([
                if a.0[0] > b.0[0] { a.0[0] } else { b.0[0] },
                if a.0[1] > b.0[1] { a.0[1] } else { b.0[1] },
                if a.0[2] > b.0[2] { a.0[2] } else { b.0[2] },
                if a.0[3] > b.0[3] { a.0[3] } else { b.0[3] },
            ])
        }
        pub unsafe fn vmin_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t {
            int16x4_t([
                if a.0[0] < b.0[0] { a.0[0] } else { b.0[0] },
                if a.0[1] < b.0[1] { a.0[1] } else { b.0[1] },
                if a.0[2] < b.0[2] { a.0[2] } else { b.0[2] },
                if a.0[3] < b.0[3] { a.0[3] } else { b.0[3] },
            ])
        }
        pub unsafe fn vmin_u16(a: uint16x4_t, b: uint16x4_t) -> uint16x4_t {
            uint16x4_t([
                if a.0[0] < b.0[0] { a.0[0] } else { b.0[0] },
                if a.0[1] < b.0[1] { a.0[1] } else { b.0[1] },
                if a.0[2] < b.0[2] { a.0[2] } else { b.0[2] },
                if a.0[3] < b.0[3] { a.0[3] } else { b.0[3] },
            ])
        }
        pub unsafe fn vmovl_s16(a: int16x4_t) -> int32x4_t {
            int32x4_t([a.0[0] as i32, a.0[1] as i32, a.0[2] as i32, a.0[3] as i32])
        }
        pub unsafe fn vmlal_s16(a: int32x4_t, b: int16x4_t, c: int16x4_t) -> int32x4_t {
            int32x4_t([
                a.0[0].wrapping_add((b.0[0] as i32).wrapping_mul(c.0[0] as i32)),
                a.0[1].wrapping_add((b.0[1] as i32).wrapping_mul(c.0[1] as i32)),
                a.0[2].wrapping_add((b.0[2] as i32).wrapping_mul(c.0[2] as i32)),
                a.0[3].wrapping_add((b.0[3] as i32).wrapping_mul(c.0[3] as i32)),
            ])
        }
        #[cfg_attr(badc_next, rustc_legacy_const_generics(3))]
        pub unsafe fn vmlal_laneq_s16<const LANE: i32>(a: int32x4_t, b: int16x4_t, c: int16x8_t) -> int32x4_t {
            let cv = c.0[LANE as usize] as i32;
            int32x4_t([
                a.0[0].wrapping_add((b.0[0] as i32).wrapping_mul(cv)),
                a.0[1].wrapping_add((b.0[1] as i32).wrapping_mul(cv)),
                a.0[2].wrapping_add((b.0[2] as i32).wrapping_mul(cv)),
                a.0[3].wrapping_add((b.0[3] as i32).wrapping_mul(cv)),
            ])
        }
        #[cfg_attr(badc_next, rustc_legacy_const_generics(3))]
        pub unsafe fn vmlal_high_laneq_s16<const LANE: i32>(a: int32x4_t, b: int16x8_t, c: int16x8_t) -> int32x4_t {
            let cv = c.0[LANE as usize] as i32;
            int32x4_t([
                a.0[0].wrapping_add((b.0[4] as i32).wrapping_mul(cv)),
                a.0[1].wrapping_add((b.0[5] as i32).wrapping_mul(cv)),
                a.0[2].wrapping_add((b.0[6] as i32).wrapping_mul(cv)),
                a.0[3].wrapping_add((b.0[7] as i32).wrapping_mul(cv)),
            ])
        }
        pub unsafe fn vminq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t {
            int16x8_t([
                if a.0[0] < b.0[0] { a.0[0] } else { b.0[0] },
                if a.0[1] < b.0[1] { a.0[1] } else { b.0[1] },
                if a.0[2] < b.0[2] { a.0[2] } else { b.0[2] },
                if a.0[3] < b.0[3] { a.0[3] } else { b.0[3] },
                if a.0[4] < b.0[4] { a.0[4] } else { b.0[4] },
                if a.0[5] < b.0[5] { a.0[5] } else { b.0[5] },
                if a.0[6] < b.0[6] { a.0[6] } else { b.0[6] },
                if a.0[7] < b.0[7] { a.0[7] } else { b.0[7] },
            ])
        }
        pub unsafe fn vmulq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t {
            int16x8_t([
                a.0[0].wrapping_mul(b.0[0]),
                a.0[1].wrapping_mul(b.0[1]),
                a.0[2].wrapping_mul(b.0[2]),
                a.0[3].wrapping_mul(b.0[3]),
                a.0[4].wrapping_mul(b.0[4]),
                a.0[5].wrapping_mul(b.0[5]),
                a.0[6].wrapping_mul(b.0[6]),
                a.0[7].wrapping_mul(b.0[7]),
            ])
        }
        #[cfg_attr(badc_next, rustc_legacy_const_generics(1))]
        pub unsafe fn vshrq_n_s16<const N: i32>(a: int16x8_t) -> int16x8_t {
            int16x8_t([
                a.0[0] >> N, a.0[1] >> N, a.0[2] >> N, a.0[3] >> N,
                a.0[4] >> N, a.0[5] >> N, a.0[6] >> N, a.0[7] >> N,
            ])
        }
        pub unsafe fn vzip1q_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t {
            int16x8_t([a.0[0], b.0[0], a.0[1], b.0[1], a.0[2], b.0[2], a.0[3], b.0[3]])
        }
        pub unsafe fn vzip2q_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t {
            int16x8_t([a.0[4], b.0[4], a.0[5], b.0[5], a.0[6], b.0[6], a.0[7], b.0[7]])
        }
        pub unsafe fn vld1q_s16_x2(ptr: *const i16) -> int16x8x2_t {
            int16x8x2_t(vld1q_s16(ptr), vld1q_s16(ptr.add(8)))
        }
        pub unsafe fn vst1q_s16_x2(ptr: *mut i16, a: int16x8x2_t) {
            vst1q_s16(ptr, a.0);
            vst1q_s16(ptr.add(8), a.1);
        }
        pub unsafe fn vaddq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t {
            int32x4_t([
                a.0[0].wrapping_add(b.0[0]),
                a.0[1].wrapping_add(b.0[1]),
                a.0[2].wrapping_add(b.0[2]),
                a.0[3].wrapping_add(b.0[3]),
            ])
        }
        pub unsafe fn vsubq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t {
            int32x4_t([
                a.0[0].wrapping_sub(b.0[0]),
                a.0[1].wrapping_sub(b.0[1]),
                a.0[2].wrapping_sub(b.0[2]),
                a.0[3].wrapping_sub(b.0[3]),
            ])
        }
        pub unsafe fn vmulq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t {
            int32x4_t([
                a.0[0].wrapping_mul(b.0[0]),
                a.0[1].wrapping_mul(b.0[1]),
                a.0[2].wrapping_mul(b.0[2]),
                a.0[3].wrapping_mul(b.0[3]),
            ])
        }
        pub unsafe fn vmaxvq_u32(a: uint32x4_t) -> u32 {
            let mut m = a.0[0];
            if a.0[1] > m { m = a.0[1]; }
            if a.0[2] > m { m = a.0[2]; }
            if a.0[3] > m { m = a.0[3]; }
            m
        }
        pub unsafe fn vtrn1q_s64(a: int64x2_t, b: int64x2_t) -> int64x2_t {
            int64x2_t([a.0[0], b.0[0]])
        }
        pub unsafe fn vtrn2q_s64(a: int64x2_t, b: int64x2_t) -> int64x2_t {
            int64x2_t([a.0[1], b.0[1]])
        }
        pub unsafe fn vreinterpretq_s64_s32(a: int32x4_t) -> int64x2_t {
            let lo = (a.0[0] as u32 as u64) | ((a.0[1] as u32 as u64) << 32);
            let hi = (a.0[2] as u32 as u64) | ((a.0[3] as u32 as u64) << 32);
            int64x2_t([lo as i64, hi as i64])
        }
        pub unsafe fn vcombine_u8(low: uint8x8_t, high: uint8x8_t) -> uint8x16_t {
            uint8x16_t([
                low.0[0], low.0[1], low.0[2], low.0[3], low.0[4], low.0[5], low.0[6], low.0[7],
                high.0[0], high.0[1], high.0[2], high.0[3], high.0[4], high.0[5], high.0[6], high.0[7],
            ])
        }
        pub unsafe fn vcombine_u16(low: uint16x4_t, high: uint16x4_t) -> uint16x8_t {
            uint16x8_t([
                low.0[0], low.0[1], low.0[2], low.0[3], high.0[0], high.0[1], high.0[2], high.0[3],
            ])
        }
        pub unsafe fn vqmovn_u16(a: uint16x8_t) -> uint8x8_t {
            let sat = |x: u16| -> u8 { if x > 255 { 255 } else { x as u8 } };
            uint8x8_t([
                sat(a.0[0]), sat(a.0[1]), sat(a.0[2]), sat(a.0[3]),
                sat(a.0[4]), sat(a.0[5]), sat(a.0[6]), sat(a.0[7]),
            ])
        }
        pub unsafe fn vqmovun_s32(a: int32x4_t) -> uint16x4_t {
            let sat = |x: i32| -> u16 {
                if x <= 0 { 0 } else if x >= 65535 { 65535 } else { x as u16 }
            };
            uint16x4_t([sat(a.0[0]), sat(a.0[1]), sat(a.0[2]), sat(a.0[3])])
        }
        pub unsafe fn vcvtq_f32_s32(a: int32x4_t) -> float32x4_t {
            float32x4_t([a.0[0] as f32, a.0[1] as f32, a.0[2] as f32, a.0[3] as f32])
        }
        pub unsafe fn vcvtaq_u32_f32(a: float32x4_t) -> uint32x4_t {
            let cvt = |x: f32| -> u32 {
                if x != x || x <= 0.0 {
                    0
                } else if x >= 4294967295.0 {
                    u32::MAX
                } else {
                    (x + 0.5) as u32
                }
            };
            uint32x4_t([cvt(a.0[0]), cvt(a.0[1]), cvt(a.0[2]), cvt(a.0[3])])
        }
        pub unsafe fn vqrdmulh_s16(a: int16x4_t, b: int16x4_t) -> int16x4_t {
            let lane = |x: i16, y: i16| -> i16 {
                let p = 2i64 * (x as i64) * (y as i64) + (1i64 << 15);
                let r = p >> 16;
                if r > 32767 { 32767 } else if r < -32768 { -32768 } else { r as i16 }
            };
            int16x4_t([
                lane(a.0[0], b.0[0]),
                lane(a.0[1], b.0[1]),
                lane(a.0[2], b.0[2]),
                lane(a.0[3], b.0[3]),
            ])
        }
        pub unsafe fn vqrdmulhq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t {
            let lane = |x: i16, y: i16| -> i16 {
                let p = 2i64 * (x as i64) * (y as i64) + (1i64 << 15);
                let r = p >> 16;
                if r > 32767 { 32767 } else if r < -32768 { -32768 } else { r as i16 }
            };
            int16x8_t([
                lane(a.0[0], b.0[0]),
                lane(a.0[1], b.0[1]),
                lane(a.0[2], b.0[2]),
                lane(a.0[3], b.0[3]),
                lane(a.0[4], b.0[4]),
                lane(a.0[5], b.0[5]),
                lane(a.0[6], b.0[6]),
                lane(a.0[7], b.0[7]),
            ])
        }
        pub unsafe fn vqrdmulhq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t {
            let lane = |x: i32, y: i32| -> i32 {
                let p = 2i64 * (x as i64) * (y as i64) + (1i64 << 31);
                let r = p >> 32;
                if r > 2147483647 { 2147483647 } else if r < -2147483648 { -2147483648 } else { r as i32 }
            };
            int32x4_t([
                lane(a.0[0], b.0[0]),
                lane(a.0[1], b.0[1]),
                lane(a.0[2], b.0[2]),
                lane(a.0[3], b.0[3]),
            ])
        }
        pub unsafe fn vqrdmlahq_s32(a: int32x4_t, b: int32x4_t, c: int32x4_t) -> int32x4_t {
            let lane = |x: i32, y: i32, z: i32| -> i32 {
                let acc = ((x as i128) << 32) + 2i128 * (y as i128) * (z as i128) + (1i128 << 31);
                let r = acc >> 32;
                if r > 2147483647 { 2147483647 } else if r < -2147483648 { -2147483648 } else { r as i32 }
            };
            int32x4_t([
                lane(a.0[0], b.0[0], c.0[0]),
                lane(a.0[1], b.0[1], c.0[1]),
                lane(a.0[2], b.0[2], c.0[2]),
                lane(a.0[3], b.0[3], c.0[3]),
            ])
        }
        pub unsafe fn vorrq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t {
            int32x4_t([
                a.0[0] | b.0[0],
                a.0[1] | b.0[1],
                a.0[2] | b.0[2],
                a.0[3] | b.0[3],
            ])
        }
        pub unsafe fn vtrnq_s32(a: int32x4_t, b: int32x4_t) -> int32x4x2_t {
            int32x4x2_t(
                int32x4_t([a.0[0], b.0[0], a.0[2], b.0[2]]),
                int32x4_t([a.0[1], b.0[1], a.0[3], b.0[3]]),
            )
        }
        pub unsafe fn vminq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            let lane = |x: f32, y: f32| -> f32 {
                if x != x || y != y {
                    x + y
                } else if x < y {
                    x
                } else {
                    y
                }
            };
            float32x4_t([
                lane(a.0[0], b.0[0]),
                lane(a.0[1], b.0[1]),
                lane(a.0[2], b.0[2]),
                lane(a.0[3], b.0[3]),
            ])
        }
        pub unsafe fn vst3q_u8(ptr: *mut u8, val: uint8x16x3_t) {
            let mut i: usize = 0;
            while i < 16 {
                *ptr.add(i * 3) = val.0.0[i];
                *ptr.add(i * 3 + 1) = val.1.0[i];
                *ptr.add(i * 3 + 2) = val.2.0[i];
                i += 1;
            }
        }
        pub unsafe fn vst4q_u8(ptr: *mut u8, val: uint8x16x4_t) {
            let mut i: usize = 0;
            while i < 16 {
                *ptr.add(i * 4) = val.0.0[i];
                *ptr.add(i * 4 + 1) = val.1.0[i];
                *ptr.add(i * 4 + 2) = val.2.0[i];
                *ptr.add(i * 4 + 3) = val.3.0[i];
                i += 1;
            }
        }
        pub unsafe fn vqrdmlah_s16(a: int16x4_t, b: int16x4_t, c: int16x4_t) -> int16x4_t {
            let lane = |x: i16, y: i16, z: i16| -> i16 {
                let acc = ((x as i64) << 16) + 2i64 * (y as i64) * (z as i64) + (1i64 << 15);
                let r = acc >> 16;
                if r > 32767 { 32767 } else if r < -32768 { -32768 } else { r as i16 }
            };
            int16x4_t([
                lane(a.0[0], b.0[0], c.0[0]),
                lane(a.0[1], b.0[1], c.0[1]),
                lane(a.0[2], b.0[2], c.0[2]),
                lane(a.0[3], b.0[3], c.0[3]),
            ])
        }
        pub unsafe fn vqrdmlahq_s16(a: int16x8_t, b: int16x8_t, c: int16x8_t) -> int16x8_t {
            let lane = |x: i16, y: i16, z: i16| -> i16 {
                let acc = ((x as i64) << 16) + 2i64 * (y as i64) * (z as i64) + (1i64 << 15);
                let r = acc >> 16;
                if r > 32767 { 32767 } else if r < -32768 { -32768 } else { r as i16 }
            };
            int16x8_t([
                lane(a.0[0], b.0[0], c.0[0]),
                lane(a.0[1], b.0[1], c.0[1]),
                lane(a.0[2], b.0[2], c.0[2]),
                lane(a.0[3], b.0[3], c.0[3]),
                lane(a.0[4], b.0[4], c.0[4]),
                lane(a.0[5], b.0[5], c.0[5]),
                lane(a.0[6], b.0[6], c.0[6]),
                lane(a.0[7], b.0[7], c.0[7]),
            ])
        }
        pub unsafe fn vqrdmlsh_s16(a: int16x4_t, b: int16x4_t, c: int16x4_t) -> int16x4_t {
            let lane = |x: i16, y: i16, z: i16| -> i16 {
                let acc = ((x as i64) << 16) - 2i64 * (y as i64) * (z as i64) + (1i64 << 15);
                let r = acc >> 16;
                if r > 32767 { 32767 } else if r < -32768 { -32768 } else { r as i16 }
            };
            int16x4_t([
                lane(a.0[0], b.0[0], c.0[0]),
                lane(a.0[1], b.0[1], c.0[1]),
                lane(a.0[2], b.0[2], c.0[2]),
                lane(a.0[3], b.0[3], c.0[3]),
            ])
        }
        pub unsafe fn vqrdmlshq_s16(a: int16x8_t, b: int16x8_t, c: int16x8_t) -> int16x8_t {
            let lane = |x: i16, y: i16, z: i16| -> i16 {
                let acc = ((x as i64) << 16) - 2i64 * (y as i64) * (z as i64) + (1i64 << 15);
                let r = acc >> 16;
                if r > 32767 { 32767 } else if r < -32768 { -32768 } else { r as i16 }
            };
            int16x8_t([
                lane(a.0[0], b.0[0], c.0[0]),
                lane(a.0[1], b.0[1], c.0[1]),
                lane(a.0[2], b.0[2], c.0[2]),
                lane(a.0[3], b.0[3], c.0[3]),
                lane(a.0[4], b.0[4], c.0[4]),
                lane(a.0[5], b.0[5], c.0[5]),
                lane(a.0[6], b.0[6], c.0[6]),
                lane(a.0[7], b.0[7], c.0[7]),
            ])
        }
        #[rustc_legacy_const_generics(1)]
        pub unsafe fn vdupq_lane_f32<const N: i32>(a: float32x2_t) -> float32x4_t {
            let v = a.0[(N & 1) as usize];
            float32x4_t([v, v, v, v])
        }
        pub unsafe fn vcreate_s16(a: u64) -> int16x4_t {
            int16x4_t([
                (a & 0xffff) as i16,
                ((a >> 16) & 0xffff) as i16,
                ((a >> 32) & 0xffff) as i16,
                ((a >> 48) & 0xffff) as i16,
            ])
        }
        #[cfg_attr(badc_next, rustc_legacy_const_generics(1))]
        pub unsafe fn vget_lane_s16<const LANE: i32>(a: int16x4_t) -> i16 {
            a.0[(LANE & 3) as usize]
        }
        #[cfg_attr(badc_next, rustc_legacy_const_generics(1))]
        pub unsafe fn vget_lane_u16<const LANE: i32>(a: uint16x4_t) -> u16 {
            a.0[(LANE & 3) as usize]
        }
        pub unsafe fn vld1q_s16(ptr: *const i16) -> int16x8_t {
            int16x8_t([
                *ptr,
                *ptr.add(1),
                *ptr.add(2),
                *ptr.add(3),
                *ptr.add(4),
                *ptr.add(5),
                *ptr.add(6),
                *ptr.add(7),
            ])
        }
        pub unsafe fn vst1q_s16(ptr: *mut i16, a: int16x8_t) {
            let mut i: usize = 0;
            while i < 8 {
                *ptr.add(i) = a.0[i];
                i += 1;
            }
        }
        pub unsafe fn vmaxq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t {
            int16x8_t([
                if a.0[0] > b.0[0] { a.0[0] } else { b.0[0] },
                if a.0[1] > b.0[1] { a.0[1] } else { b.0[1] },
                if a.0[2] > b.0[2] { a.0[2] } else { b.0[2] },
                if a.0[3] > b.0[3] { a.0[3] } else { b.0[3] },
                if a.0[4] > b.0[4] { a.0[4] } else { b.0[4] },
                if a.0[5] > b.0[5] { a.0[5] } else { b.0[5] },
                if a.0[6] > b.0[6] { a.0[6] } else { b.0[6] },
                if a.0[7] > b.0[7] { a.0[7] } else { b.0[7] },
            ])
        }
        pub unsafe fn vqmovn_s32(a: int32x4_t) -> int16x4_t {
            let sat = |x: i32| -> i16 {
                if x > 32767 { 32767 } else if x < -32768 { -32768 } else { x as i16 }
            };
            int16x4_t([sat(a.0[0]), sat(a.0[1]), sat(a.0[2]), sat(a.0[3])])
        }
        #[cfg_attr(badc_next, rustc_legacy_const_generics(1))]
        pub unsafe fn vqshrun_n_s32<const N: i32>(a: int32x4_t) -> uint16x4_t {
            let sat = |x: i32| -> u16 {
                let s = x >> N;
                if s <= 0 { 0 } else if s >= 65535 { 65535 } else { s as u16 }
            };
            uint16x4_t([sat(a.0[0]), sat(a.0[1]), sat(a.0[2]), sat(a.0[3])])
        }
        pub unsafe fn vreinterpretq_s32_s64(a: int64x2_t) -> int32x4_t {
            let mut out = [0i32; 4];
            crate::ptr::copy_nonoverlapping(
                a.0.as_ptr() as *const u8,
                out.as_mut_ptr() as *mut u8,
                16,
            );
            int32x4_t(out)
        }
        pub unsafe fn vreinterpretq_u32_s32(a: int32x4_t) -> uint32x4_t {
            uint32x4_t([a.0[0] as u32, a.0[1] as u32, a.0[2] as u32, a.0[3] as u32])
        }
        pub unsafe fn vsubq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([
                a.0[0].wrapping_sub(b.0[0]),
                a.0[1].wrapping_sub(b.0[1]),
                a.0[2].wrapping_sub(b.0[2]),
                a.0[3].wrapping_sub(b.0[3]),
            ])
        }
        pub unsafe fn vqsubq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([
                a.0[0].saturating_sub(b.0[0]),
                a.0[1].saturating_sub(b.0[1]),
                a.0[2].saturating_sub(b.0[2]),
                a.0[3].saturating_sub(b.0[3]),
            ])
        }
        pub unsafe fn vqaddq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t {
            int16x8_t([
                a.0[0].saturating_add(b.0[0]),
                a.0[1].saturating_add(b.0[1]),
                a.0[2].saturating_add(b.0[2]),
                a.0[3].saturating_add(b.0[3]),
                a.0[4].saturating_add(b.0[4]),
                a.0[5].saturating_add(b.0[5]),
                a.0[6].saturating_add(b.0[6]),
                a.0[7].saturating_add(b.0[7]),
            ])
        }
        pub unsafe fn vqsubq_s16(a: int16x8_t, b: int16x8_t) -> int16x8_t {
            int16x8_t([
                a.0[0].saturating_sub(b.0[0]),
                a.0[1].saturating_sub(b.0[1]),
                a.0[2].saturating_sub(b.0[2]),
                a.0[3].saturating_sub(b.0[3]),
                a.0[4].saturating_sub(b.0[4]),
                a.0[5].saturating_sub(b.0[5]),
                a.0[6].saturating_sub(b.0[6]),
                a.0[7].saturating_sub(b.0[7]),
            ])
        }
        pub unsafe fn vcltq_s64(a: int64x2_t, b: int64x2_t) -> uint64x2_t {
            uint64x2_t([
                if a.0[0] < b.0[0] { 0xFFFF_FFFF_FFFF_FFFF } else { 0 },
                if a.0[1] < b.0[1] { 0xFFFF_FFFF_FFFF_FFFF } else { 0 },
            ])
        }
        pub unsafe fn vminq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([
                if a.0[0] < b.0[0] { a.0[0] } else { b.0[0] },
                if a.0[1] < b.0[1] { a.0[1] } else { b.0[1] },
                if a.0[2] < b.0[2] { a.0[2] } else { b.0[2] },
                if a.0[3] < b.0[3] { a.0[3] } else { b.0[3] },
            ])
        }
        pub unsafe fn vorr_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t {
            uint32x2_t([a.0[0] | b.0[0], a.0[1] | b.0[1]])
        }
        #[rustc_legacy_const_generics(1)]
        pub unsafe fn vdup_lane_u32<const N: i32>(a: uint32x2_t) -> uint32x2_t {
            let v = a.0[N as usize];
            uint32x2_t([v, v])
        }
        #[cfg_attr(badc_next, rustc_legacy_const_generics(1))]
        pub unsafe fn vshrq_n_s32<const N: i32>(a: int32x4_t) -> int32x4_t {
            int32x4_t([a.0[0] >> N, a.0[1] >> N, a.0[2] >> N, a.0[3] >> N])
        }
        pub unsafe fn vtstq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([
                if (a.0[0] & b.0[0]) != 0 { u32::MAX } else { 0 },
                if (a.0[1] & b.0[1]) != 0 { u32::MAX } else { 0 },
                if (a.0[2] & b.0[2]) != 0 { u32::MAX } else { 0 },
                if (a.0[3] & b.0[3]) != 0 { u32::MAX } else { 0 },
            ])
        }
        pub unsafe fn vld1q_s8(ptr: *const i8) -> int8x16_t {
            let mut out = [0i8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = *ptr.add(i);
                i += 1;
            }
            int8x16_t(out)
        }
        pub unsafe fn vpaddq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[2 * i].wrapping_add(a.0[2 * i + 1]);
                out[8 + i] = b.0[2 * i].wrapping_add(b.0[2 * i + 1]);
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vtstq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = if (a.0[i] & b.0[i]) != 0 { 0xff } else { 0 };
                i += 1;
            }
            uint8x16_t(out)
        }
        #[rustc_legacy_const_generics(1)]
        pub unsafe fn vdupq_laneq_f32<const N: i32>(a: float32x4_t) -> float32x4_t {
            let v = a.0[(N & 3) as usize];
            float32x4_t([v, v, v, v])
        }
        pub unsafe fn vld1q_f32(ptr: *const f32) -> float32x4_t {
            float32x4_t([*ptr, *ptr.add(1), *ptr.add(2), *ptr.add(3)])
        }
        pub unsafe fn vld1q_dup_f32(ptr: *const f32) -> float32x4_t {
            let v = *ptr;
            float32x4_t([v, v, v, v])
        }
        pub unsafe fn vst1q_f32(ptr: *mut f32, a: float32x4_t) {
            *ptr = a.0[0];
            *ptr.add(1) = a.0[1];
            *ptr.add(2) = a.0[2];
            *ptr.add(3) = a.0[3];
        }
        #[rustc_legacy_const_generics(2)]
        pub unsafe fn vsetq_lane_f32<const LANE: i32>(val: f32, mut a: float32x4_t) -> float32x4_t {
            a.0[(LANE & 3) as usize] = val;
            a
        }
        #[rustc_legacy_const_generics(2)]
        pub unsafe fn vsetq_lane_u32<const LANE: i32>(val: u32, mut a: uint32x4_t) -> uint32x4_t {
            a.0[(LANE & 3) as usize] = val;
            a
        }
        #[rustc_legacy_const_generics(2)]
        pub unsafe fn vsetq_lane_u64<const LANE: i32>(val: u64, mut a: uint64x2_t) -> uint64x2_t {
            a.0[(LANE & 1) as usize] = val;
            a
        }
        pub unsafe fn vabsq_f32(a: float32x4_t) -> float32x4_t {
            float32x4_t([a.0[0].abs(), a.0[1].abs(), a.0[2].abs(), a.0[3].abs()])
        }
        pub unsafe fn vnegq_f32(a: float32x4_t) -> float32x4_t {
            float32x4_t([-a.0[0], -a.0[1], -a.0[2], -a.0[3]])
        }
        pub unsafe fn vaddq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            float32x4_t([
                a.0[0] + b.0[0],
                a.0[1] + b.0[1],
                a.0[2] + b.0[2],
                a.0[3] + b.0[3],
            ])
        }
        pub unsafe fn vaddvq_f32(a: float32x4_t) -> f32 {
            a.0[0] + a.0[1] + a.0[2] + a.0[3]
        }
        pub unsafe fn vsubq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            float32x4_t([
                a.0[0] - b.0[0],
                a.0[1] - b.0[1],
                a.0[2] - b.0[2],
                a.0[3] - b.0[3],
            ])
        }
        pub unsafe fn vsub_f32(a: float32x2_t, b: float32x2_t) -> float32x2_t {
            float32x2_t([a.0[0] - b.0[0], a.0[1] - b.0[1]])
        }
        pub unsafe fn vmulq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            float32x4_t([
                a.0[0] * b.0[0],
                a.0[1] * b.0[1],
                a.0[2] * b.0[2],
                a.0[3] * b.0[3],
            ])
        }
        pub unsafe fn vmulq_n_f32(a: float32x4_t, b: f32) -> float32x4_t {
            float32x4_t([a.0[0] * b, a.0[1] * b, a.0[2] * b, a.0[3] * b])
        }
        #[rustc_legacy_const_generics(2)]
        pub unsafe fn vmul_lane_f32<const LANE: i32>(a: float32x2_t, b: float32x2_t) -> float32x2_t {
            let s = b.0[(LANE & 1) as usize];
            float32x2_t([a.0[0] * s, a.0[1] * s])
        }
        #[rustc_legacy_const_generics(2)]
        pub unsafe fn vmuls_laneq_f32<const LANE: i32>(a: f32, b: float32x4_t) -> f32 {
            a * b.0[(LANE & 3) as usize]
        }
        pub unsafe fn vdivq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            float32x4_t([
                a.0[0] / b.0[0],
                a.0[1] / b.0[1],
                a.0[2] / b.0[2],
                a.0[3] / b.0[3],
            ])
        }
        pub unsafe fn vfmaq_f32(a: float32x4_t, b: float32x4_t, c: float32x4_t) -> float32x4_t {
            float32x4_t([
                a.0[0] + b.0[0] * c.0[0],
                a.0[1] + b.0[1] * c.0[1],
                a.0[2] + b.0[2] * c.0[2],
                a.0[3] + b.0[3] * c.0[3],
            ])
        }
        #[rustc_legacy_const_generics(3)]
        pub unsafe fn vfmaq_lane_f32<const LANE: i32>(a: float32x4_t, b: float32x4_t, c: float32x2_t) -> float32x4_t {
            let s = c.0[(LANE & 1) as usize];
            float32x4_t([
                a.0[0] + b.0[0] * s,
                a.0[1] + b.0[1] * s,
                a.0[2] + b.0[2] * s,
                a.0[3] + b.0[3] * s,
            ])
        }
        pub unsafe fn vfmsq_f32(a: float32x4_t, b: float32x4_t, c: float32x4_t) -> float32x4_t {
            float32x4_t([
                a.0[0] - b.0[0] * c.0[0],
                a.0[1] - b.0[1] * c.0[1],
                a.0[2] - b.0[2] * c.0[2],
                a.0[3] - b.0[3] * c.0[3],
            ])
        }
        pub unsafe fn vandq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([
                a.0[0] & b.0[0],
                a.0[1] & b.0[1],
                a.0[2] & b.0[2],
                a.0[3] & b.0[3],
            ])
        }
        pub unsafe fn vorrq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([
                a.0[0] | b.0[0],
                a.0[1] | b.0[1],
                a.0[2] | b.0[2],
                a.0[3] | b.0[3],
            ])
        }
        pub unsafe fn veorq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([
                a.0[0] ^ b.0[0],
                a.0[1] ^ b.0[1],
                a.0[2] ^ b.0[2],
                a.0[3] ^ b.0[3],
            ])
        }
        pub unsafe fn vmvnq_u32(a: uint32x4_t) -> uint32x4_t {
            uint32x4_t([!a.0[0], !a.0[1], !a.0[2], !a.0[3]])
        }
        pub unsafe fn vceqq_f32(a: float32x4_t, b: float32x4_t) -> uint32x4_t {
            uint32x4_t([
                if a.0[0] == b.0[0] { 0xFFFF_FFFF } else { 0 },
                if a.0[1] == b.0[1] { 0xFFFF_FFFF } else { 0 },
                if a.0[2] == b.0[2] { 0xFFFF_FFFF } else { 0 },
                if a.0[3] == b.0[3] { 0xFFFF_FFFF } else { 0 },
            ])
        }
        pub unsafe fn vcgeq_f32(a: float32x4_t, b: float32x4_t) -> uint32x4_t {
            uint32x4_t([
                if a.0[0] >= b.0[0] { 0xFFFF_FFFF } else { 0 },
                if a.0[1] >= b.0[1] { 0xFFFF_FFFF } else { 0 },
                if a.0[2] >= b.0[2] { 0xFFFF_FFFF } else { 0 },
                if a.0[3] >= b.0[3] { 0xFFFF_FFFF } else { 0 },
            ])
        }
        pub unsafe fn vcgtq_f32(a: float32x4_t, b: float32x4_t) -> uint32x4_t {
            uint32x4_t([
                if a.0[0] > b.0[0] { 0xFFFF_FFFF } else { 0 },
                if a.0[1] > b.0[1] { 0xFFFF_FFFF } else { 0 },
                if a.0[2] > b.0[2] { 0xFFFF_FFFF } else { 0 },
                if a.0[3] > b.0[3] { 0xFFFF_FFFF } else { 0 },
            ])
        }
        pub unsafe fn vcleq_f32(a: float32x4_t, b: float32x4_t) -> uint32x4_t {
            uint32x4_t([
                if a.0[0] <= b.0[0] { 0xFFFF_FFFF } else { 0 },
                if a.0[1] <= b.0[1] { 0xFFFF_FFFF } else { 0 },
                if a.0[2] <= b.0[2] { 0xFFFF_FFFF } else { 0 },
                if a.0[3] <= b.0[3] { 0xFFFF_FFFF } else { 0 },
            ])
        }
        pub unsafe fn vcltq_f32(a: float32x4_t, b: float32x4_t) -> uint32x4_t {
            uint32x4_t([
                if a.0[0] < b.0[0] { 0xFFFF_FFFF } else { 0 },
                if a.0[1] < b.0[1] { 0xFFFF_FFFF } else { 0 },
                if a.0[2] < b.0[2] { 0xFFFF_FFFF } else { 0 },
                if a.0[3] < b.0[3] { 0xFFFF_FFFF } else { 0 },
            ])
        }
        pub unsafe fn vcltq_s32(a: int32x4_t, b: int32x4_t) -> uint32x4_t {
            uint32x4_t([
                if a.0[0] < b.0[0] { 0xFFFF_FFFF } else { 0 },
                if a.0[1] < b.0[1] { 0xFFFF_FFFF } else { 0 },
                if a.0[2] < b.0[2] { 0xFFFF_FFFF } else { 0 },
                if a.0[3] < b.0[3] { 0xFFFF_FFFF } else { 0 },
            ])
        }
        pub unsafe fn vbslq_f32(mask: uint32x4_t, a: float32x4_t, b: float32x4_t) -> float32x4_t {
            float32x4_t([
                f32::from_bits((a.0[0].to_bits() & mask.0[0]) | (b.0[0].to_bits() & !mask.0[0])),
                f32::from_bits((a.0[1].to_bits() & mask.0[1]) | (b.0[1].to_bits() & !mask.0[1])),
                f32::from_bits((a.0[2].to_bits() & mask.0[2]) | (b.0[2].to_bits() & !mask.0[2])),
                f32::from_bits((a.0[3].to_bits() & mask.0[3]) | (b.0[3].to_bits() & !mask.0[3])),
            ])
        }
        pub unsafe fn vreinterpretq_u32_f32(a: float32x4_t) -> uint32x4_t {
            uint32x4_t([
                a.0[0].to_bits(),
                a.0[1].to_bits(),
                a.0[2].to_bits(),
                a.0[3].to_bits(),
            ])
        }
        pub unsafe fn vreinterpretq_s32_f32(a: float32x4_t) -> int32x4_t {
            int32x4_t([
                a.0[0].to_bits() as i32,
                a.0[1].to_bits() as i32,
                a.0[2].to_bits() as i32,
                a.0[3].to_bits() as i32,
            ])
        }
        pub unsafe fn vreinterpretq_f32_u32(a: uint32x4_t) -> float32x4_t {
            float32x4_t([
                f32::from_bits(a.0[0]),
                f32::from_bits(a.0[1]),
                f32::from_bits(a.0[2]),
                f32::from_bits(a.0[3]),
            ])
        }
        pub unsafe fn vreinterpretq_u64_f32(a: float32x4_t) -> uint64x2_t {
            uint64x2_t([
                (a.0[0].to_bits() as u64) | ((a.0[1].to_bits() as u64) << 32),
                (a.0[2].to_bits() as u64) | ((a.0[3].to_bits() as u64) << 32),
            ])
        }
        pub unsafe fn vreinterpretq_f32_u64(a: uint64x2_t) -> float32x4_t {
            float32x4_t([
                f32::from_bits(a.0[0] as u32),
                f32::from_bits((a.0[0] >> 32) as u32),
                f32::from_bits(a.0[1] as u32),
                f32::from_bits((a.0[1] >> 32) as u32),
            ])
        }
        #[rustc_legacy_const_generics(2)]
        pub unsafe fn vextq_f32<const N: i32>(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            let all = [a.0[0], a.0[1], a.0[2], a.0[3], b.0[0], b.0[1], b.0[2], b.0[3]];
            let k = (N & 3) as usize;
            float32x4_t([all[k], all[k + 1], all[k + 2], all[k + 3]])
        }
        #[rustc_legacy_const_generics(2)]
        pub unsafe fn vextq_u32<const N: i32>(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            let all = [a.0[0], a.0[1], a.0[2], a.0[3], b.0[0], b.0[1], b.0[2], b.0[3]];
            let k = (N & 3) as usize;
            uint32x4_t([all[k], all[k + 1], all[k + 2], all[k + 3]])
        }
        pub unsafe fn vrev64q_f32(a: float32x4_t) -> float32x4_t {
            float32x4_t([a.0[1], a.0[0], a.0[3], a.0[2]])
        }
        pub unsafe fn vtrn1q_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            float32x4_t([a.0[0], b.0[0], a.0[2], b.0[2]])
        }
        pub unsafe fn vtrn2q_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            float32x4_t([a.0[1], b.0[1], a.0[3], b.0[3]])
        }
        pub unsafe fn vuzp1q_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            float32x4_t([a.0[0], a.0[2], b.0[0], b.0[2]])
        }
        pub unsafe fn vuzp2q_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            float32x4_t([a.0[1], a.0[3], b.0[1], b.0[3]])
        }
        pub unsafe fn vzip1q_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            float32x4_t([a.0[0], b.0[0], a.0[1], b.0[1]])
        }
        pub unsafe fn vzip2q_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            float32x4_t([a.0[2], b.0[2], a.0[3], b.0[3]])
        }
        pub unsafe fn vzip2q_u64(a: uint64x2_t, b: uint64x2_t) -> uint64x2_t {
            uint64x2_t([a.0[1], b.0[1]])
        }
        #[inline]
        fn __f32_round_ties_even(x: f32) -> f32 {
            let f = x.floor();
            let diff = x - f;
            if diff < 0.5 {
                f
            } else if diff > 0.5 {
                f + 1.0
            } else if (f * 0.5).trunc() * 2.0 == f {
                f
            } else {
                f + 1.0
            }
        }
        pub unsafe fn vrndaq_f32(a: float32x4_t) -> float32x4_t {
            float32x4_t([a.0[0].round(), a.0[1].round(), a.0[2].round(), a.0[3].round()])
        }
        pub unsafe fn vrndmq_f32(a: float32x4_t) -> float32x4_t {
            float32x4_t([a.0[0].floor(), a.0[1].floor(), a.0[2].floor(), a.0[3].floor()])
        }
        pub unsafe fn vrndnq_f32(a: float32x4_t) -> float32x4_t {
            float32x4_t([
                __f32_round_ties_even(a.0[0]),
                __f32_round_ties_even(a.0[1]),
                __f32_round_ties_even(a.0[2]),
                __f32_round_ties_even(a.0[3]),
            ])
        }
        pub unsafe fn vrndpq_f32(a: float32x4_t) -> float32x4_t {
            float32x4_t([a.0[0].ceil(), a.0[1].ceil(), a.0[2].ceil(), a.0[3].ceil()])
        }
        pub unsafe fn vrndq_f32(a: float32x4_t) -> float32x4_t {
            float32x4_t([a.0[0].trunc(), a.0[1].trunc(), a.0[2].trunc(), a.0[3].trunc()])
        }
        pub unsafe fn vreinterpret_s32_u32(a: uint32x2_t) -> int32x2_t {
            crate::mem::transmute::<uint32x2_t, int32x2_t>(a)
        }
        pub unsafe fn vreinterpret_s32_u64(a: uint64x1_t) -> int32x2_t {
            crate::mem::transmute::<uint64x1_t, int32x2_t>(a)
        }
        pub unsafe fn vreinterpret_u16_s32(a: int32x2_t) -> uint16x4_t {
            crate::mem::transmute::<int32x2_t, uint16x4_t>(a)
        }
        pub unsafe fn vreinterpret_u32_s32(a: int32x2_t) -> uint32x2_t {
            crate::mem::transmute::<int32x2_t, uint32x2_t>(a)
        }
        pub unsafe fn vreinterpretq_s16_s32(a: int32x4_t) -> int16x8_t {
            crate::mem::transmute::<int32x4_t, int16x8_t>(a)
        }
        pub unsafe fn vreinterpretq_s32_u32(a: uint32x4_t) -> int32x4_t {
            crate::mem::transmute::<uint32x4_t, int32x4_t>(a)
        }
        pub unsafe fn vreinterpretq_s8_u8(a: uint8x16_t) -> int8x16_t {
            crate::mem::transmute::<uint8x16_t, int8x16_t>(a)
        }
        pub unsafe fn vreinterpretq_u16_s8(a: int8x16_t) -> uint16x8_t {
            crate::mem::transmute::<int8x16_t, uint16x8_t>(a)
        }
        pub unsafe fn vreinterpretq_u16_u32(a: uint32x4_t) -> uint16x8_t {
            crate::mem::transmute::<uint32x4_t, uint16x8_t>(a)
        }
        pub unsafe fn vreinterpretq_u32_u16(a: uint16x8_t) -> uint32x4_t {
            crate::mem::transmute::<uint16x8_t, uint32x4_t>(a)
        }
        pub unsafe fn vreinterpretq_u32_u64(a: uint64x2_t) -> uint32x4_t {
            crate::mem::transmute::<uint64x2_t, uint32x4_t>(a)
        }
        pub unsafe fn vreinterpretq_u8_s16(a: int16x8_t) -> uint8x16_t {
            crate::mem::transmute::<int16x8_t, uint8x16_t>(a)
        }
        pub unsafe fn vreinterpretq_u8_u16(a: uint16x8_t) -> uint8x16_t {
            crate::mem::transmute::<uint16x8_t, uint8x16_t>(a)
        }
        pub unsafe fn vreinterpretq_u8_u32(a: uint32x4_t) -> uint8x16_t {
            crate::mem::transmute::<uint32x4_t, uint8x16_t>(a)
        }
        pub unsafe fn vreinterpretq_u8_u64(a: uint64x2_t) -> uint8x16_t {
            crate::mem::transmute::<uint64x2_t, uint8x16_t>(a)
        }
        pub unsafe fn vld1_u16(ptr: *const u16) -> uint16x4_t {
            uint16x4_t([*ptr, *ptr.add(1), *ptr.add(2), *ptr.add(3)])
        }
        pub unsafe fn vst1q_u8(ptr: *mut u8, a: uint8x16_t) {
            let mut i: usize = 0;
            while i < 16 {
                *ptr.add(i) = a.0[i];
                i += 1;
            }
        }
        pub unsafe fn vdup_n_s32(val: i32) -> int32x2_t {
            int32x2_t([val, val])
        }
        pub unsafe fn vdup_n_u32(val: u32) -> uint32x2_t {
            uint32x2_t([val, val])
        }
        pub unsafe fn vdupq_n_s8(val: i8) -> int8x16_t {
            int8x16_t([val; 16])
        }
        pub unsafe fn vdupq_n_u16(val: u16) -> uint16x8_t {
            uint16x8_t([val; 8])
        }
        pub unsafe fn vdupq_n_u64(val: u64) -> uint64x2_t {
            uint64x2_t([val, val])
        }
        pub unsafe fn vcreate_u64(a: u64) -> uint64x1_t {
            uint64x1_t([a])
        }
        pub unsafe fn vcombine_s32(a: int32x2_t, b: int32x2_t) -> int32x4_t {
            int32x4_t([a.0[0], a.0[1], b.0[0], b.0[1]])
        }
        pub unsafe fn vget_low_u8(a: uint8x16_t) -> uint8x8_t {
            uint8x8_t([a.0[0], a.0[1], a.0[2], a.0[3], a.0[4], a.0[5], a.0[6], a.0[7]])
        }
        pub unsafe fn vget_high_u8(a: uint8x16_t) -> uint8x8_t {
            uint8x8_t([a.0[8], a.0[9], a.0[10], a.0[11], a.0[12], a.0[13], a.0[14], a.0[15]])
        }
        pub unsafe fn vget_low_u16(a: uint16x8_t) -> uint16x4_t {
            uint16x4_t([a.0[0], a.0[1], a.0[2], a.0[3]])
        }
        pub unsafe fn vget_high_u16(a: uint16x8_t) -> uint16x4_t {
            uint16x4_t([a.0[4], a.0[5], a.0[6], a.0[7]])
        }
        pub unsafe fn vget_low_u32(a: uint32x4_t) -> uint32x2_t {
            uint32x2_t([a.0[0], a.0[1]])
        }
        pub unsafe fn vget_high_u32(a: uint32x4_t) -> uint32x2_t {
            uint32x2_t([a.0[2], a.0[3]])
        }
        #[rustc_legacy_const_generics(1)]
        pub unsafe fn vget_lane_u32<const IMM5: i32>(a: uint32x2_t) -> u32 {
            a.0[(IMM5 & 1) as usize]
        }
        #[rustc_legacy_const_generics(1)]
        pub unsafe fn vgetq_lane_u8<const IMM5: i32>(a: uint8x16_t) -> u8 {
            a.0[(IMM5 & 15) as usize]
        }
        pub unsafe fn vaddq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i].wrapping_add(b.0[i]);
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vaddvq_u32(a: uint32x4_t) -> u32 {
            a.0[0].wrapping_add(a.0[1]).wrapping_add(a.0[2]).wrapping_add(a.0[3])
        }
        pub unsafe fn vaddw_u8(a: uint16x8_t, b: uint8x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i].wrapping_add(b.0[i] as u16);
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vaddw_high_u8(a: uint16x8_t, b: uint8x16_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i].wrapping_add(b.0[i + 8] as u16);
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vcgtzq_s8(a: int8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = if a.0[i] > 0 { 0xFF } else { 0 };
                i += 1;
            }
            uint8x16_t(out)
        }
        #[rustc_legacy_const_generics(2)]
        pub unsafe fn vextq_u8<const N: i32>(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let k = (N & 15) as usize;
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                let idx = k + i;
                out[i] = if idx < 16 { a.0[idx] } else { b.0[idx - 16] };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vmaxvq_u8(a: uint8x16_t) -> u8 {
            let mut m = a.0[0];
            let mut i: usize = 1;
            while i < 16 {
                if a.0[i] > m {
                    m = a.0[i];
                }
                i += 1;
            }
            m
        }
        pub unsafe fn vrev32q_u16(a: uint16x8_t) -> uint16x8_t {
            uint16x8_t([a.0[1], a.0[0], a.0[3], a.0[2], a.0[5], a.0[4], a.0[7], a.0[6]])
        }
        pub unsafe fn vpadd_u32(a: uint32x2_t, b: uint32x2_t) -> uint32x2_t {
            uint32x2_t([a.0[0].wrapping_add(a.0[1]), b.0[0].wrapping_add(b.0[1])])
        }
        pub unsafe fn vpaddlq_u8(a: uint8x16_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = (a.0[i * 2] as u16).wrapping_add(a.0[i * 2 + 1] as u16);
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vpadalq_u8(a: uint16x8_t, b: uint8x16_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i]
                    .wrapping_add(b.0[i * 2] as u16)
                    .wrapping_add(b.0[i * 2 + 1] as u16);
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vpadalq_u16(a: uint32x4_t, b: uint16x8_t) -> uint32x4_t {
            let mut out = [0u32; 4];
            let mut i: usize = 0;
            while i < 4 {
                out[i] = a.0[i]
                    .wrapping_add(b.0[i * 2] as u32)
                    .wrapping_add(b.0[i * 2 + 1] as u32);
                i += 1;
            }
            uint32x4_t(out)
        }
        pub unsafe fn vmlal_u16(a: uint32x4_t, b: uint16x4_t, c: uint16x4_t) -> uint32x4_t {
            uint32x4_t([
                a.0[0].wrapping_add((b.0[0] as u32).wrapping_mul(c.0[0] as u32)),
                a.0[1].wrapping_add((b.0[1] as u32).wrapping_mul(c.0[1] as u32)),
                a.0[2].wrapping_add((b.0[2] as u32).wrapping_mul(c.0[2] as u32)),
                a.0[3].wrapping_add((b.0[3] as u32).wrapping_mul(c.0[3] as u32)),
            ])
        }
        pub unsafe fn vmlal_high_u16(a: uint32x4_t, b: uint16x8_t, c: uint16x8_t) -> uint32x4_t {
            uint32x4_t([
                a.0[0].wrapping_add((b.0[4] as u32).wrapping_mul(c.0[4] as u32)),
                a.0[1].wrapping_add((b.0[5] as u32).wrapping_mul(c.0[5] as u32)),
                a.0[2].wrapping_add((b.0[6] as u32).wrapping_mul(c.0[6] as u32)),
                a.0[3].wrapping_add((b.0[7] as u32).wrapping_mul(c.0[7] as u32)),
            ])
        }
        pub unsafe fn vmla_n_s32(a: int32x2_t, b: int32x2_t, n: i32) -> int32x2_t {
            int32x2_t([
                a.0[0].wrapping_add(b.0[0].wrapping_mul(n)),
                a.0[1].wrapping_add(b.0[1].wrapping_mul(n)),
            ])
        }
        pub unsafe fn vmlaq_n_s16(a: int16x8_t, b: int16x8_t, n: i16) -> int16x8_t {
            let mut out = [0i16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i].wrapping_add(b.0[i].wrapping_mul(n));
                i += 1;
            }
            int16x8_t(out)
        }
        pub unsafe fn vmlaq_n_s32(a: int32x4_t, b: int32x4_t, n: i32) -> int32x4_t {
            int32x4_t([
                a.0[0].wrapping_add(b.0[0].wrapping_mul(n)),
                a.0[1].wrapping_add(b.0[1].wrapping_mul(n)),
                a.0[2].wrapping_add(b.0[2].wrapping_mul(n)),
                a.0[3].wrapping_add(b.0[3].wrapping_mul(n)),
            ])
        }
        #[inline]
        fn __sqdmulh_i16(a: i16, b: i16) -> i16 {
            if a == i16::MIN && b == i16::MIN {
                i16::MAX
            } else {
                (((a as i32) * (b as i32)) >> 15) as i16
            }
        }
        #[inline]
        fn __sqdmulh_i32(a: i32, b: i32) -> i32 {
            if a == i32::MIN && b == i32::MIN {
                i32::MAX
            } else {
                (((a as i64) * (b as i64)) >> 31) as i32
            }
        }
        pub unsafe fn vqdmulh_n_s32(a: int32x2_t, n: i32) -> int32x2_t {
            int32x2_t([__sqdmulh_i32(a.0[0], n), __sqdmulh_i32(a.0[1], n)])
        }
        pub unsafe fn vqdmulhq_n_s16(a: int16x8_t, n: i16) -> int16x8_t {
            let mut out = [0i16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = __sqdmulh_i16(a.0[i], n);
                i += 1;
            }
            int16x8_t(out)
        }
        pub unsafe fn vqdmulhq_n_s32(a: int32x4_t, n: i32) -> int32x4_t {
            int32x4_t([
                __sqdmulh_i32(a.0[0], n),
                __sqdmulh_i32(a.0[1], n),
                __sqdmulh_i32(a.0[2], n),
                __sqdmulh_i32(a.0[3], n),
            ])
        }
        #[rustc_legacy_const_generics(1)]
        pub unsafe fn vshll_n_u16<const N: i32>(a: uint16x4_t) -> uint32x4_t {
            let s = N as u32;
            uint32x4_t([
                (a.0[0] as u32) << s,
                (a.0[1] as u32) << s,
                (a.0[2] as u32) << s,
                (a.0[3] as u32) << s,
            ])
        }
        #[rustc_legacy_const_generics(1)]
        pub unsafe fn vshlq_n_u32<const N: i32>(a: uint32x4_t) -> uint32x4_t {
            let s = N as u32;
            uint32x4_t([a.0[0] << s, a.0[1] << s, a.0[2] << s, a.0[3] << s])
        }
        #[rustc_legacy_const_generics(1)]
        pub unsafe fn vshr_n_u32<const N: i32>(a: uint32x2_t) -> uint32x2_t {
            if N >= 32 {
                uint32x2_t([0, 0])
            } else {
                let s = N as u32;
                uint32x2_t([a.0[0] >> s, a.0[1] >> s])
            }
        }
        #[rustc_legacy_const_generics(1)]
        pub unsafe fn vshrq_n_u32<const N: i32>(a: uint32x4_t) -> uint32x4_t {
            if N >= 32 {
                uint32x4_t([0, 0, 0, 0])
            } else {
                let s = N as u32;
                uint32x4_t([a.0[0] >> s, a.0[1] >> s, a.0[2] >> s, a.0[3] >> s])
            }
        }
        pub unsafe fn vmovq_n_u8(val: u8) -> uint8x16_t {
            uint8x16_t([val; 16])
        }
        pub unsafe fn veorq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = a.0[i] ^ b.0[i];
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vcgtq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = if a.0[i] > b.0[i] { 0xFF } else { 0 };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vqsubq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = a.0[i].saturating_sub(b.0[i]);
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vceqzq_u8(a: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = if a.0[i] == 0 { 0xFF } else { 0 };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vaddq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = a.0[i].wrapping_add(b.0[i]);
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vsubq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = a.0[i].wrapping_sub(b.0[i]);
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vaddlvq_u8(a: uint8x16_t) -> u16 {
            let mut sum: u16 = 0;
            let mut i: usize = 0;
            while i < 16 {
                sum = sum.wrapping_add(a.0[i] as u16);
                i += 1;
            }
            sum
        }
        pub unsafe fn vcgtq_s8(a: int8x16_t, b: int8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = if a.0[i] > b.0[i] { 0xFF } else { 0 };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vcltq_s8(a: int8x16_t, b: int8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = if a.0[i] < b.0[i] { 0xFF } else { 0 };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vcltq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = if a.0[i] < b.0[i] { 0xFF } else { 0 };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vcgeq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = if a.0[i] >= b.0[i] { 0xFF } else { 0 };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vbslq_u8(mask: uint8x16_t, a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = (a.0[i] & mask.0[i]) | (b.0[i] & !mask.0[i]);
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vbslq_s8(mask: uint8x16_t, a: int8x16_t, b: int8x16_t) -> int8x16_t {
            let mut out = [0i8; 16];
            let mut i: usize = 0;
            while i < 16 {
                let m = mask.0[i];
                out[i] = (((a.0[i] as u8) & m) | ((b.0[i] as u8) & !m)) as i8;
                i += 1;
            }
            int8x16_t(out)
        }
        pub unsafe fn vbslq_u16(mask: uint16x8_t, a: uint16x8_t, b: uint16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = (a.0[i] & mask.0[i]) | (b.0[i] & !mask.0[i]);
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vbslq_u32(mask: uint32x4_t, a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            let mut out = [0u32; 4];
            let mut i: usize = 0;
            while i < 4 {
                out[i] = (a.0[i] & mask.0[i]) | (b.0[i] & !mask.0[i]);
                i += 1;
            }
            uint32x4_t(out)
        }
        pub unsafe fn vbslq_u64(mask: uint64x2_t, a: uint64x2_t, b: uint64x2_t) -> uint64x2_t {
            let mut out = [0u64; 2];
            let mut i: usize = 0;
            while i < 2 {
                out[i] = (a.0[i] & mask.0[i]) | (b.0[i] & !mask.0[i]);
                i += 1;
            }
            uint64x2_t(out)
        }
        pub unsafe fn vminvq_u8(a: uint8x16_t) -> u8 {
            let mut m = a.0[0];
            let mut i: usize = 1;
            while i < 16 {
                if a.0[i] < m {
                    m = a.0[i];
                }
                i += 1;
            }
            m
        }
        pub unsafe fn vminvq_u32(a: uint32x4_t) -> u32 {
            let mut m = a.0[0];
            let mut i: usize = 1;
            while i < 4 {
                if a.0[i] < m {
                    m = a.0[i];
                }
                i += 1;
            }
            m
        }
        pub unsafe fn vcleq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = if a.0[i] <= b.0[i] { 0xFFFFu16 } else { 0u16 };
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vqaddq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = a.0[i].saturating_add(b.0[i]);
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vcvtnq_s32_f32(a: float32x4_t) -> int32x4_t {
            let mut out = [0i32; 4];
            let mut i: usize = 0;
            while i < 4 {
                let x = a.0[i];
                out[i] = if x != x {
                    0
                } else if x >= 2147483647.5f32 {
                    i32::MAX
                } else if x <= -2147483648.0f32 {
                    i32::MIN
                } else {
                    let f = x.floor();
                    let d = x - f;
                    let r = if d > 0.5f32 {
                        f + 1.0f32
                    } else if d < 0.5f32 {
                        f
                    } else {
                        let fi = f as i64;
                        if (fi & 1) == 0 { f } else { f + 1.0f32 }
                    };
                    r as i32
                };
                i += 1;
            }
            int32x4_t(out)
        }
        pub unsafe fn vrecpeq_f32(a: float32x4_t) -> float32x4_t {
            let mut out = [0.0f32; 4];
            let mut i: usize = 0;
            while i < 4 {
                out[i] = 1.0f32 / a.0[i];
                i += 1;
            }
            float32x4_t(out)
        }
        pub unsafe fn vrsqrteq_f32(a: float32x4_t) -> float32x4_t {
            let mut out = [0.0f32; 4];
            let mut i: usize = 0;
            while i < 4 {
                out[i] = 1.0f32 / a.0[i].sqrt();
                i += 1;
            }
            float32x4_t(out)
        }
        pub unsafe fn vrecpsq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            let mut out = [0.0f32; 4];
            let mut i: usize = 0;
            while i < 4 {
                out[i] = 2.0f32 - a.0[i] * b.0[i];
                i += 1;
            }
            float32x4_t(out)
        }
        pub unsafe fn vrsqrtsq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            let mut out = [0.0f32; 4];
            let mut i: usize = 0;
            while i < 4 {
                out[i] = (3.0f32 - a.0[i] * b.0[i]) * 0.5f32;
                i += 1;
            }
            float32x4_t(out)
        }
        pub unsafe fn vmvnq_u16(a: uint16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = !a.0[i];
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vbslq_s32(mask: uint32x4_t, a: int32x4_t, b: int32x4_t) -> int32x4_t {
            let mut out = [0i32; 4];
            let mut i: usize = 0;
            while i < 4 {
                let m = mask.0[i];
                out[i] = (((a.0[i] as u32) & m) | ((b.0[i] as u32) & !m)) as i32;
                i += 1;
            }
            int32x4_t(out)
        }
        pub unsafe fn vceqq_s32(a: int32x4_t, b: int32x4_t) -> uint32x4_t {
            let mut out = [0u32; 4];
            let mut i: usize = 0;
            while i < 4 {
                out[i] = if a.0[i] == b.0[i] { 0xFFFF_FFFFu32 } else { 0u32 };
                i += 1;
            }
            uint32x4_t(out)
        }
        pub unsafe fn vcgtq_s32(a: int32x4_t, b: int32x4_t) -> uint32x4_t {
            let mut out = [0u32; 4];
            let mut i: usize = 0;
            while i < 4 {
                out[i] = if a.0[i] > b.0[i] { 0xFFFF_FFFFu32 } else { 0u32 };
                i += 1;
            }
            uint32x4_t(out)
        }
        pub unsafe fn vceqq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            let mut out = [0u32; 4];
            let mut i: usize = 0;
            while i < 4 {
                out[i] = if a.0[i] == b.0[i] { 0xFFFF_FFFFu32 } else { 0u32 };
                i += 1;
            }
            uint32x4_t(out)
        }
        #[cfg_attr(badc_next, rustc_legacy_const_generics(1))]
        pub unsafe fn vshrq_n_u16<const N: i32>(a: uint16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = if N >= 16 { 0u16 } else { a.0[i] >> (N as u32) };
                i += 1;
            }
            uint16x8_t(out)
        }
        #[cfg_attr(badc_next, rustc_legacy_const_generics(1))]
        pub unsafe fn vshlq_n_u16<const N: i32>(a: uint16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = if N >= 16 { 0u16 } else { a.0[i] << (N as u32) };
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vzip1q_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 8 {
                out[i * 2] = a.0[i];
                out[i * 2 + 1] = b.0[i];
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vzip2q_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 8 {
                out[i * 2] = a.0[i + 8];
                out[i * 2 + 1] = b.0[i + 8];
                i += 1;
            }
            uint8x16_t(out)
        }
        #[rustc_legacy_const_generics(2)]
        pub unsafe fn vsetq_lane_u8<const LANE: i32>(val: u8, mut a: uint8x16_t) -> uint8x16_t {
            a.0[(LANE & 15) as usize] = val;
            a
        }
        pub unsafe fn vandq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i] & b.0[i];
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vorrq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i] | b.0[i];
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vsubq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i].wrapping_sub(b.0[i]);
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vmulq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i].wrapping_mul(b.0[i]);
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vmaxq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = if a.0[i] > b.0[i] { a.0[i] } else { b.0[i] };
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vminq_u16(a: uint16x8_t, b: uint16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = if a.0[i] < b.0[i] { a.0[i] } else { b.0[i] };
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vmaxq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = if a.0[i] > b.0[i] { a.0[i] } else { b.0[i] };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vminq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = if a.0[i] < b.0[i] { a.0[i] } else { b.0[i] };
                i += 1;
            }
            uint8x16_t(out)
        }
        pub unsafe fn vmaxq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t {
            let mut out = [0.0f32; 4];
            let mut i: usize = 0;
            while i < 4 {
                out[i] = if a.0[i] > b.0[i] { a.0[i] } else { b.0[i] };
                i += 1;
            }
            float32x4_t(out)
        }
        pub unsafe fn vsqrtq_f32(a: float32x4_t) -> float32x4_t {
            let mut out = [0.0f32; 4];
            let mut i: usize = 0;
            while i < 4 {
                out[i] = a.0[i].sqrt();
                i += 1;
            }
            float32x4_t(out)
        }
        pub unsafe fn vcvtq_s32_f32(a: float32x4_t) -> int32x4_t {
            let mut out = [0i32; 4];
            let mut i: usize = 0;
            while i < 4 {
                out[i] = a.0[i] as i32;
                i += 1;
            }
            int32x4_t(out)
        }
        pub unsafe fn vreinterpretq_s16_u16(a: uint16x8_t) -> int16x8_t {
            let mut out = [0i16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i] as i16;
                i += 1;
            }
            int16x8_t(out)
        }
        pub unsafe fn vreinterpretq_u16_s16(a: int16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = a.0[i] as u16;
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vzip1q_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([a.0[0], b.0[0], a.0[1], b.0[1]])
        }
        pub unsafe fn vzip2q_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t {
            uint32x4_t([a.0[2], b.0[2], a.0[3], b.0[3]])
        }
        pub unsafe fn vld1q_dup_u8(ptr: *const u8) -> uint8x16_t {
            uint8x16_t([*ptr; 16])
        }
        pub unsafe fn vqaddq_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t {
            let mut out = [0i8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = a.0[i].saturating_add(b.0[i]);
                i += 1;
            }
            int8x16_t(out)
        }
        pub unsafe fn vqsubq_s8(a: int8x16_t, b: int8x16_t) -> int8x16_t {
            let mut out = [0i8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = a.0[i].saturating_sub(b.0[i]);
                i += 1;
            }
            int8x16_t(out)
        }
        pub unsafe fn vcltq_s16(a: int16x8_t, b: int16x8_t) -> uint16x8_t {
            let mut out = [0u16; 8];
            let mut i: usize = 0;
            while i < 8 {
                out[i] = if a.0[i] < b.0[i] { 0xFFFFu16 } else { 0u16 };
                i += 1;
            }
            uint16x8_t(out)
        }
        pub unsafe fn vaddv_u8(a: uint8x8_t) -> u8 {
            let mut sum: u8 = 0;
            let mut i: usize = 0;
            while i < 8 {
                sum = sum.wrapping_add(a.0[i]);
                i += 1;
            }
            sum
        }
        #[cfg_attr(badc_next, rustc_legacy_const_generics(2))]
        pub unsafe fn vsetq_lane_s16<const LANE: i32>(a: i16, mut b: int16x8_t) -> int16x8_t {
            b.0[LANE as usize] = a;
            b
        }
        #[cfg_attr(badc_next, rustc_legacy_const_generics(2))]
        pub unsafe fn vsetq_lane_s32<const LANE: i32>(a: i32, mut b: int32x4_t) -> int32x4_t {
            b.0[LANE as usize] = a;
            b
        }
        pub unsafe fn vuzp1q_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            uint8x16_t([
                a.0[0], a.0[2], a.0[4], a.0[6], a.0[8], a.0[10], a.0[12], a.0[14],
                b.0[0], b.0[2], b.0[4], b.0[6], b.0[8], b.0[10], b.0[12], b.0[14],
            ])
        }
        pub unsafe fn vrhaddq_u8(a: uint8x16_t, b: uint8x16_t) -> uint8x16_t {
            let mut out = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 {
                out[i] = (((a.0[i] as u16) + (b.0[i] as u16) + 1) >> 1) as u8;
                i += 1;
            }
            uint8x16_t(out)
        }
    }
    pub mod x86_64 {
        pub use crate::__arch_x86::*;
    }
    pub mod x86 {
        pub use crate::__arch_x86::*;
    }
}

