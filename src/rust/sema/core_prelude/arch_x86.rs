pub mod __arch_x86 {
    use crate::arch::asm;

    #[repr(simd)]
    #[derive(Copy, Clone, Debug)]
    pub struct __m128(pub [f32; 4]);
    #[repr(simd)]
    #[derive(Copy, Clone, Debug)]
    pub struct __m128d(pub [f64; 2]);
    #[repr(simd)]
    #[derive(Copy, Clone, Debug)]
    pub struct __m128i(pub [u8; 16]);

    #[repr(simd)]
    #[derive(Copy, Clone, Debug)]
    pub struct __m256(pub [f32; 8]);
    #[repr(simd)]
    #[derive(Copy, Clone, Debug)]
    pub struct __m256d(pub [f64; 4]);
    #[repr(simd)]
    #[derive(Copy, Clone, Debug)]
    pub struct __m256i(pub [u8; 32]);

    #[repr(simd)]
    #[derive(Copy, Clone, Debug)]
    pub struct __m512(pub [f32; 16]);
    #[repr(simd)]
    #[derive(Copy, Clone, Debug)]
    pub struct __m512d(pub [f64; 8]);
    #[repr(simd)]
    #[derive(Copy, Clone, Debug)]
    pub struct __m512i(pub [u8; 64]);

    pub type __mmask8 = u8;
    pub type __mmask16 = u16;
    pub type __mmask32 = u32;
    pub type __mmask64 = u64;

    #[derive(Copy, Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
    pub struct CpuidResult {
        pub eax: u32,
        pub ebx: u32,
        pub ecx: u32,
        pub edx: u32,
    }

    pub const _MM_HINT_T0: i32 = 3;
    pub const _MM_HINT_T1: i32 = 2;
    pub const _MM_HINT_T2: i32 = 1;
    pub const _MM_HINT_NTA: i32 = 0;
    pub const _XCR_XFEATURE_ENABLED_MASK: u32 = 0;

    #[inline]
    fn __r_u16(b: &[u8], i: usize) -> u16 {
        let o = i * 2;
        u16::from_le_bytes([b[o], b[o + 1]])
    }
    #[inline]
    fn __w_u16(b: &mut [u8], i: usize, v: u16) {
        let bs = v.to_le_bytes();
        let o = i * 2;
        b[o] = bs[0];
        b[o + 1] = bs[1];
    }
    #[inline]
    fn __r_u32(b: &[u8], i: usize) -> u32 {
        let o = i * 4;
        u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
    }
    #[inline]
    fn __w_u32(b: &mut [u8], i: usize, v: u32) {
        let bs = v.to_le_bytes();
        let o = i * 4;
        b[o] = bs[0];
        b[o + 1] = bs[1];
        b[o + 2] = bs[2];
        b[o + 3] = bs[3];
    }
    #[inline]
    fn __r_u64(b: &[u8], i: usize) -> u64 {
        let o = i * 8;
        u64::from_le_bytes([
            b[o], b[o + 1], b[o + 2], b[o + 3], b[o + 4], b[o + 5], b[o + 6], b[o + 7],
        ])
    }
    #[inline]
    fn __w_u64(b: &mut [u8], i: usize, v: u64) {
        let bs = v.to_le_bytes();
        let o = i * 8;
        let mut k = 0;
        while k < 8 {
            b[o + k] = bs[k];
            k += 1;
        }
    }
    #[inline]
    fn __clmul64(a: u64, b: u64) -> (u64, u64) {
        let mut lo: u64 = 0;
        let mut hi: u64 = 0;
        let mut i: u32 = 0;
        while i < 64 {
            if ((b >> i) & 1) != 0 {
                lo ^= a << i;
                if i > 0 {
                    hi ^= a >> (64 - i);
                }
            }
            i += 1;
        }
        (lo, hi)
    }

    // The instructions set the carry flag if they have a number, and else write zero (Intel SDM,
    // volume 1, 7.3.17).
    #[target_feature(enable = "rdrand")]
    pub fn _rdrand16_step(val: &mut u16) -> i32 {
        let has_number: u8;
        unsafe {
            asm!("rdrand {0:x}", "setc {1}", out(reg) *val, out(reg_byte) has_number,
                options(nomem, nostack));
        }
        i32::from(has_number)
    }

    #[target_feature(enable = "rdrand")]
    pub fn _rdrand32_step(val: &mut u32) -> i32 {
        let has_number: u8;
        unsafe {
            asm!("rdrand {0:e}", "setc {1}", out(reg) *val, out(reg_byte) has_number,
                options(nomem, nostack));
        }
        i32::from(has_number)
    }

    #[target_feature(enable = "rdrand")]
    pub fn _rdrand64_step(val: &mut u64) -> i32 {
        let has_number: u8;
        unsafe {
            asm!("rdrand {0}", "setc {1}", out(reg) *val, out(reg_byte) has_number,
                options(nomem, nostack));
        }
        i32::from(has_number)
    }

    #[target_feature(enable = "rdseed")]
    pub fn _rdseed16_step(val: &mut u16) -> i32 {
        let has_number: u8;
        unsafe {
            asm!("rdseed {0:x}", "setc {1}", out(reg) *val, out(reg_byte) has_number,
                options(nomem, nostack));
        }
        i32::from(has_number)
    }

    #[target_feature(enable = "rdseed")]
    pub fn _rdseed32_step(val: &mut u32) -> i32 {
        let has_number: u8;
        unsafe {
            asm!("rdseed {0:e}", "setc {1}", out(reg) *val, out(reg_byte) has_number,
                options(nomem, nostack));
        }
        i32::from(has_number)
    }

    #[target_feature(enable = "rdseed")]
    pub fn _rdseed64_step(val: &mut u64) -> i32 {
        let has_number: u8;
        unsafe {
            asm!("rdseed {0}", "setc {1}", out(reg) *val, out(reg_byte) has_number,
                options(nomem, nostack));
        }
        i32::from(has_number)
    }

    pub unsafe fn _rdtsc() -> u64 {
        #[cfg(target_arch = "x86_64")]
        {
            let lo: u32;
            let hi: u32;
            asm!("rdtsc", out("eax") lo, out("edx") hi, options(nomem, nostack));
            ((hi as u64) << 32) | (lo as u64)
        }
        #[cfg(not(target_arch = "x86_64"))]
        {
            0
        }
    }

    pub unsafe fn __rdtscp(aux: *mut u32) -> u64 {
        #[cfg(target_arch = "x86_64")]
        {
            let lo: u32;
            let hi: u32;
            let c: u32;
            asm!("rdtscp", out("eax") lo, out("edx") hi, out("ecx") c, options(nomem, nostack));
            *aux = c;
            ((hi as u64) << 32) | (lo as u64)
        }
        #[cfg(not(target_arch = "x86_64"))]
        {
            *aux = 0;
            0
        }
    }

    pub fn __cpuid_count(leaf: u32, sub_leaf: u32) -> CpuidResult {
        unsafe {
            #[cfg(target_arch = "x86_64")]
            {
                let eax: u32;
                let ebx: u32;
                let ecx: u32;
                let edx: u32;
                asm!(
                    "cpuid",
                    inout("eax") leaf => eax,
                    out("ebx") ebx,
                    inout("ecx") sub_leaf => ecx,
                    out("edx") edx,
                    options(nomem, nostack),
                );
                CpuidResult { eax, ebx, ecx, edx }
            }
            #[cfg(not(target_arch = "x86_64"))]
            {
                let _ = (leaf, sub_leaf);
                CpuidResult { eax: 0, ebx: 0, ecx: 0, edx: 0 }
            }
        }
    }

    pub fn __cpuid(leaf: u32) -> CpuidResult {
        __cpuid_count(leaf, 0)
    }

    pub fn __get_cpuid_max(leaf: u32) -> (u32, u32) {
        let r = __cpuid(leaf);
        (r.eax, r.ebx)
    }

    #[target_feature(enable = "xsave")]
    pub unsafe fn _xgetbv(xcr: u32) -> u64 {
        #[cfg(target_arch = "x86_64")]
        {
            let lo: u32;
            let hi: u32;
            asm!("xgetbv", in("ecx") xcr, out("eax") lo, out("edx") hi, options(nomem, nostack));
            ((hi as u64) << 32) | (lo as u64)
        }
        #[cfg(not(target_arch = "x86_64"))]
        {
            let _ = xcr;
            0
        }
    }

    pub fn _mm_pause() {
        crate::hint::spin_loop();
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_lfence() {
        crate::sync::atomic::fence(crate::sync::atomic::Ordering::Acquire);
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_sfence() {
        crate::sync::atomic::fence(crate::sync::atomic::Ordering::Release);
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_mfence() {
        crate::sync::atomic::fence(crate::sync::atomic::Ordering::SeqCst);
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "sse")]
    pub fn _mm_prefetch<const STRATEGY: i32>(_p: *const i8) {}

    // 128-bit integer loads, stores, constructors, casts
    #[target_feature(enable = "sse2")]
    pub fn _mm_setzero_si128() -> __m128i {
        __m128i([0u8; 16])
    }
    #[target_feature(enable = "sse2")]
    pub unsafe fn _mm_load_si128(mem_addr: *const __m128i) -> __m128i {
        _mm_loadu_si128(mem_addr)
    }
    #[target_feature(enable = "sse2")]
    pub unsafe fn _mm_loadu_si128(mem_addr: *const __m128i) -> __m128i {
        let p = mem_addr as *const u8;
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 16 {
            out[i] = *p.add(i);
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "avx512f,avx512vl")]
    pub unsafe fn _mm_loadu_epi32(mem_addr: *const i32) -> __m128i {
        _mm_loadu_si128(mem_addr as *const __m128i)
    }
    #[target_feature(enable = "sse3")]
    pub unsafe fn _mm_lddqu_si128(mem_addr: *const __m128i) -> __m128i {
        _mm_loadu_si128(mem_addr)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_max_epu8(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 16 {
            out[i] = if a.0[i] >= b.0[i] { a.0[i] } else { b.0[i] };
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_min_epu8(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 16 {
            out[i] = if a.0[i] <= b.0[i] { a.0[i] } else { b.0[i] };
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub unsafe fn _mm_store_si128(mem_addr: *mut __m128i, a: __m128i) {
        _mm_storeu_si128(mem_addr, a);
    }
    #[target_feature(enable = "sse2")]
    pub unsafe fn _mm_storeu_si128(mem_addr: *mut __m128i, a: __m128i) {
        let p = mem_addr as *mut u8;
        let mut i = 0;
        while i < 16 {
            *p.add(i) = a.0[i];
            i += 1;
        }
    }
    #[target_feature(enable = "avx512f,avx512vl")]
    pub unsafe fn _mm_storeu_epi32(mem_addr: *mut i32, a: __m128i) {
        _mm_storeu_si128(mem_addr as *mut __m128i, a);
    }
    #[target_feature(enable = "sse2")]
    pub unsafe fn _mm_storel_epi64(mem_addr: *mut __m128i, a: __m128i) {
        let p = mem_addr as *mut u8;
        let mut i = 0;
        while i < 8 {
            *p.add(i) = a.0[i];
            i += 1;
        }
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_set1_epi8(a: i8) -> __m128i {
        __m128i([a as u8; 16])
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_set1_epi16(a: i16) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 8 {
            __w_u16(&mut out, i, a as u16);
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_set1_epi32(a: i32) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 4 {
            __w_u32(&mut out, i, a as u32);
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_set1_epi64x(a: i64) -> __m128i {
        let mut out = [0u8; 16];
        __w_u64(&mut out, 0, a as u64);
        __w_u64(&mut out, 1, a as u64);
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_set_epi8(
        e15: i8, e14: i8, e13: i8, e12: i8, e11: i8, e10: i8, e9: i8, e8: i8,
        e7: i8, e6: i8, e5: i8, e4: i8, e3: i8, e2: i8, e1: i8, e0: i8,
    ) -> __m128i {
        __m128i([
            e0 as u8, e1 as u8, e2 as u8, e3 as u8, e4 as u8, e5 as u8, e6 as u8, e7 as u8,
            e8 as u8, e9 as u8, e10 as u8, e11 as u8, e12 as u8, e13 as u8, e14 as u8, e15 as u8,
        ])
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_setr_epi8(
        e0: i8, e1: i8, e2: i8, e3: i8, e4: i8, e5: i8, e6: i8, e7: i8,
        e8: i8, e9: i8, e10: i8, e11: i8, e12: i8, e13: i8, e14: i8, e15: i8,
    ) -> __m128i {
        __m128i([
            e0 as u8, e1 as u8, e2 as u8, e3 as u8, e4 as u8, e5 as u8, e6 as u8, e7 as u8,
            e8 as u8, e9 as u8, e10 as u8, e11 as u8, e12 as u8, e13 as u8, e14 as u8, e15 as u8,
        ])
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_set_epi32(e3: i32, e2: i32, e1: i32, e0: i32) -> __m128i {
        let mut out = [0u8; 16];
        __w_u32(&mut out, 0, e0 as u32);
        __w_u32(&mut out, 1, e1 as u32);
        __w_u32(&mut out, 2, e2 as u32);
        __w_u32(&mut out, 3, e3 as u32);
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_setr_epi32(e0: i32, e1: i32, e2: i32, e3: i32) -> __m128i {
        _mm_set_epi32(e3, e2, e1, e0)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_set_epi64x(e1: i64, e0: i64) -> __m128i {
        let mut out = [0u8; 16];
        __w_u64(&mut out, 0, e0 as u64);
        __w_u64(&mut out, 1, e1 as u64);
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_cvtsi32_si128(a: i32) -> __m128i {
        let mut out = [0u8; 16];
        __w_u32(&mut out, 0, a as u32);
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_cvtsi128_si32(a: __m128i) -> i32 {
        __r_u32(&a.0, 0) as i32
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_cvtsi64_si128(a: i64) -> __m128i {
        let mut out = [0u8; 16];
        __w_u64(&mut out, 0, a as u64);
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_cvtsi128_si64(a: __m128i) -> i64 {
        __r_u64(&a.0, 0) as i64
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_castps_si128(a: __m128) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 4 {
            __w_u32(&mut out, i, a.0[i].to_bits());
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_castsi128_ps(a: __m128i) -> __m128 {
        __m128([
            f32::from_bits(__r_u32(&a.0, 0)),
            f32::from_bits(__r_u32(&a.0, 1)),
            f32::from_bits(__r_u32(&a.0, 2)),
            f32::from_bits(__r_u32(&a.0, 3)),
        ])
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_castpd_si128(a: __m128d) -> __m128i {
        let mut out = [0u8; 16];
        __w_u64(&mut out, 0, a.0[0].to_bits());
        __w_u64(&mut out, 1, a.0[1].to_bits());
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_castsi128_pd(a: __m128i) -> __m128d {
        __m128d([
            f64::from_bits(__r_u64(&a.0, 0)),
            f64::from_bits(__r_u64(&a.0, 1)),
        ])
    }

    // 128-bit integer bitwise, arithmetic, compare, shuffle, extract
    #[target_feature(enable = "sse2")]
    pub fn _mm_and_si128(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 16 { out[i] = a.0[i] & b.0[i]; i += 1; }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_andnot_si128(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 16 { out[i] = (!a.0[i]) & b.0[i]; i += 1; }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_or_si128(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 16 { out[i] = a.0[i] | b.0[i]; i += 1; }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_xor_si128(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 16 { out[i] = a.0[i] ^ b.0[i]; i += 1; }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_add_epi8(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 16 { out[i] = a.0[i].wrapping_add(b.0[i]); i += 1; }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_sub_epi8(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 16 { out[i] = a.0[i].wrapping_sub(b.0[i]); i += 1; }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_set_epi16(
        e7: i16, e6: i16, e5: i16, e4: i16, e3: i16, e2: i16, e1: i16, e0: i16,
    ) -> __m128i {
        let mut out = [0u8; 16];
        __w_u16(&mut out, 0, e0 as u16);
        __w_u16(&mut out, 1, e1 as u16);
        __w_u16(&mut out, 2, e2 as u16);
        __w_u16(&mut out, 3, e3 as u16);
        __w_u16(&mut out, 4, e4 as u16);
        __w_u16(&mut out, 5, e5 as u16);
        __w_u16(&mut out, 6, e6 as u16);
        __w_u16(&mut out, 7, e7 as u16);
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_sub_epi16(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 8 { __w_u16(&mut out, i, __r_u16(&a.0, i).wrapping_sub(__r_u16(&b.0, i))); i += 1; }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_mullo_epi16(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 8 {
            let av = __r_u16(&a.0, i) as i16 as i32;
            let bv = __r_u16(&b.0, i) as i16 as i32;
            __w_u16(&mut out, i, (av * bv) as u16);
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_mulhi_epu16(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 8 {
            let av = __r_u16(&a.0, i) as u32;
            let bv = __r_u16(&b.0, i) as u32;
            __w_u16(&mut out, i, ((av * bv) >> 16) as u16);
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "sse4.1")]
    pub fn _mm_mullo_epi32(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 4 {
            __w_u32(&mut out, i, __r_u32(&a.0, i).wrapping_mul(__r_u32(&b.0, i)));
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_mul_epu32(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let lo = (__r_u32(&a.0, 0) as u64).wrapping_mul(__r_u32(&b.0, 0) as u64);
        let hi = (__r_u32(&a.0, 2) as u64).wrapping_mul(__r_u32(&b.0, 2) as u64);
        __w_u64(&mut out, 0, lo);
        __w_u64(&mut out, 1, hi);
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_madd_epi16(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 4 {
            let s = (__r_u16(&a.0, 2 * i) as i16 as i32) * (__r_u16(&b.0, 2 * i) as i16 as i32)
                + (__r_u16(&a.0, 2 * i + 1) as i16 as i32) * (__r_u16(&b.0, 2 * i + 1) as i16 as i32);
            __w_u32(&mut out, i, s as u32);
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "ssse3")]
    pub fn _mm_maddubs_epi16(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 8 {
            let s = (a.0[2 * i] as i32) * (b.0[2 * i] as i8 as i32)
                + (a.0[2 * i + 1] as i32) * (b.0[2 * i + 1] as i8 as i32);
            let sat = if s > 32767 { 32767 } else if s < -32768 { -32768 } else { s };
            __w_u16(&mut out, i, sat as i16 as u16);
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_sad_epu8(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut lane = 0;
        while lane < 2 {
            let mut s: u64 = 0;
            let mut i = 0;
            while i < 8 {
                let av = a.0[lane * 8 + i];
                let bv = b.0[lane * 8 + i];
                s += if av >= bv { (av - bv) as u64 } else { (bv - av) as u64 };
                i += 1;
            }
            __w_u64(&mut out, lane, s);
            lane += 1;
        }
        __m128i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "sse2")]
    pub fn _mm_srli_epi64<const IMM8: i32>(a: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let sh = IMM8 as u32;
        let mut i = 0;
        while i < 2 {
            let v = if sh >= 64 { 0 } else { __r_u64(&a.0, i) >> sh };
            __w_u64(&mut out, i, v);
            i += 1;
        }
        __m128i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "sse2")]
    pub fn _mm_slli_epi64<const IMM8: i32>(a: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let sh = IMM8 as u32;
        let mut i = 0;
        while i < 2 {
            let v = if sh >= 64 { 0 } else { __r_u64(&a.0, i) << sh };
            __w_u64(&mut out, i, v);
            i += 1;
        }
        __m128i(out)
    }
    #[rustc_legacy_const_generics(2)]
    #[target_feature(enable = "sse4.1")]
    pub fn _mm_blend_epi16<const IMM8: i32>(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 8 {
            let v = if ((IMM8 >> (i as i32)) & 1) != 0 {
                __r_u16(&b.0, i)
            } else {
                __r_u16(&a.0, i)
            };
            __w_u16(&mut out, i, v);
            i += 1;
        }
        __m128i(out)
    }
    fn __sha256_s0(x: u32) -> u32 {
        x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3)
    }
    fn __sha256_s1(x: u32) -> u32 {
        x.rotate_right(17) ^ x.rotate_right(19) ^ (x >> 10)
    }
    #[target_feature(enable = "sha")]
    pub fn _mm_sha256msg1_epu32(a: __m128i, b: __m128i) -> __m128i {
        let w0 = __r_u32(&a.0, 0);
        let w1 = __r_u32(&a.0, 1);
        let w2 = __r_u32(&a.0, 2);
        let w3 = __r_u32(&a.0, 3);
        let w4 = __r_u32(&b.0, 0);
        let mut out = [0u8; 16];
        __w_u32(&mut out, 0, w0.wrapping_add(__sha256_s0(w1)));
        __w_u32(&mut out, 1, w1.wrapping_add(__sha256_s0(w2)));
        __w_u32(&mut out, 2, w2.wrapping_add(__sha256_s0(w3)));
        __w_u32(&mut out, 3, w3.wrapping_add(__sha256_s0(w4)));
        __m128i(out)
    }
    #[target_feature(enable = "sha")]
    pub fn _mm_sha256msg2_epu32(a: __m128i, b: __m128i) -> __m128i {
        let w14 = __r_u32(&b.0, 2);
        let w15 = __r_u32(&b.0, 3);
        let w16 = __r_u32(&a.0, 0).wrapping_add(__sha256_s1(w14));
        let w17 = __r_u32(&a.0, 1).wrapping_add(__sha256_s1(w15));
        let w18 = __r_u32(&a.0, 2).wrapping_add(__sha256_s1(w16));
        let w19 = __r_u32(&a.0, 3).wrapping_add(__sha256_s1(w17));
        let mut out = [0u8; 16];
        __w_u32(&mut out, 0, w16);
        __w_u32(&mut out, 1, w17);
        __w_u32(&mut out, 2, w18);
        __w_u32(&mut out, 3, w19);
        __m128i(out)
    }
    #[target_feature(enable = "sha")]
    pub fn _mm_sha256rnds2_epu32(a: __m128i, b: __m128i, k: __m128i) -> __m128i {
        let a0 = __r_u32(&b.0, 3);
        let b0 = __r_u32(&b.0, 2);
        let c0 = __r_u32(&a.0, 3);
        let d0 = __r_u32(&a.0, 2);
        let e0 = __r_u32(&b.0, 1);
        let f0 = __r_u32(&b.0, 0);
        let g0 = __r_u32(&a.0, 1);
        let h0 = __r_u32(&a.0, 0);
        let wk0 = __r_u32(&k.0, 0);
        let wk1 = __r_u32(&k.0, 1);
        let ch0 = (e0 & f0) ^ (!e0 & g0);
        let maj0 = (a0 & b0) ^ (a0 & c0) ^ (b0 & c0);
        let s0_0 = a0.rotate_right(2) ^ a0.rotate_right(13) ^ a0.rotate_right(22);
        let s1_0 = e0.rotate_right(6) ^ e0.rotate_right(11) ^ e0.rotate_right(25);
        let t1_0 = h0.wrapping_add(s1_0).wrapping_add(ch0).wrapping_add(wk0);
        let a1 = t1_0.wrapping_add(s0_0).wrapping_add(maj0);
        let b1 = a0;
        let c1 = b0;
        let d1 = c0;
        let e1 = d0.wrapping_add(t1_0);
        let f1 = e0;
        let g1 = f0;
        let h1 = g0;
        let ch1 = (e1 & f1) ^ (!e1 & g1);
        let maj1 = (a1 & b1) ^ (a1 & c1) ^ (b1 & c1);
        let s0_1 = a1.rotate_right(2) ^ a1.rotate_right(13) ^ a1.rotate_right(22);
        let s1_1 = e1.rotate_right(6) ^ e1.rotate_right(11) ^ e1.rotate_right(25);
        let t1_1 = h1.wrapping_add(s1_1).wrapping_add(ch1).wrapping_add(wk1);
        let a2 = t1_1.wrapping_add(s0_1).wrapping_add(maj1);
        let b2 = a1;
        let e2 = d1.wrapping_add(t1_1);
        let f2 = e1;
        let mut out = [0u8; 16];
        __w_u32(&mut out, 0, f2);
        __w_u32(&mut out, 1, e2);
        __w_u32(&mut out, 2, b2);
        __w_u32(&mut out, 3, a2);
        __m128i(out)
    }
    #[target_feature(enable = "sha")]
    pub fn _mm_sha1nexte_epu32(a: __m128i, b: __m128i) -> __m128i {
        let mut out = b.0;
        let a3 = __r_u32(&a.0, 3).rotate_left(30);
        let b3 = __r_u32(&b.0, 3);
        __w_u32(&mut out, 3, a3.wrapping_add(b3));
        __m128i(out)
    }
    #[target_feature(enable = "sha")]
    pub fn _mm_sha1msg1_epu32(a: __m128i, b: __m128i) -> __m128i {
        let w0 = __r_u32(&a.0, 3);
        let w1 = __r_u32(&a.0, 2);
        let w2 = __r_u32(&a.0, 1);
        let w3 = __r_u32(&a.0, 0);
        let w4 = __r_u32(&b.0, 3);
        let w5 = __r_u32(&b.0, 2);
        let mut out = [0u8; 16];
        __w_u32(&mut out, 3, w2 ^ w0);
        __w_u32(&mut out, 2, w3 ^ w1);
        __w_u32(&mut out, 1, w4 ^ w2);
        __w_u32(&mut out, 0, w5 ^ w3);
        __m128i(out)
    }
    #[target_feature(enable = "sha")]
    pub fn _mm_sha1msg2_epu32(a: __m128i, b: __m128i) -> __m128i {
        let w13 = __r_u32(&b.0, 2);
        let w14 = __r_u32(&b.0, 1);
        let w15 = __r_u32(&b.0, 0);
        let w16 = (__r_u32(&a.0, 3) ^ w13).rotate_left(1);
        let w17 = (__r_u32(&a.0, 2) ^ w14).rotate_left(1);
        let w18 = (__r_u32(&a.0, 1) ^ w15).rotate_left(1);
        let w19 = (__r_u32(&a.0, 0) ^ w16).rotate_left(1);
        let mut out = [0u8; 16];
        __w_u32(&mut out, 3, w16);
        __w_u32(&mut out, 2, w17);
        __w_u32(&mut out, 1, w18);
        __w_u32(&mut out, 0, w19);
        __m128i(out)
    }
    #[rustc_legacy_const_generics(2)]
    #[target_feature(enable = "sha")]
    pub fn _mm_sha1rnds4_epu32<const FUNC: i32>(a: __m128i, b: __m128i) -> __m128i {
        let func = FUNC & 3;
        let k: u32 = match func {
            0 => 0x5A82_7999u32,
            1 => 0x6ED9_EBA1u32,
            2 => 0x8F1B_BCDCu32,
            _ => 0xCA62_C1D6u32,
        };
        let mut va = __r_u32(&a.0, 3);
        let mut vb = __r_u32(&a.0, 2);
        let mut vc = __r_u32(&a.0, 1);
        let mut vd = __r_u32(&a.0, 0);
        let mut ve: u32 = 0;
        let ws = [
            __r_u32(&b.0, 3),
            __r_u32(&b.0, 2),
            __r_u32(&b.0, 1),
            __r_u32(&b.0, 0),
        ];
        let mut i = 0usize;
        while i < 4 {
            let f = match func {
                0 => (vb & vc) ^ (!vb & vd),
                2 => (vb & vc) ^ (vb & vd) ^ (vc & vd),
                _ => vb ^ vc ^ vd,
            };
            let na = f
                .wrapping_add(va.rotate_left(5))
                .wrapping_add(ws[i])
                .wrapping_add(ve)
                .wrapping_add(k);
            ve = vd;
            vd = vc;
            vc = vb.rotate_left(30);
            vb = va;
            va = na;
            i += 1;
        }
        let mut out = [0u8; 16];
        __w_u32(&mut out, 3, va);
        __w_u32(&mut out, 2, vb);
        __w_u32(&mut out, 1, vc);
        __w_u32(&mut out, 0, vd);
        __m128i(out)
    }
    pub unsafe fn _bittest(a: *const i32, b: i32) -> u8 {
        let word = unsafe { *a.offset((b >> 5) as isize) } as u32;
        ((word >> ((b & 31) as u32)) & 1) as u8
    }
    pub unsafe fn _bittest64(a: *const i64, b: i64) -> u8 {
        let word = unsafe { *a.offset((b >> 6) as isize) } as u64;
        ((word >> ((b & 63) as u32)) & 1) as u8
    }
    pub unsafe fn _bittestandset(a: *mut i32, b: i32) -> u8 {
        let p = unsafe { a.offset((b >> 5) as isize) };
        let bit = 1u32 << ((b & 31) as u32);
        let old = unsafe { *p } as u32;
        unsafe { *p = (old | bit) as i32; }
        if (old & bit) != 0 { 1 } else { 0 }
    }
    pub unsafe fn _bittestandset64(a: *mut i64, b: i64) -> u8 {
        let p = unsafe { a.offset((b >> 6) as isize) };
        let bit = 1u64 << ((b & 63) as u32);
        let old = unsafe { *p } as u64;
        unsafe { *p = (old | bit) as i64; }
        if (old & bit) != 0 { 1 } else { 0 }
    }
    pub unsafe fn _bittestandreset(a: *mut i32, b: i32) -> u8 {
        let p = unsafe { a.offset((b >> 5) as isize) };
        let bit = 1u32 << ((b & 31) as u32);
        let old = unsafe { *p } as u32;
        unsafe { *p = (old & !bit) as i32; }
        if (old & bit) != 0 { 1 } else { 0 }
    }
    pub unsafe fn _bittestandreset64(a: *mut i64, b: i64) -> u8 {
        let p = unsafe { a.offset((b >> 6) as isize) };
        let bit = 1u64 << ((b & 63) as u32);
        let old = unsafe { *p } as u64;
        unsafe { *p = (old & !bit) as i64; }
        if (old & bit) != 0 { 1 } else { 0 }
    }
    pub unsafe fn _bittestandcomplement(a: *mut i32, b: i32) -> u8 {
        let p = unsafe { a.offset((b >> 5) as isize) };
        let bit = 1u32 << ((b & 31) as u32);
        let old = unsafe { *p } as u32;
        unsafe { *p = (old ^ bit) as i32; }
        if (old & bit) != 0 { 1 } else { 0 }
    }
    pub unsafe fn _bittestandcomplement64(a: *mut i64, b: i64) -> u8 {
        let p = unsafe { a.offset((b >> 6) as isize) };
        let bit = 1u64 << ((b & 63) as u32);
        let old = unsafe { *p } as u64;
        unsafe { *p = (old ^ bit) as i64; }
        if (old & bit) != 0 { 1 } else { 0 }
    }
    #[rustc_legacy_const_generics(2)]
    #[target_feature(enable = "sse4.1")]
    pub fn _mm_insert_epi32<const IMM8: i32>(a: __m128i, i: i32) -> __m128i {
        let mut out = a.0;
        __w_u32(&mut out, (IMM8 & 3) as usize, i as u32);
        __m128i(out)
    }
    #[rustc_legacy_const_generics(2)]
    #[target_feature(enable = "sse4.1")]
    pub fn _mm_insert_epi64<const INDEX: i32>(a: __m128i, i: i64) -> __m128i {
        let mut out = a.0;
        __w_u64(&mut out, (INDEX & 1) as usize, i as u64);
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_move_epi64(a: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        __w_u64(&mut out, 0, __r_u64(&a.0, 0));
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_unpacklo_epi32(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        __w_u32(&mut out, 0, __r_u32(&a.0, 0));
        __w_u32(&mut out, 1, __r_u32(&b.0, 0));
        __w_u32(&mut out, 2, __r_u32(&a.0, 1));
        __w_u32(&mut out, 3, __r_u32(&b.0, 1));
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_unpackhi_epi32(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        __w_u32(&mut out, 0, __r_u32(&a.0, 2));
        __w_u32(&mut out, 1, __r_u32(&b.0, 2));
        __w_u32(&mut out, 2, __r_u32(&a.0, 3));
        __w_u32(&mut out, 3, __r_u32(&b.0, 3));
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_packus_epi16(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 8 {
            let av = __r_u16(&a.0, i) as i16;
            out[i] = if av < 0 { 0 } else if av > 255 { 255 } else { av as u8 };
            let bv = __r_u16(&b.0, i) as i16;
            out[8 + i] = if bv < 0 { 0 } else if bv > 255 { 255 } else { bv as u8 };
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_unpacklo_epi64(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        __w_u64(&mut out, 0, __r_u64(&a.0, 0));
        __w_u64(&mut out, 1, __r_u64(&b.0, 0));
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_unpackhi_epi64(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        __w_u64(&mut out, 0, __r_u64(&a.0, 1));
        __w_u64(&mut out, 1, __r_u64(&b.0, 1));
        __m128i(out)
    }
    #[target_feature(enable = "sse4.2")]
    pub fn _mm_crc32_u8(crc: u32, v: u8) -> u32 {
        let mut c = crc ^ (v as u32);
        let mut i = 0;
        while i < 8 {
            c = if (c & 1) != 0 { (c >> 1) ^ 0x82F6_3B78 } else { c >> 1 };
            i += 1;
        }
        c
    }
    #[target_feature(enable = "sse4.2")]
    pub fn _mm_crc32_u16(crc: u32, v: u16) -> u32 {
        let c = _mm_crc32_u8(crc, v as u8);
        _mm_crc32_u8(c, (v >> 8) as u8)
    }
    #[target_feature(enable = "sse4.2")]
    pub fn _mm_crc32_u32(crc: u32, v: u32) -> u32 {
        let c = _mm_crc32_u16(crc, v as u16);
        _mm_crc32_u16(c, (v >> 16) as u16)
    }
    #[target_feature(enable = "sse4.2")]
    pub fn _mm_crc32_u64(crc: u64, v: u64) -> u64 {
        let c = _mm_crc32_u32(crc as u32, v as u32);
        _mm_crc32_u32(c, (v >> 32) as u32) as u64
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_add_epi32(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 4 { __w_u32(&mut out, i, __r_u32(&a.0, i).wrapping_add(__r_u32(&b.0, i))); i += 1; }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_sub_epi32(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 4 { __w_u32(&mut out, i, __r_u32(&a.0, i).wrapping_sub(__r_u32(&b.0, i))); i += 1; }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_add_epi64(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        __w_u64(&mut out, 0, __r_u64(&a.0, 0).wrapping_add(__r_u64(&b.0, 0)));
        __w_u64(&mut out, 1, __r_u64(&a.0, 1).wrapping_add(__r_u64(&b.0, 1)));
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_cmpeq_epi8(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 16 { out[i] = if a.0[i] == b.0[i] { 0xFF } else { 0 }; i += 1; }
        __m128i(out)
    }
    #[target_feature(enable = "avx512bw,avx512vl")]
    pub fn _mm_cmpeq_epu8_mask(a: __m128i, b: __m128i) -> __mmask16 {
        let mut m: u16 = 0;
        let mut i = 0;
        while i < 16 {
            if a.0[i] == b.0[i] {
                m |= 1u16 << (i as u32);
            }
            i += 1;
        }
        m
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_cmpgt_epi8(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 16 { out[i] = if (a.0[i] as i8) > (b.0[i] as i8) { 0xFF } else { 0 }; i += 1; }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_cmplt_epi8(a: __m128i, b: __m128i) -> __m128i {
        _mm_cmpgt_epi8(b, a)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_cmpeq_epi16(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 8 {
            __w_u16(&mut out, i, if __r_u16(&a.0, i) == __r_u16(&b.0, i) { 0xFFFF } else { 0 });
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_cmpeq_epi32(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 4 {
            __w_u32(&mut out, i, if __r_u32(&a.0, i) == __r_u32(&b.0, i) { 0xFFFF_FFFF } else { 0 });
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "sse4.1")]
    pub fn _mm_cmpeq_epi64(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 2 {
            __w_u64(
                &mut out,
                i,
                if __r_u64(&a.0, i) == __r_u64(&b.0, i) { 0xFFFF_FFFF_FFFF_FFFF } else { 0 },
            );
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_cmplt_epi32(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 4 {
            let v = if (__r_u32(&a.0, i) as i32) < (__r_u32(&b.0, i) as i32) { 0xFFFF_FFFF } else { 0 };
            __w_u32(&mut out, i, v);
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_cmpgt_epi32(a: __m128i, b: __m128i) -> __m128i {
        _mm_cmplt_epi32(b, a)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_movemask_epi8(a: __m128i) -> i32 {
        let mut m: i32 = 0;
        let mut i = 0;
        while i < 16 {
            if (a.0[i] & 0x80) != 0 {
                m |= 1i32 << (i as u32);
            }
            i += 1;
        }
        m
    }
    #[target_feature(enable = "sse4.1")]
    pub fn _mm_blendv_epi8(a: __m128i, b: __m128i, mask: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 16 {
            out[i] = if (mask.0[i] & 0x80) != 0 { b.0[i] } else { a.0[i] };
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "ssse3")]
    pub fn _mm_shuffle_epi8(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 16 {
            out[i] = if (b.0[i] & 0x80) != 0 { 0 } else { a.0[(b.0[i] & 0x0F) as usize] };
            i += 1;
        }
        __m128i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "sse2")]
    pub fn _mm_shuffle_epi32<const IMM8: i32>(a: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 4 {
            let idx = ((IMM8 >> ((i * 2) as i32)) & 3) as usize;
            __w_u32(&mut out, i, __r_u32(&a.0, idx));
            i += 1;
        }
        __m128i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "sse2")]
    pub fn _mm_shufflelo_epi16<const IMM8: i32>(a: __m128i) -> __m128i {
        let mut out = a.0;
        let mut i = 0;
        while i < 4 {
            let idx = ((IMM8 >> ((i * 2) as i32)) & 3) as usize;
            __w_u16(&mut out, i, __r_u16(&a.0, idx));
            i += 1;
        }
        __m128i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "sse2")]
    pub fn _mm_shufflehi_epi16<const IMM8: i32>(a: __m128i) -> __m128i {
        let mut out = a.0;
        let mut i = 0;
        while i < 4 {
            let idx = 4 + (((IMM8 >> ((i * 2) as i32)) & 3) as usize);
            __w_u16(&mut out, 4 + i, __r_u16(&a.0, idx));
            i += 1;
        }
        __m128i(out)
    }
    #[rustc_legacy_const_generics(2)]
    #[target_feature(enable = "ssse3")]
    pub fn _mm_alignr_epi8<const IMM8: i32>(a: __m128i, b: __m128i) -> __m128i {
        let mut buf = [0u8; 32];
        let mut i = 0;
        while i < 16 {
            buf[i] = b.0[i];
            buf[16 + i] = a.0[i];
            i += 1;
        }
        let sh = (IMM8 as u32) as usize;
        let mut out = [0u8; 16];
        let mut j = 0;
        while j < 16 {
            out[j] = if sh + j < 32 { buf[sh + j] } else { 0 };
            j += 1;
        }
        __m128i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "sse2")]
    pub fn _mm_srli_si128<const IMM8: i32>(a: __m128i) -> __m128i {
        let sh = (IMM8 & 0xFF) as usize;
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 16 {
            out[i] = if i + sh < 16 { a.0[i + sh] } else { 0 };
            i += 1;
        }
        __m128i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "sse2")]
    pub fn _mm_slli_si128<const IMM8: i32>(a: __m128i) -> __m128i {
        let sh = (IMM8 & 0xFF) as usize;
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 16 {
            out[i] = if i >= sh { a.0[i - sh] } else { 0 };
            i += 1;
        }
        __m128i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "sse2")]
    pub fn _mm_srli_epi16<const IMM8: i32>(a: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let sh = IMM8 as u32;
        let mut i = 0;
        while i < 8 {
            let v = if sh >= 16 { 0 } else { __r_u16(&a.0, i) >> sh };
            __w_u16(&mut out, i, v);
            i += 1;
        }
        __m128i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "sse2")]
    pub fn _mm_slli_epi16<const IMM8: i32>(a: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let sh = IMM8 as u32;
        let mut i = 0;
        while i < 8 {
            let v = if sh >= 16 { 0 } else { __r_u16(&a.0, i) << sh };
            __w_u16(&mut out, i, v);
            i += 1;
        }
        __m128i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "sse2")]
    pub fn _mm_srli_epi32<const IMM8: i32>(a: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let sh = IMM8 as u32;
        let mut i = 0;
        while i < 4 {
            let v = if sh >= 32 { 0 } else { __r_u32(&a.0, i) >> sh };
            __w_u32(&mut out, i, v);
            i += 1;
        }
        __m128i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "sse2")]
    pub fn _mm_slli_epi32<const IMM8: i32>(a: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let sh = IMM8 as u32;
        let mut i = 0;
        while i < 4 {
            let v = if sh >= 32 { 0 } else { __r_u32(&a.0, i) << sh };
            __w_u32(&mut out, i, v);
            i += 1;
        }
        __m128i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "avx512f,avx512vl")]
    pub fn _mm_rol_epi32<const IMM8: i32>(a: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let r = (IMM8 as u32) & 31;
        let mut i = 0;
        while i < 4 {
            __w_u32(&mut out, i, __r_u32(&a.0, i).rotate_left(r));
            i += 1;
        }
        __m128i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "sse4.1")]
    pub fn _mm_extract_epi8<const IMM8: i32>(a: __m128i) -> i32 {
        a.0[(IMM8 & 15) as usize] as i32
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "sse2")]
    pub fn _mm_extract_epi16<const IMM8: i32>(a: __m128i) -> i32 {
        __r_u16(&a.0, (IMM8 & 7) as usize) as i32
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "sse4.1")]
    pub fn _mm_extract_epi32<const IMM8: i32>(a: __m128i) -> i32 {
        __r_u32(&a.0, (IMM8 & 3) as usize) as i32
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "sse4.1")]
    pub fn _mm_extract_epi64<const IMM1: i32>(a: __m128i) -> i64 {
        __r_u64(&a.0, (IMM1 & 1) as usize) as i64
    }
    #[rustc_legacy_const_generics(2)]
    #[target_feature(enable = "pclmulqdq")]
    pub fn _mm_clmulepi64_si128<const IMM8: i32>(a: __m128i, b: __m128i) -> __m128i {
        let av = __r_u64(&a.0, (IMM8 & 1) as usize);
        let bv = __r_u64(&b.0, ((IMM8 >> 4) & 1) as usize);
        let (lo, hi) = __clmul64(av, bv);
        let mut out = [0u8; 16];
        __w_u64(&mut out, 0, lo);
        __w_u64(&mut out, 1, hi);
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_unpacklo_epi8(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 8 {
            out[2 * i] = a.0[i];
            out[2 * i + 1] = b.0[i];
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_unpackhi_epi8(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 8 {
            out[2 * i] = a.0[8 + i];
            out[2 * i + 1] = b.0[8 + i];
            i += 1;
        }
        __m128i(out)
    }

    // 128-bit single-precision float (SSE/SSE2/FMA)
    #[target_feature(enable = "sse")]
    pub fn _mm_setzero_ps() -> __m128 {
        __m128([0.0f32; 4])
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_set1_ps(a: f32) -> __m128 {
        __m128([a, a, a, a])
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_set_ps1(a: f32) -> __m128 {
        __m128([a, a, a, a])
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_set_ps(e3: f32, e2: f32, e1: f32, e0: f32) -> __m128 {
        __m128([e0, e1, e2, e3])
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_setr_ps(e0: f32, e1: f32, e2: f32, e3: f32) -> __m128 {
        __m128([e0, e1, e2, e3])
    }
    #[target_feature(enable = "sse")]
    pub unsafe fn _mm_load_ps(mem_addr: *const f32) -> __m128 {
        _mm_loadu_ps(mem_addr)
    }
    #[target_feature(enable = "sse")]
    pub unsafe fn _mm_loadu_ps(mem_addr: *const f32) -> __m128 {
        __m128([*mem_addr, *mem_addr.add(1), *mem_addr.add(2), *mem_addr.add(3)])
    }
    #[target_feature(enable = "sse")]
    pub unsafe fn _mm_store_ps(mem_addr: *mut f32, a: __m128) {
        _mm_storeu_ps(mem_addr, a);
    }
    #[target_feature(enable = "sse")]
    pub unsafe fn _mm_storeu_ps(mem_addr: *mut f32, a: __m128) {
        *mem_addr = a.0[0];
        *mem_addr.add(1) = a.0[1];
        *mem_addr.add(2) = a.0[2];
        *mem_addr.add(3) = a.0[3];
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_cvtss_f32(a: __m128) -> f32 {
        a.0[0]
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_cvtepi32_ps(a: __m128i) -> __m128 {
        __m128([
            (__r_u32(&a.0, 0) as i32) as f32,
            (__r_u32(&a.0, 1) as i32) as f32,
            (__r_u32(&a.0, 2) as i32) as f32,
            (__r_u32(&a.0, 3) as i32) as f32,
        ])
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_cvttps_epi32(a: __m128) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 4 {
            // A NaN, and what is out of range, gives the "integer indefinite" value.
            let n = match a.0[i] {
                x if x >= -2147483648.0 && x < 2147483648.0 => x as i32,
                _ => i32::MIN,
            };
            __w_u32(&mut out, i, n as u32);
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_add_ps(a: __m128, b: __m128) -> __m128 {
        __m128([a.0[0] + b.0[0], a.0[1] + b.0[1], a.0[2] + b.0[2], a.0[3] + b.0[3]])
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_add_ss(a: __m128, b: __m128) -> __m128 {
        __m128([a.0[0] + b.0[0], a.0[1], a.0[2], a.0[3]])
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_sub_ps(a: __m128, b: __m128) -> __m128 {
        __m128([a.0[0] - b.0[0], a.0[1] - b.0[1], a.0[2] - b.0[2], a.0[3] - b.0[3]])
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_mul_ps(a: __m128, b: __m128) -> __m128 {
        __m128([a.0[0] * b.0[0], a.0[1] * b.0[1], a.0[2] * b.0[2], a.0[3] * b.0[3]])
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_div_ps(a: __m128, b: __m128) -> __m128 {
        __m128([a.0[0] / b.0[0], a.0[1] / b.0[1], a.0[2] / b.0[2], a.0[3] / b.0[3]])
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_sqrt_ps(a: __m128) -> __m128 {
        __m128([a.0[0].sqrt(), a.0[1].sqrt(), a.0[2].sqrt(), a.0[3].sqrt()])
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_min_ps(a: __m128, b: __m128) -> __m128 {
        __m128([
            if a.0[0] < b.0[0] { a.0[0] } else { b.0[0] },
            if a.0[1] < b.0[1] { a.0[1] } else { b.0[1] },
            if a.0[2] < b.0[2] { a.0[2] } else { b.0[2] },
            if a.0[3] < b.0[3] { a.0[3] } else { b.0[3] },
        ])
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_max_ps(a: __m128, b: __m128) -> __m128 {
        __m128([
            if a.0[0] > b.0[0] { a.0[0] } else { b.0[0] },
            if a.0[1] > b.0[1] { a.0[1] } else { b.0[1] },
            if a.0[2] > b.0[2] { a.0[2] } else { b.0[2] },
            if a.0[3] > b.0[3] { a.0[3] } else { b.0[3] },
        ])
    }
    #[target_feature(enable = "fma")]
    pub fn _mm_fmadd_ps(a: __m128, b: __m128, c: __m128) -> __m128 {
        let mut out = [0.0f32; 4];
        let mut i = 0;
        while i < 4 { out[i] = (a.0[i]).mul_add(b.0[i], c.0[i]); i += 1; }
        __m128(out)
    }
    #[target_feature(enable = "fma")]
    pub fn _mm_fnmadd_ps(a: __m128, b: __m128, c: __m128) -> __m128 {
        let mut out = [0.0f32; 4];
        let mut i = 0;
        while i < 4 { out[i] = (-a.0[i]).mul_add(b.0[i], c.0[i]); i += 1; }
        __m128(out)
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_and_ps(a: __m128, b: __m128) -> __m128 {
        __m128([
            f32::from_bits(a.0[0].to_bits() & b.0[0].to_bits()),
            f32::from_bits(a.0[1].to_bits() & b.0[1].to_bits()),
            f32::from_bits(a.0[2].to_bits() & b.0[2].to_bits()),
            f32::from_bits(a.0[3].to_bits() & b.0[3].to_bits()),
        ])
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_andnot_ps(a: __m128, b: __m128) -> __m128 {
        __m128([
            f32::from_bits((!a.0[0].to_bits()) & b.0[0].to_bits()),
            f32::from_bits((!a.0[1].to_bits()) & b.0[1].to_bits()),
            f32::from_bits((!a.0[2].to_bits()) & b.0[2].to_bits()),
            f32::from_bits((!a.0[3].to_bits()) & b.0[3].to_bits()),
        ])
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_or_ps(a: __m128, b: __m128) -> __m128 {
        __m128([
            f32::from_bits(a.0[0].to_bits() | b.0[0].to_bits()),
            f32::from_bits(a.0[1].to_bits() | b.0[1].to_bits()),
            f32::from_bits(a.0[2].to_bits() | b.0[2].to_bits()),
            f32::from_bits(a.0[3].to_bits() | b.0[3].to_bits()),
        ])
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_xor_ps(a: __m128, b: __m128) -> __m128 {
        __m128([
            f32::from_bits(a.0[0].to_bits() ^ b.0[0].to_bits()),
            f32::from_bits(a.0[1].to_bits() ^ b.0[1].to_bits()),
            f32::from_bits(a.0[2].to_bits() ^ b.0[2].to_bits()),
            f32::from_bits(a.0[3].to_bits() ^ b.0[3].to_bits()),
        ])
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_cmpeq_ps(a: __m128, b: __m128) -> __m128 {
        let f = |x: f32, y: f32| f32::from_bits(if x == y { 0xFFFF_FFFF } else { 0 });
        __m128([f(a.0[0], b.0[0]), f(a.0[1], b.0[1]), f(a.0[2], b.0[2]), f(a.0[3], b.0[3])])
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_cmpneq_ps(a: __m128, b: __m128) -> __m128 {
        let f = |x: f32, y: f32| f32::from_bits(if x != y { 0xFFFF_FFFF } else { 0 });
        __m128([f(a.0[0], b.0[0]), f(a.0[1], b.0[1]), f(a.0[2], b.0[2]), f(a.0[3], b.0[3])])
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_cmplt_ps(a: __m128, b: __m128) -> __m128 {
        let f = |x: f32, y: f32| f32::from_bits(if x < y { 0xFFFF_FFFF } else { 0 });
        __m128([f(a.0[0], b.0[0]), f(a.0[1], b.0[1]), f(a.0[2], b.0[2]), f(a.0[3], b.0[3])])
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_cmple_ps(a: __m128, b: __m128) -> __m128 {
        let f = |x: f32, y: f32| f32::from_bits(if x <= y { 0xFFFF_FFFF } else { 0 });
        __m128([f(a.0[0], b.0[0]), f(a.0[1], b.0[1]), f(a.0[2], b.0[2]), f(a.0[3], b.0[3])])
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_cmpgt_ps(a: __m128, b: __m128) -> __m128 {
        let f = |x: f32, y: f32| f32::from_bits(if x > y { 0xFFFF_FFFF } else { 0 });
        __m128([f(a.0[0], b.0[0]), f(a.0[1], b.0[1]), f(a.0[2], b.0[2]), f(a.0[3], b.0[3])])
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_cmpge_ps(a: __m128, b: __m128) -> __m128 {
        let f = |x: f32, y: f32| f32::from_bits(if x >= y { 0xFFFF_FFFF } else { 0 });
        __m128([f(a.0[0], b.0[0]), f(a.0[1], b.0[1]), f(a.0[2], b.0[2]), f(a.0[3], b.0[3])])
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_cmpunord_ps(a: __m128, b: __m128) -> __m128 {
        let f = |x: f32, y: f32| f32::from_bits(if x.is_nan() || y.is_nan() { 0xFFFF_FFFF } else { 0 });
        __m128([f(a.0[0], b.0[0]), f(a.0[1], b.0[1]), f(a.0[2], b.0[2]), f(a.0[3], b.0[3])])
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_movemask_ps(a: __m128) -> i32 {
        let mut m: i32 = 0;
        let mut i = 0;
        while i < 4 {
            if (a.0[i].to_bits() >> 31) != 0 {
                m |= 1i32 << (i as u32);
            }
            i += 1;
        }
        m
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_movehl_ps(a: __m128, b: __m128) -> __m128 {
        __m128([b.0[2], b.0[3], a.0[2], a.0[3]])
    }
    #[rustc_legacy_const_generics(2)]
    #[target_feature(enable = "sse")]
    pub fn _mm_shuffle_ps<const MASK: i32>(a: __m128, b: __m128) -> __m128 {
        __m128([
            a.0[(MASK & 3) as usize],
            a.0[((MASK >> 2) & 3) as usize],
            b.0[((MASK >> 4) & 3) as usize],
            b.0[((MASK >> 6) & 3) as usize],
        ])
    }

    // 256-bit AVX / AVX2 integer intrinsics
    #[target_feature(enable = "avx")]
    pub fn _mm256_zeroupper() {}
    #[target_feature(enable = "avx")]
    pub fn _mm256_setzero_si256() -> __m256i {
        __m256i([0u8; 32])
    }
    #[target_feature(enable = "avx")]
    pub unsafe fn _mm256_load_si256(mem_addr: *const __m256i) -> __m256i {
        _mm256_loadu_si256(mem_addr)
    }
    #[target_feature(enable = "avx")]
    pub unsafe fn _mm256_loadu_si256(mem_addr: *const __m256i) -> __m256i {
        let p = mem_addr as *const u8;
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 32 {
            out[i] = *p.add(i);
            i += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx")]
    pub unsafe fn _mm256_lddqu_si256(mem_addr: *const __m256i) -> __m256i {
        _mm256_loadu_si256(mem_addr)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_max_epu8(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 32 {
            out[i] = if a.0[i] >= b.0[i] { a.0[i] } else { b.0[i] };
            i += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_min_epu8(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 32 {
            out[i] = if a.0[i] <= b.0[i] { a.0[i] } else { b.0[i] };
            i += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx")]
    pub unsafe fn _mm256_store_si256(mem_addr: *mut __m256i, a: __m256i) {
        _mm256_storeu_si256(mem_addr, a);
    }
    #[target_feature(enable = "avx")]
    pub unsafe fn _mm256_storeu_si256(mem_addr: *mut __m256i, a: __m256i) {
        let p = mem_addr as *mut u8;
        let mut i = 0;
        while i < 32 {
            *p.add(i) = a.0[i];
            i += 1;
        }
    }
    #[target_feature(enable = "avx512f,avx512vl")]
    pub unsafe fn _mm256_storeu_epi32(mem_addr: *mut i32, a: __m256i) {
        _mm256_storeu_si256(mem_addr as *mut __m256i, a);
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_set1_epi8(a: i8) -> __m256i {
        __m256i([a as u8; 32])
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_set1_epi32(a: i32) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 8 { __w_u32(&mut out, i, a as u32); i += 1; }
        __m256i(out)
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_set1_epi64x(a: i64) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 4 { __w_u64(&mut out, i, a as u64); i += 1; }
        __m256i(out)
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_set1_epi16(a: i16) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 16 { __w_u16(&mut out, i, a as u16); i += 1; }
        __m256i(out)
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_set_epi8(
        e31: i8, e30: i8, e29: i8, e28: i8, e27: i8, e26: i8, e25: i8, e24: i8,
        e23: i8, e22: i8, e21: i8, e20: i8, e19: i8, e18: i8, e17: i8, e16: i8,
        e15: i8, e14: i8, e13: i8, e12: i8, e11: i8, e10: i8, e9: i8, e8: i8,
        e7: i8, e6: i8, e5: i8, e4: i8, e3: i8, e2: i8, e1: i8, e0: i8,
    ) -> __m256i {
        _mm256_setr_epi8(
            e0, e1, e2, e3, e4, e5, e6, e7,
            e8, e9, e10, e11, e12, e13, e14, e15,
            e16, e17, e18, e19, e20, e21, e22, e23,
            e24, e25, e26, e27, e28, e29, e30, e31,
        )
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_sad_epu8(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut lane = 0;
        while lane < 4 {
            let mut s: u64 = 0;
            let mut i = 0;
            while i < 8 {
                let av = a.0[lane * 8 + i];
                let bv = b.0[lane * 8 + i];
                s += if av >= bv { (av - bv) as u64 } else { (bv - av) as u64 };
                i += 1;
            }
            __w_u64(&mut out, lane, s);
            lane += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_setr_epi8(
        e0: i8, e1: i8, e2: i8, e3: i8, e4: i8, e5: i8, e6: i8, e7: i8,
        e8: i8, e9: i8, e10: i8, e11: i8, e12: i8, e13: i8, e14: i8, e15: i8,
        e16: i8, e17: i8, e18: i8, e19: i8, e20: i8, e21: i8, e22: i8, e23: i8,
        e24: i8, e25: i8, e26: i8, e27: i8, e28: i8, e29: i8, e30: i8, e31: i8,
    ) -> __m256i {
        __m256i([
            e0 as u8, e1 as u8, e2 as u8, e3 as u8, e4 as u8, e5 as u8, e6 as u8, e7 as u8,
            e8 as u8, e9 as u8, e10 as u8, e11 as u8, e12 as u8, e13 as u8, e14 as u8, e15 as u8,
            e16 as u8, e17 as u8, e18 as u8, e19 as u8, e20 as u8, e21 as u8, e22 as u8, e23 as u8,
            e24 as u8, e25 as u8, e26 as u8, e27 as u8, e28 as u8, e29 as u8, e30 as u8, e31 as u8,
        ])
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_set_epi32(
        e7: i32, e6: i32, e5: i32, e4: i32, e3: i32, e2: i32, e1: i32, e0: i32,
    ) -> __m256i {
        let mut out = [0u8; 32];
        __w_u32(&mut out, 0, e0 as u32);
        __w_u32(&mut out, 1, e1 as u32);
        __w_u32(&mut out, 2, e2 as u32);
        __w_u32(&mut out, 3, e3 as u32);
        __w_u32(&mut out, 4, e4 as u32);
        __w_u32(&mut out, 5, e5 as u32);
        __w_u32(&mut out, 6, e6 as u32);
        __w_u32(&mut out, 7, e7 as u32);
        __m256i(out)
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_setr_epi32(
        e0: i32, e1: i32, e2: i32, e3: i32, e4: i32, e5: i32, e6: i32, e7: i32,
    ) -> __m256i {
        _mm256_set_epi32(e7, e6, e5, e4, e3, e2, e1, e0)
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_set_epi64x(e3: i64, e2: i64, e1: i64, e0: i64) -> __m256i {
        let mut out = [0u8; 32];
        __w_u64(&mut out, 0, e0 as u64);
        __w_u64(&mut out, 1, e1 as u64);
        __w_u64(&mut out, 2, e2 as u64);
        __w_u64(&mut out, 3, e3 as u64);
        __m256i(out)
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_setr_epi64x(e0: i64, e1: i64, e2: i64, e3: i64) -> __m256i {
        _mm256_set_epi64x(e3, e2, e1, e0)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_broadcastsi128_si256(a: __m128i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 16 {
            out[i] = a.0[i];
            out[16 + i] = a.0[i];
            i += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx512f,avx512vl")]
    pub fn _mm256_broadcast_i32x4(a: __m128i) -> __m256i {
        _mm256_broadcastsi128_si256(a)
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_castsi128_si256(a: __m128i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 16 { out[i] = a.0[i]; i += 1; }
        __m256i(out)
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_zextsi128_si256(a: __m128i) -> __m256i {
        _mm256_castsi128_si256(a)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_mul_epu32(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 4 {
            let p = (__r_u32(&a.0, 2 * i) as u64).wrapping_mul(__r_u32(&b.0, 2 * i) as u64);
            __w_u64(&mut out, i, p);
            i += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_castsi256_si128(a: __m256i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 16 { out[i] = a.0[i]; i += 1; }
        __m128i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "avx2")]
    pub fn _mm256_extracti128_si256<const IMM1: i32>(a: __m256i) -> __m128i {
        let off = if (IMM1 & 1) != 0 { 16 } else { 0 };
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 16 { out[i] = a.0[off + i]; i += 1; }
        __m128i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "avx")]
    pub fn _mm256_extractf128_si256<const IMM1: i32>(a: __m256i) -> __m128i {
        unsafe { _mm256_extracti128_si256(a, IMM1) }
    }
    #[rustc_legacy_const_generics(2)]
    #[target_feature(enable = "avx2")]
    pub fn _mm256_inserti128_si256<const IMM1: i32>(a: __m256i, b: __m128i) -> __m256i {
        let off = if (IMM1 & 1) != 0 { 16 } else { 0 };
        let mut out = a.0;
        let mut i = 0;
        while i < 16 { out[off + i] = b.0[i]; i += 1; }
        __m256i(out)
    }
    #[rustc_legacy_const_generics(2)]
    #[target_feature(enable = "avx")]
    pub fn _mm256_insertf128_si256<const IMM1: i32>(a: __m256i, b: __m128i) -> __m256i {
        unsafe { _mm256_inserti128_si256(a, b, IMM1) }
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_set_m128i(hi: __m128i, lo: __m128i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 16 {
            out[i] = lo.0[i];
            out[16 + i] = hi.0[i];
            i += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_setr_m128i(lo: __m128i, hi: __m128i) -> __m256i {
        _mm256_set_m128i(hi, lo)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "avx2")]
    pub fn _mm256_extract_epi8<const INDEX: i32>(a: __m256i) -> i32 {
        a.0[(INDEX & 31) as usize] as i32
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "avx")]
    pub fn _mm256_extract_epi32<const INDEX: i32>(a: __m256i) -> i32 {
        __r_u32(&a.0, (INDEX & 7) as usize) as i32
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "avx")]
    pub fn _mm256_extract_epi64<const INDEX: i32>(a: __m256i) -> i64 {
        __r_u64(&a.0, (INDEX & 3) as usize) as i64
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_and_si256(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 32 { out[i] = a.0[i] & b.0[i]; i += 1; }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_andnot_si256(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 32 { out[i] = (!a.0[i]) & b.0[i]; i += 1; }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_or_si256(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 32 { out[i] = a.0[i] | b.0[i]; i += 1; }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_xor_si256(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 32 { out[i] = a.0[i] ^ b.0[i]; i += 1; }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_add_epi8(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 32 { out[i] = a.0[i].wrapping_add(b.0[i]); i += 1; }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_sub_epi8(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 32 { out[i] = a.0[i].wrapping_sub(b.0[i]); i += 1; }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_subs_epu8(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 32 { out[i] = a.0[i].saturating_sub(b.0[i]); i += 1; }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_add_epi32(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 8 { __w_u32(&mut out, i, __r_u32(&a.0, i).wrapping_add(__r_u32(&b.0, i))); i += 1; }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_add_epi64(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 4 { __w_u64(&mut out, i, __r_u64(&a.0, i).wrapping_add(__r_u64(&b.0, i))); i += 1; }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_mullo_epi16(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 16 {
            let av = __r_u16(&a.0, i) as i16 as i32;
            let bv = __r_u16(&b.0, i) as i16 as i32;
            __w_u16(&mut out, i, (av * bv) as u16);
            i += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_mulhi_epu16(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 16 {
            let av = __r_u16(&a.0, i) as u32;
            let bv = __r_u16(&b.0, i) as u32;
            __w_u16(&mut out, i, ((av * bv) >> 16) as u16);
            i += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_maddubs_epi16(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 16 {
            let s = (a.0[2 * i] as i32) * (b.0[2 * i] as i8 as i32)
                + (a.0[2 * i + 1] as i32) * (b.0[2 * i + 1] as i8 as i32);
            let sat = if s > 32767 { 32767 } else if s < -32768 { -32768 } else { s };
            __w_u16(&mut out, i, sat as i16 as u16);
            i += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_madd_epi16(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 8 {
            let s = (__r_u16(&a.0, 2 * i) as i16 as i32) * (__r_u16(&b.0, 2 * i) as i16 as i32)
                + (__r_u16(&a.0, 2 * i + 1) as i16 as i32) * (__r_u16(&b.0, 2 * i + 1) as i16 as i32);
            __w_u32(&mut out, i, s as u32);
            i += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_cmpeq_epi8(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 32 { out[i] = if a.0[i] == b.0[i] { 0xFF } else { 0 }; i += 1; }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_cmpgt_epi8(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 32 { out[i] = if (a.0[i] as i8) > (b.0[i] as i8) { 0xFF } else { 0 }; i += 1; }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_movemask_epi8(a: __m256i) -> i32 {
        let mut m: u32 = 0;
        let mut i = 0;
        while i < 32 {
            if (a.0[i] & 0x80) != 0 {
                m |= 1u32 << (i as u32);
            }
            i += 1;
        }
        m as i32
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_blendv_epi8(a: __m256i, b: __m256i, mask: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 32 {
            out[i] = if (mask.0[i] & 0x80) != 0 { b.0[i] } else { a.0[i] };
            i += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_shuffle_epi8(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut lane = 0;
        while lane < 2 {
            let base = lane * 16;
            let mut i = 0;
            while i < 16 {
                let ctrl = b.0[base + i];
                out[base + i] = if (ctrl & 0x80) != 0 { 0 } else { a.0[base + ((ctrl & 0x0F) as usize)] };
                i += 1;
            }
            lane += 1;
        }
        __m256i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "avx2")]
    pub fn _mm256_shuffle_epi32<const MASK: i32>(a: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut lane = 0;
        while lane < 2 {
            let base = lane * 4;
            let mut i = 0;
            while i < 4 {
                let idx = ((MASK >> ((i * 2) as i32)) & 3) as usize;
                __w_u32(&mut out, base + i, __r_u32(&a.0, base + idx));
                i += 1;
            }
            lane += 1;
        }
        __m256i(out)
    }
    #[rustc_legacy_const_generics(2)]
    #[target_feature(enable = "avx2")]
    pub fn _mm256_alignr_epi8<const IMM8: i32>(a: __m256i, b: __m256i) -> __m256i {
        let sh = (IMM8 as u32) as usize;
        let mut out = [0u8; 32];
        let mut lane = 0;
        while lane < 2 {
            let base = lane * 16;
            let mut buf = [0u8; 32];
            let mut i = 0;
            while i < 16 {
                buf[i] = b.0[base + i];
                buf[16 + i] = a.0[base + i];
                i += 1;
            }
            let mut j = 0;
            while j < 16 {
                out[base + j] = if sh + j < 32 { buf[sh + j] } else { 0 };
                j += 1;
            }
            lane += 1;
        }
        __m256i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "avx2")]
    pub fn _mm256_srli_epi16<const IMM8: i32>(a: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let sh = IMM8 as u32;
        let mut i = 0;
        while i < 16 {
            let v = if sh >= 16 { 0 } else { __r_u16(&a.0, i) >> sh };
            __w_u16(&mut out, i, v);
            i += 1;
        }
        __m256i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "avx2")]
    pub fn _mm256_srli_epi32<const IMM8: i32>(a: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let sh = IMM8 as u32;
        let mut i = 0;
        while i < 8 {
            let v = if sh >= 32 { 0 } else { __r_u32(&a.0, i) >> sh };
            __w_u32(&mut out, i, v);
            i += 1;
        }
        __m256i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "avx2")]
    pub fn _mm256_slli_epi32<const IMM8: i32>(a: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let sh = IMM8 as u32;
        let mut i = 0;
        while i < 8 {
            let v = if sh >= 32 { 0 } else { __r_u32(&a.0, i) << sh };
            __w_u32(&mut out, i, v);
            i += 1;
        }
        __m256i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "avx2")]
    pub fn _mm256_srli_epi64<const IMM8: i32>(a: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let sh = IMM8 as u32;
        let mut i = 0;
        while i < 4 {
            let v = if sh >= 64 { 0 } else { __r_u64(&a.0, i) >> sh };
            __w_u64(&mut out, i, v);
            i += 1;
        }
        __m256i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "avx2")]
    pub fn _mm256_slli_epi64<const IMM8: i32>(a: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let sh = IMM8 as u32;
        let mut i = 0;
        while i < 4 {
            let v = if sh >= 64 { 0 } else { __r_u64(&a.0, i) << sh };
            __w_u64(&mut out, i, v);
            i += 1;
        }
        __m256i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "avx512f,avx512vl")]
    pub fn _mm256_rol_epi32<const IMM8: i32>(a: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let r = (IMM8 as u32) & 31;
        let mut i = 0;
        while i < 8 {
            __w_u32(&mut out, i, __r_u32(&a.0, i).rotate_left(r));
            i += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_unpacklo_epi8(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut lane = 0;
        while lane < 2 {
            let base = lane * 16;
            let mut i = 0;
            while i < 8 {
                out[base + 2 * i] = a.0[base + i];
                out[base + 2 * i + 1] = b.0[base + i];
                i += 1;
            }
            lane += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_unpackhi_epi8(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut lane = 0;
        while lane < 2 {
            let base = lane * 16;
            let mut i = 0;
            while i < 8 {
                out[base + 2 * i] = a.0[base + 8 + i];
                out[base + 2 * i + 1] = b.0[base + 8 + i];
                i += 1;
            }
            lane += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_unpacklo_epi32(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut lane = 0;
        while lane < 2 {
            let base = lane * 4;
            __w_u32(&mut out, base, __r_u32(&a.0, base));
            __w_u32(&mut out, base + 1, __r_u32(&b.0, base));
            __w_u32(&mut out, base + 2, __r_u32(&a.0, base + 1));
            __w_u32(&mut out, base + 3, __r_u32(&b.0, base + 1));
            lane += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_unpackhi_epi32(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut lane = 0;
        while lane < 2 {
            let base = lane * 4;
            __w_u32(&mut out, base, __r_u32(&a.0, base + 2));
            __w_u32(&mut out, base + 1, __r_u32(&b.0, base + 2));
            __w_u32(&mut out, base + 2, __r_u32(&a.0, base + 3));
            __w_u32(&mut out, base + 3, __r_u32(&b.0, base + 3));
            lane += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_unpacklo_epi64(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        __w_u64(&mut out, 0, __r_u64(&a.0, 0));
        __w_u64(&mut out, 1, __r_u64(&b.0, 0));
        __w_u64(&mut out, 2, __r_u64(&a.0, 2));
        __w_u64(&mut out, 3, __r_u64(&b.0, 2));
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_unpackhi_epi64(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        __w_u64(&mut out, 0, __r_u64(&a.0, 1));
        __w_u64(&mut out, 1, __r_u64(&b.0, 1));
        __w_u64(&mut out, 2, __r_u64(&a.0, 3));
        __w_u64(&mut out, 3, __r_u64(&b.0, 3));
        __m256i(out)
    }
    #[rustc_legacy_const_generics(2)]
    #[target_feature(enable = "avx2")]
    pub fn _mm256_permute2x128_si256<const IMM8: i32>(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut lane = 0;
        while lane < 2 {
            let sel = (IMM8 >> ((lane * 4) as i32)) & 0x0F;
            let dst = lane * 16;
            if (sel & 8) == 0 {
                let src = match sel & 3 {
                    0 => &a.0[0..16],
                    1 => &a.0[16..32],
                    2 => &b.0[0..16],
                    _ => &b.0[16..32],
                };
                let mut i = 0;
                while i < 16 { out[dst + i] = src[i]; i += 1; }
            }
            lane += 1;
        }
        __m256i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "avx2")]
    pub fn _mm256_permute4x64_epi64<const IMM8: i32>(a: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 4 {
            let idx = ((IMM8 >> ((i * 2) as i32)) & 3) as usize;
            __w_u64(&mut out, i, __r_u64(&a.0, idx));
            i += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_permutevar8x32_epi32(a: __m256i, idx: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 8 {
            let k = (__r_u32(&idx.0, i) & 7) as usize;
            __w_u32(&mut out, i, __r_u32(&a.0, k));
            i += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx512f,avx512vl")]
    pub fn _mm256_permutex2var_epi64(a: __m256i, idx: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 4 {
            let k = (__r_u64(&idx.0, i) & 7) as usize;
            let v = if k < 4 { __r_u64(&a.0, k) } else { __r_u64(&b.0, k - 4) };
            __w_u64(&mut out, i, v);
            i += 1;
        }
        __m256i(out)
    }
    #[rustc_legacy_const_generics(2)]
    #[target_feature(enable = "vpclmulqdq")]
    pub fn _mm256_clmulepi64_epi128<const IMM8: i32>(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut lane = 0;
        while lane < 2 {
            let base = lane * 2;
            let av = __r_u64(&a.0, base + ((IMM8 & 1) as usize));
            let bv = __r_u64(&b.0, base + (((IMM8 >> 4) & 1) as usize));
            let (lo, hi) = __clmul64(av, bv);
            __w_u64(&mut out, base, lo);
            __w_u64(&mut out, base + 1, hi);
            lane += 1;
        }
        __m256i(out)
    }

    pub const _MM_FROUND_TO_NEAREST_INT: i32 = 0x00;
    pub const _MM_FROUND_TO_NEG_INF: i32 = 0x01;
    pub const _MM_FROUND_TO_POS_INF: i32 = 0x02;
    pub const _MM_FROUND_TO_ZERO: i32 = 0x03;
    pub const _MM_FROUND_CUR_DIRECTION: i32 = 0x04;
    pub const _MM_FROUND_NO_EXC: i32 = 0x08;

    fn __f16_to_f32(h: u16) -> f32 {
        let sign = ((h & 0x8000) as u32) << 16;
        let exp = ((h >> 10) & 0x1F) as u32;
        let mant = (h & 0x03FF) as u32;
        let bits: u32 = if exp == 0 {
            if mant == 0 {
                sign
            } else {
                let mut m = mant;
                let mut e: u32 = 127 - 14;
                while (m & 0x0400) == 0 {
                    m <<= 1;
                    e -= 1;
                }
                sign | (e << 23) | ((m & 0x03FF) << 13)
            }
        } else if exp == 31 {
            if mant == 0 {
                sign | 0x7F80_0000
            } else {
                sign | 0x7FC0_0000 | (mant << 13)
            }
        } else {
            sign | ((exp + (127 - 15)) << 23) | (mant << 13)
        };
        f32::from_bits(bits)
    }

    /// The bits of `f` in half precision, rounded as the immediate of `vcvtps2ph` says: to the
    /// nearest, down, up, or to zero. The mode of the program, the one from 4 on, is the first.
    fn __f32_to_f16(f: f32, rounding: i32) -> u16 {
        let bits = f.to_bits();
        let sign = ((bits >> 16) & 0x8000) as u16;
        let (exp, mant) = ((bits >> 23 & 0xFF) as i32, bits & 0x007F_FFFF);
        if exp == 255 {
            let payload = if mant == 0 { 0 } else { (mant >> 13) as u16 | 0x0200 };
            return sign | 0x7C00 | payload;
        }
        let (e, sig) = if exp == 0 { (-126, mant) } else { (exp - 127, mant | 0x0080_0000) };
        // The number of bits that the result does not have.
        let shift = 13 + (-14 - e).clamp(0, 12) as u32;
        let (kept, rest, half) = (sig >> shift, sig & ((1 << shift) - 1), 1 << (shift - 1));
        let goes_up = match rounding {
            1 => sign != 0 && rest != 0,
            2 => sign == 0 && rest != 0,
            3 => false,
            _ => rest > half || rest == half && kept & 1 != 0,
        };
        if e > 15 {
            let is_infinite = match rounding { 1 => sign != 0, 2 => sign == 0, 3 => false, _ => true };
            return sign | if is_infinite { 0x7C00 } else { 0x7BFF };
        }
        // `kept` has the leading one of a normal number, and a carry goes to the exponent.
        sign | ((((e + 14).max(0) as u32) << 10) + kept + goes_up as u32) as u16
    }

    #[target_feature(enable = "sse2")]
    pub fn _mm_subs_epu8(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 16 {
            out[i] = if a.0[i] > b.0[i] { a.0[i] - b.0[i] } else { 0 };
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "sse4.1")]
    pub fn _mm_testz_si128(a: __m128i, b: __m128i) -> i32 {
        let mut i = 0;
        while i < 16 {
            if (a.0[i] & b.0[i]) != 0 {
                return 0;
            }
            i += 1;
        }
        1
    }
    #[rustc_legacy_const_generics(2)]
    #[target_feature(enable = "sse2")]
    pub fn _mm_shuffle_pd<const MASK: i32>(a: __m128d, b: __m128d) -> __m128d {
        __m128d([a.0[(MASK & 1) as usize], b.0[((MASK >> 1) & 1) as usize]])
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_set_sd(a: f64) -> __m128d {
        __m128d([a, 0.0])
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_set_ss(a: f32) -> __m128 {
        __m128([a, 0.0, 0.0, 0.0])
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_cvtsd_f64(a: __m128d) -> f64 {
        a.0[0]
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_sqrt_pd(a: __m128d) -> __m128d {
        __m128d([a.0[0].sqrt(), a.0[1].sqrt()])
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_sqrt_sd(a: __m128d, b: __m128d) -> __m128d {
        __m128d([b.0[0].sqrt(), a.0[1]])
    }
    #[target_feature(enable = "sse")]
    pub fn _mm_sqrt_ss(a: __m128) -> __m128 {
        __m128([a.0[0].sqrt(), a.0[1], a.0[2], a.0[3]])
    }
    #[target_feature(enable = "f16c")]
    pub fn _mm_cvtph_ps(a: __m128i) -> __m128 {
        __m128([
            __f16_to_f32(__r_u16(&a.0, 0)),
            __f16_to_f32(__r_u16(&a.0, 1)),
            __f16_to_f32(__r_u16(&a.0, 2)),
            __f16_to_f32(__r_u16(&a.0, 3)),
        ])
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "f16c")]
    pub fn _mm_cvtps_ph<const IMM_ROUNDING: i32>(a: __m128) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 4 {
            __w_u16(&mut out, i, __f32_to_f16(a.0[i], IMM_ROUNDING));
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "f16c")]
    pub fn _mm256_cvtph_ps(a: __m128i) -> __m256 {
        __m256([
            __f16_to_f32(__r_u16(&a.0, 0)),
            __f16_to_f32(__r_u16(&a.0, 1)),
            __f16_to_f32(__r_u16(&a.0, 2)),
            __f16_to_f32(__r_u16(&a.0, 3)),
            __f16_to_f32(__r_u16(&a.0, 4)),
            __f16_to_f32(__r_u16(&a.0, 5)),
            __f16_to_f32(__r_u16(&a.0, 6)),
            __f16_to_f32(__r_u16(&a.0, 7)),
        ])
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "f16c")]
    pub fn _mm256_cvtps_ph<const IMM_ROUNDING: i32>(a: __m256) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 8 {
            __w_u16(&mut out, i, __f32_to_f16(a.0[i], IMM_ROUNDING));
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_testz_si256(a: __m256i, b: __m256i) -> i32 {
        let mut i = 0;
        while i < 32 {
            if (a.0[i] & b.0[i]) != 0 {
                return 0;
            }
            i += 1;
        }
        1
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_add_epi16(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 16 {
            __w_u16(&mut out, i, __r_u16(&a.0, i).wrapping_add(__r_u16(&b.0, i)));
            i += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_packus_epi16(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut lane = 0;
        while lane < 2 {
            let mut i = 0;
            while i < 8 {
                let va = __r_u16(&a.0, lane * 8 + i) as i16;
                out[lane * 16 + i] = if va < 0 { 0 } else if va > 255 { 255 } else { va as u8 };
                let vb = __r_u16(&b.0, lane * 8 + i) as i16;
                out[lane * 16 + 8 + i] = if vb < 0 { 0 } else if vb > 255 { 255 } else { vb as u8 };
                i += 1;
            }
            lane += 1;
        }
        __m256i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "avx2")]
    pub fn _mm256_slli_epi16<const IMM8: i32>(a: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let sh = IMM8 as u32;
        let mut i = 0;
        while i < 16 {
            let v = if sh > 15 { 0u16 } else { __r_u16(&a.0, i) << sh };
            __w_u16(&mut out, i, v);
            i += 1;
        }
        __m256i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "avx2")]
    pub fn _mm256_srai_epi16<const IMM8: i32>(a: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let sh = if (IMM8 as u32) > 15 { 15u32 } else { IMM8 as u32 };
        let mut i = 0;
        while i < 16 {
            let v = ((__r_u16(&a.0, i) as i16) >> sh) as u16;
            __w_u16(&mut out, i, v);
            i += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx")]
    pub unsafe fn _mm256_storeu2_m128i(hiaddr: *mut __m128i, loaddr: *mut __m128i, a: __m256i) {
        let lo = loaddr as *mut u8;
        let hi = hiaddr as *mut u8;
        let mut i = 0;
        while i < 16 {
            *lo.add(i) = a.0[i];
            *hi.add(i) = a.0[16 + i];
            i += 1;
        }
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_cmpeq_epi32(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 8 {
            let v = if __r_u32(&a.0, i) == __r_u32(&b.0, i) { 0xFFFF_FFFFu32 } else { 0u32 };
            __w_u32(&mut out, i, v);
            i += 1;
        }
        __m256i(out)
    }

    // 512-bit AVX-512 integer intrinsics
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_setzero_si512() -> __m512i {
        __m512i([0u8; 64])
    }
    #[target_feature(enable = "avx512f")]
    pub unsafe fn _mm512_loadu_si512(mem_addr: *const __m512i) -> __m512i {
        let p = mem_addr as *const u8;
        let mut out = [0u8; 64];
        let mut i = 0;
        while i < 64 { out[i] = *p.add(i); i += 1; }
        __m512i(out)
    }
    #[target_feature(enable = "avx512f")]
    pub unsafe fn _mm512_storeu_si512(mem_addr: *mut __m512i, a: __m512i) {
        let p = mem_addr as *mut u8;
        let mut i = 0;
        while i < 64 { *p.add(i) = a.0[i]; i += 1; }
    }
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_set_epi32(
        e15: i32, e14: i32, e13: i32, e12: i32, e11: i32, e10: i32, e9: i32, e8: i32,
        e7: i32, e6: i32, e5: i32, e4: i32, e3: i32, e2: i32, e1: i32, e0: i32,
    ) -> __m512i {
        let mut out = [0u8; 64];
        let vals = [e0, e1, e2, e3, e4, e5, e6, e7, e8, e9, e10, e11, e12, e13, e14, e15];
        let mut i = 0;
        while i < 16 { __w_u32(&mut out, i, vals[i] as u32); i += 1; }
        __m512i(out)
    }
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_setr_epi32(
        e0: i32, e1: i32, e2: i32, e3: i32, e4: i32, e5: i32, e6: i32, e7: i32,
        e8: i32, e9: i32, e10: i32, e11: i32, e12: i32, e13: i32, e14: i32, e15: i32,
    ) -> __m512i {
        _mm512_set_epi32(e15, e14, e13, e12, e11, e10, e9, e8, e7, e6, e5, e4, e3, e2, e1, e0)
    }
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_set4_epi32(d: i32, c: i32, b: i32, a: i32) -> __m512i {
        _mm512_set_epi32(d, c, b, a, d, c, b, a, d, c, b, a, d, c, b, a)
    }
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_set_epi64(
        e7: i64, e6: i64, e5: i64, e4: i64, e3: i64, e2: i64, e1: i64, e0: i64,
    ) -> __m512i {
        let mut out = [0u8; 64];
        let vals = [e0, e1, e2, e3, e4, e5, e6, e7];
        let mut i = 0;
        while i < 8 { __w_u64(&mut out, i, vals[i] as u64); i += 1; }
        __m512i(out)
    }
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_setr_epi64(
        e0: i64, e1: i64, e2: i64, e3: i64, e4: i64, e5: i64, e6: i64, e7: i64,
    ) -> __m512i {
        _mm512_set_epi64(e7, e6, e5, e4, e3, e2, e1, e0)
    }
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_castsi128_si512(a: __m128i) -> __m512i {
        let mut out = [0u8; 64];
        let mut i = 0;
        while i < 16 { out[i] = a.0[i]; i += 1; }
        __m512i(out)
    }
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_zextsi128_si512(a: __m128i) -> __m512i {
        _mm512_castsi128_si512(a)
    }
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_castsi512_si128(a: __m512i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 16 { out[i] = a.0[i]; i += 1; }
        __m128i(out)
    }
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_castsi512_si256(a: __m512i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 32 { out[i] = a.0[i]; i += 1; }
        __m256i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_extracti64x4_epi64<const IMM1: i32>(a: __m512i) -> __m256i {
        let off = if (IMM1 & 1) != 0 { 32 } else { 0 };
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 32 { out[i] = a.0[off + i]; i += 1; }
        __m256i(out)
    }
    #[rustc_legacy_const_generics(2)]
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_inserti32x4<const IMM8: i32>(a: __m512i, b: __m128i) -> __m512i {
        let off = ((IMM8 & 3) as usize) * 16;
        let mut out = a.0;
        let mut i = 0;
        while i < 16 { out[off + i] = b.0[i]; i += 1; }
        __m512i(out)
    }
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_permutexvar_epi32(idx: __m512i, a: __m512i) -> __m512i {
        let mut out = [0u8; 64];
        let mut i = 0;
        while i < 16 {
            let k = (__r_u32(&idx.0, i) & 15) as usize;
            __w_u32(&mut out, i, __r_u32(&a.0, k));
            i += 1;
        }
        __m512i(out)
    }
    #[rustc_legacy_const_generics(3)]
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_ternarylogic_epi32<const IMM8: i32>(a: __m512i, b: __m512i, c: __m512i) -> __m512i {
        let mut out = [0u8; 64];
        let mut i = 0;
        while i < 64 {
            let av = a.0[i];
            let bv = b.0[i];
            let cv = c.0[i];
            let mut r: u8 = 0;
            if (IMM8 & 0x01) != 0 { r |= !av & !bv & !cv; }
            if (IMM8 & 0x02) != 0 { r |= !av & !bv &  cv; }
            if (IMM8 & 0x04) != 0 { r |= !av &  bv & !cv; }
            if (IMM8 & 0x08) != 0 { r |= !av &  bv &  cv; }
            if (IMM8 & 0x10) != 0 { r |=  av & !bv & !cv; }
            if (IMM8 & 0x20) != 0 { r |=  av & !bv &  cv; }
            if (IMM8 & 0x40) != 0 { r |=  av &  bv & !cv; }
            if (IMM8 & 0x80) != 0 { r |=  av &  bv &  cv; }
            out[i] = r;
            i += 1;
        }
        __m512i(out)
    }
    #[target_feature(enable = "avx512vnni")]
    pub fn _mm512_dpbusd_epi32(src: __m512i, a: __m512i, b: __m512i) -> __m512i {
        let mut out = [0u8; 64];
        let mut i = 0;
        while i < 16 {
            let base = i * 4;
            let p0 = (a.0[base] as i32) * (b.0[base] as i8 as i32);
            let p1 = (a.0[base + 1] as i32) * (b.0[base + 1] as i8 as i32);
            let p2 = (a.0[base + 2] as i32) * (b.0[base + 2] as i8 as i32);
            let p3 = (a.0[base + 3] as i32) * (b.0[base + 3] as i8 as i32);
            let s = (__r_u32(&src.0, i) as i32)
                .wrapping_add(p0)
                .wrapping_add(p1)
                .wrapping_add(p2)
                .wrapping_add(p3);
            __w_u32(&mut out, i, s as u32);
            i += 1;
        }
        __m512i(out)
    }
    #[target_feature(enable = "avx512bw")]
    pub fn _mm512_cmpeq_epu8_mask(a: __m512i, b: __m512i) -> __mmask64 {
        let mut m: u64 = 0;
        let mut i = 0;
        while i < 64 {
            if a.0[i] == b.0[i] {
                m |= 1u64 << (i as u32);
            }
            i += 1;
        }
        m
    }
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_broadcast_i32x4(a: __m128i) -> __m512i {
        let mut out = [0u8; 64];
        let mut lane = 0;
        while lane < 4 {
            let mut i = 0;
            while i < 16 { out[lane * 16 + i] = a.0[i]; i += 1; }
            lane += 1;
        }
        __m512i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_extracti32x4_epi32<const IMM2: i32>(a: __m512i) -> __m128i {
        let off = ((IMM2 & 3) as usize) * 16;
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 16 { out[i] = a.0[off + i]; i += 1; }
        __m128i(out)
    }
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_xor_si512(a: __m512i, b: __m512i) -> __m512i {
        let mut out = [0u8; 64];
        let mut i = 0;
        while i < 64 { out[i] = a.0[i] ^ b.0[i]; i += 1; }
        __m512i(out)
    }
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_and_si512(a: __m512i, b: __m512i) -> __m512i {
        let mut out = [0u8; 64];
        let mut i = 0;
        while i < 64 { out[i] = a.0[i] & b.0[i]; i += 1; }
        __m512i(out)
    }
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_or_si512(a: __m512i, b: __m512i) -> __m512i {
        let mut out = [0u8; 64];
        let mut i = 0;
        while i < 64 { out[i] = a.0[i] | b.0[i]; i += 1; }
        __m512i(out)
    }
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_add_epi32(a: __m512i, b: __m512i) -> __m512i {
        let mut out = [0u8; 64];
        let mut i = 0;
        while i < 16 { __w_u32(&mut out, i, __r_u32(&a.0, i).wrapping_add(__r_u32(&b.0, i))); i += 1; }
        __m512i(out)
    }
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_add_epi64(a: __m512i, b: __m512i) -> __m512i {
        let mut out = [0u8; 64];
        let mut i = 0;
        while i < 8 { __w_u64(&mut out, i, __r_u64(&a.0, i).wrapping_add(__r_u64(&b.0, i))); i += 1; }
        __m512i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_rol_epi32<const IMM8: i32>(a: __m512i) -> __m512i {
        let mut out = [0u8; 64];
        let r = (IMM8 as u32) & 31;
        let mut i = 0;
        while i < 16 { __w_u32(&mut out, i, __r_u32(&a.0, i).rotate_left(r)); i += 1; }
        __m512i(out)
    }
    pub type _MM_PERM_ENUM = i32;
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_shuffle_epi32<const MASK: _MM_PERM_ENUM>(a: __m512i) -> __m512i {
        let mut out = [0u8; 64];
        let mut lane = 0;
        while lane < 4 {
            let base = lane * 4;
            let mut i = 0;
            while i < 4 {
                let idx = ((MASK >> ((i * 2) as i32)) & 3) as usize;
                __w_u32(&mut out, base + i, __r_u32(&a.0, base + idx));
                i += 1;
            }
            lane += 1;
        }
        __m512i(out)
    }
    #[rustc_legacy_const_generics(2)]
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_shuffle_i32x4<const MASK: i32>(a: __m512i, b: __m512i) -> __m512i {
        let mut out = [0u8; 64];
        let mut lane = 0;
        while lane < 4 {
            let idx = ((MASK >> ((lane * 2) as i32)) & 3) as usize;
            let src = if lane < 2 { &a.0 } else { &b.0 };
            let mut i = 0;
            while i < 16 { out[lane * 16 + i] = src[idx * 16 + i]; i += 1; }
            lane += 1;
        }
        __m512i(out)
    }
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_permutex2var_epi64(a: __m512i, idx: __m512i, b: __m512i) -> __m512i {
        let mut out = [0u8; 64];
        let mut i = 0;
        while i < 8 {
            let k = (__r_u64(&idx.0, i) & 15) as usize;
            let v = if k < 8 { __r_u64(&a.0, k) } else { __r_u64(&b.0, k - 8) };
            __w_u64(&mut out, i, v);
            i += 1;
        }
        __m512i(out)
    }
    #[rustc_legacy_const_generics(2)]
    #[target_feature(enable = "vpclmulqdq,avx512f")]
    pub fn _mm512_clmulepi64_epi128<const IMM8: i32>(a: __m512i, b: __m512i) -> __m512i {
        let mut out = [0u8; 64];
        let mut lane = 0;
        while lane < 4 {
            let base = lane * 2;
            let av = __r_u64(&a.0, base + ((IMM8 & 1) as usize));
            let bv = __r_u64(&b.0, base + (((IMM8 >> 4) & 1) as usize));
            let (lo, hi) = __clmul64(av, bv);
            __w_u64(&mut out, base, lo);
            __w_u64(&mut out, base + 1, hi);
            lane += 1;
        }
        __m512i(out)
    }
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_set1_epi16(a: i16) -> __m512i {
        let mut out = [0u8; 64];
        let mut i = 0;
        while i < 32 { __w_u16(&mut out, i, a as u16); i += 1; }
        __m512i(out)
    }
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_set_epi8(
        e63: i8, e62: i8, e61: i8, e60: i8, e59: i8, e58: i8, e57: i8, e56: i8,
        e55: i8, e54: i8, e53: i8, e52: i8, e51: i8, e50: i8, e49: i8, e48: i8,
        e47: i8, e46: i8, e45: i8, e44: i8, e43: i8, e42: i8, e41: i8, e40: i8,
        e39: i8, e38: i8, e37: i8, e36: i8, e35: i8, e34: i8, e33: i8, e32: i8,
        e31: i8, e30: i8, e29: i8, e28: i8, e27: i8, e26: i8, e25: i8, e24: i8,
        e23: i8, e22: i8, e21: i8, e20: i8, e19: i8, e18: i8, e17: i8, e16: i8,
        e15: i8, e14: i8, e13: i8, e12: i8, e11: i8, e10: i8, e9: i8, e8: i8,
        e7: i8, e6: i8, e5: i8, e4: i8, e3: i8, e2: i8, e1: i8, e0: i8,
    ) -> __m512i {
        __m512i([
            e0 as u8, e1 as u8, e2 as u8, e3 as u8, e4 as u8, e5 as u8, e6 as u8, e7 as u8,
            e8 as u8, e9 as u8, e10 as u8, e11 as u8, e12 as u8, e13 as u8, e14 as u8, e15 as u8,
            e16 as u8, e17 as u8, e18 as u8, e19 as u8, e20 as u8, e21 as u8, e22 as u8, e23 as u8,
            e24 as u8, e25 as u8, e26 as u8, e27 as u8, e28 as u8, e29 as u8, e30 as u8, e31 as u8,
            e32 as u8, e33 as u8, e34 as u8, e35 as u8, e36 as u8, e37 as u8, e38 as u8, e39 as u8,
            e40 as u8, e41 as u8, e42 as u8, e43 as u8, e44 as u8, e45 as u8, e46 as u8, e47 as u8,
            e48 as u8, e49 as u8, e50 as u8, e51 as u8, e52 as u8, e53 as u8, e54 as u8, e55 as u8,
            e56 as u8, e57 as u8, e58 as u8, e59 as u8, e60 as u8, e61 as u8, e62 as u8, e63 as u8,
        ])
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "avx512f")]
    pub fn _mm512_slli_epi32<const IMM8: u32>(a: __m512i) -> __m512i {
        let mut out = [0u8; 64];
        let sh = IMM8;
        let mut i = 0;
        while i < 16 {
            let v = if sh >= 32 { 0 } else { __r_u32(&a.0, i) << sh };
            __w_u32(&mut out, i, v);
            i += 1;
        }
        __m512i(out)
    }
    #[target_feature(enable = "avx512bw")]
    pub fn _mm512_sad_epu8(a: __m512i, b: __m512i) -> __m512i {
        let mut out = [0u8; 64];
        let mut lane = 0;
        while lane < 8 {
            let mut s: u64 = 0;
            let mut i = 0;
            while i < 8 {
                let av = a.0[lane * 8 + i];
                let bv = b.0[lane * 8 + i];
                s += if av >= bv { (av - bv) as u64 } else { (bv - av) as u64 };
                i += 1;
            }
            __w_u64(&mut out, lane, s);
            lane += 1;
        }
        __m512i(out)
    }
    #[target_feature(enable = "avx512bw")]
    pub fn _mm512_madd_epi16(a: __m512i, b: __m512i) -> __m512i {
        let mut out = [0u8; 64];
        let mut i = 0;
        while i < 16 {
            let s = (__r_u16(&a.0, 2 * i) as i16 as i32) * (__r_u16(&b.0, 2 * i) as i16 as i32)
                + (__r_u16(&a.0, 2 * i + 1) as i16 as i32) * (__r_u16(&b.0, 2 * i + 1) as i16 as i32);
            __w_u32(&mut out, i, s as u32);
            i += 1;
        }
        __m512i(out)
    }
    #[target_feature(enable = "avx512bw")]
    pub fn _mm512_maddubs_epi16(a: __m512i, b: __m512i) -> __m512i {
        let mut out = [0u8; 64];
        let mut i = 0;
        while i < 32 {
            let s = (a.0[2 * i] as i32) * (b.0[2 * i] as i8 as i32)
                + (a.0[2 * i + 1] as i32) * (b.0[2 * i + 1] as i8 as i32);
            let sat = if s > 32767 { 32767 } else if s < -32768 { -32768 } else { s };
            __w_u16(&mut out, i, sat as i16 as u16);
            i += 1;
        }
        __m512i(out)
    }

    #[inline]
    fn __round_ties_even_i32(x: f32) -> i32 {
        if x != x || x >= 2147483648.0f32 || x < -2147483648.0f32 {
            return -2147483648i32;
        }
        let trunc = x as i32;
        let frac = x - (trunc as f32);
        if frac > 0.5f32 {
            trunc.wrapping_add(1)
        } else if frac < -0.5f32 {
            trunc.wrapping_sub(1)
        } else if frac == 0.5f32 {
            if (trunc & 1) != 0 { trunc.wrapping_add(1) } else { trunc }
        } else if frac == -0.5f32 {
            if (trunc & 1) != 0 { trunc.wrapping_sub(1) } else { trunc }
        } else {
            trunc
        }
    }

    #[target_feature(enable = "sse")]
    pub unsafe fn _mm_load_ss(p: *const f32) -> __m128 {
        __m128([*p, 0.0f32, 0.0f32, 0.0f32])
    }
    #[target_feature(enable = "avx")]
    pub fn _mm_broadcast_ss(f: &f32) -> __m128 {
        unsafe {
            let v = *f;
            __m128([v, v, v, v])
        }
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "sse4.1")]
    pub fn _mm_extract_ps<const IMM8: i32>(a: __m128) -> i32 {
        a.0[(IMM8 as usize) & 3].to_bits() as i32
    }
    #[target_feature(enable = "sse2")]
    pub unsafe fn _mm_loadu_si64(mem_addr: *const u8) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 8 {
            out[i] = *mem_addr.add(i);
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_add_epi16(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 8 {
            __w_u16(&mut out, i, __r_u16(&a.0, i).wrapping_add(__r_u16(&b.0, i)));
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_max_epi16(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 8 {
            let av = __r_u16(&a.0, i) as i16;
            let bv = __r_u16(&b.0, i) as i16;
            __w_u16(&mut out, i, if av > bv { av } else { bv } as u16);
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_min_epi16(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 8 {
            let av = __r_u16(&a.0, i) as i16;
            let bv = __r_u16(&b.0, i) as i16;
            __w_u16(&mut out, i, if av < bv { av } else { bv } as u16);
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "sse4.1")]
    pub fn _mm_max_epi32(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 4 {
            let av = __r_u32(&a.0, i) as i32;
            let bv = __r_u32(&b.0, i) as i32;
            __w_u32(&mut out, i, if av > bv { av } else { bv } as u32);
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "sse4.1")]
    pub fn _mm_min_epi32(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 4 {
            let av = __r_u32(&a.0, i) as i32;
            let bv = __r_u32(&b.0, i) as i32;
            __w_u32(&mut out, i, if av < bv { av } else { bv } as u32);
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "ssse3")]
    pub fn _mm_mulhrs_epi16(a: __m128i, b: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 8 {
            let prod = (__r_u16(&a.0, i) as i16 as i32) * (__r_u16(&b.0, i) as i16 as i32);
            let r = (((prod >> 14) + 1) >> 1) as i16;
            __w_u16(&mut out, i, r as u16);
            i += 1;
        }
        __m128i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "sse2")]
    pub fn _mm_srai_epi32<const IMM8: i32>(a: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let sh = if IMM8 < 0 || IMM8 > 31 { 31u32 } else { IMM8 as u32 };
        let mut i = 0;
        while i < 4 {
            __w_u32(&mut out, i, ((__r_u32(&a.0, i) as i32) >> sh) as u32);
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "sse4.1")]
    pub fn _mm_cvtepi16_epi32(a: __m128i) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 4 {
            __w_u32(&mut out, i, (__r_u16(&a.0, i) as i16 as i32) as u32);
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_cvtps_epi32(a: __m128) -> __m128i {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 4 {
            __w_u32(&mut out, i, __round_ties_even_i32(a.0[i]) as u32);
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "sse2")]
    pub fn _mm_setr_epi16(
        e0: i16, e1: i16, e2: i16, e3: i16, e4: i16, e5: i16, e6: i16, e7: i16,
    ) -> __m128i {
        let mut out = [0u8; 16];
        let vals = [e0, e1, e2, e3, e4, e5, e6, e7];
        let mut i = 0;
        while i < 8 {
            __w_u16(&mut out, i, vals[i] as u16);
            i += 1;
        }
        __m128i(out)
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_setzero_ps() -> __m256 {
        __m256([0.0f32; 8])
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_set1_ps(a: f32) -> __m256 {
        __m256([a; 8])
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_setr_ps(
        e0: f32, e1: f32, e2: f32, e3: f32, e4: f32, e5: f32, e6: f32, e7: f32,
    ) -> __m256 {
        __m256([e0, e1, e2, e3, e4, e5, e6, e7])
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_add_ps(a: __m256, b: __m256) -> __m256 {
        let mut out = [0.0f32; 8];
        let mut i = 0;
        while i < 8 { out[i] = a.0[i] + b.0[i]; i += 1; }
        __m256(out)
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_sub_ps(a: __m256, b: __m256) -> __m256 {
        let mut out = [0.0f32; 8];
        let mut i = 0;
        while i < 8 { out[i] = a.0[i] - b.0[i]; i += 1; }
        __m256(out)
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_mul_ps(a: __m256, b: __m256) -> __m256 {
        let mut out = [0.0f32; 8];
        let mut i = 0;
        while i < 8 { out[i] = a.0[i] * b.0[i]; i += 1; }
        __m256(out)
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_max_ps(a: __m256, b: __m256) -> __m256 {
        let mut out = [0.0f32; 8];
        let mut i = 0;
        while i < 8 { out[i] = if a.0[i] > b.0[i] { a.0[i] } else { b.0[i] }; i += 1; }
        __m256(out)
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_min_ps(a: __m256, b: __m256) -> __m256 {
        let mut out = [0.0f32; 8];
        let mut i = 0;
        while i < 8 { out[i] = if a.0[i] < b.0[i] { a.0[i] } else { b.0[i] }; i += 1; }
        __m256(out)
    }
    #[target_feature(enable = "fma")]
    pub fn _mm256_fmadd_ps(a: __m256, b: __m256, c: __m256) -> __m256 {
        let mut out = [0.0f32; 8];
        let mut i = 0;
        while i < 8 { out[i] = (a.0[i]).mul_add(b.0[i], c.0[i]); i += 1; }
        __m256(out)
    }
    #[target_feature(enable = "fma")]
    pub fn _mm256_fnmadd_ps(a: __m256, b: __m256, c: __m256) -> __m256 {
        let mut out = [0.0f32; 8];
        let mut i = 0;
        while i < 8 { out[i] = (-a.0[i]).mul_add(b.0[i], c.0[i]); i += 1; }
        __m256(out)
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_castps128_ps256(a: __m128) -> __m256 {
        __m256([a.0[0], a.0[1], a.0[2], a.0[3], 0.0f32, 0.0f32, 0.0f32, 0.0f32])
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_castps256_ps128(a: __m256) -> __m128 {
        __m128([a.0[0], a.0[1], a.0[2], a.0[3]])
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "avx")]
    pub fn _mm256_extractf128_ps<const IMM1: i32>(a: __m256) -> __m128 {
        if (IMM1 & 1) == 0 {
            __m128([a.0[0], a.0[1], a.0[2], a.0[3]])
        } else {
            __m128([a.0[4], a.0[5], a.0[6], a.0[7]])
        }
    }
    #[rustc_legacy_const_generics(2)]
    #[target_feature(enable = "avx")]
    pub fn _mm256_insertf128_ps<const IMM1: i32>(a: __m256, b: __m128) -> __m256 {
        let mut out = a.0;
        let off = if (IMM1 & 1) == 0 { 0 } else { 4 };
        out[off] = b.0[0];
        out[off + 1] = b.0[1];
        out[off + 2] = b.0[2];
        out[off + 3] = b.0[3];
        __m256(out)
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_cvtps_epi32(a: __m256) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 8 {
            __w_u32(&mut out, i, __round_ties_even_i32(a.0[i]) as u32);
            i += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_set_epi16(
        e15: i16, e14: i16, e13: i16, e12: i16, e11: i16, e10: i16, e9: i16, e8: i16,
        e7: i16, e6: i16, e5: i16, e4: i16, e3: i16, e2: i16, e1: i16, e0: i16,
    ) -> __m256i {
        let mut out = [0u8; 32];
        let vals = [e0, e1, e2, e3, e4, e5, e6, e7, e8, e9, e10, e11, e12, e13, e14, e15];
        let mut i = 0;
        while i < 16 { __w_u16(&mut out, i, vals[i] as u16); i += 1; }
        __m256i(out)
    }
    #[target_feature(enable = "avx")]
    pub fn _mm256_setr_epi16(
        e0: i16, e1: i16, e2: i16, e3: i16, e4: i16, e5: i16, e6: i16, e7: i16,
        e8: i16, e9: i16, e10: i16, e11: i16, e12: i16, e13: i16, e14: i16, e15: i16,
    ) -> __m256i {
        let mut out = [0u8; 32];
        let vals = [e0, e1, e2, e3, e4, e5, e6, e7, e8, e9, e10, e11, e12, e13, e14, e15];
        let mut i = 0;
        while i < 16 { __w_u16(&mut out, i, vals[i] as u16); i += 1; }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_sub_epi16(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 16 {
            __w_u16(&mut out, i, __r_u16(&a.0, i).wrapping_sub(__r_u16(&b.0, i)));
            i += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_sub_epi32(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 8 {
            __w_u32(&mut out, i, __r_u32(&a.0, i).wrapping_sub(__r_u32(&b.0, i)));
            i += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_mullo_epi32(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 8 {
            __w_u32(&mut out, i, __r_u32(&a.0, i).wrapping_mul(__r_u32(&b.0, i)));
            i += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_mulhrs_epi16(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 16 {
            let prod = (__r_u16(&a.0, i) as i16 as i32) * (__r_u16(&b.0, i) as i16 as i32);
            let r = (((prod >> 14) + 1) >> 1) as i16;
            __w_u16(&mut out, i, r as u16);
            i += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_max_epi16(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 16 {
            let av = __r_u16(&a.0, i) as i16;
            let bv = __r_u16(&b.0, i) as i16;
            __w_u16(&mut out, i, if av > bv { av } else { bv } as u16);
            i += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_min_epi16(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 16 {
            let av = __r_u16(&a.0, i) as i16;
            let bv = __r_u16(&b.0, i) as i16;
            __w_u16(&mut out, i, if av < bv { av } else { bv } as u16);
            i += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_max_epi32(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 8 {
            let av = __r_u32(&a.0, i) as i32;
            let bv = __r_u32(&b.0, i) as i32;
            __w_u32(&mut out, i, if av > bv { av } else { bv } as u32);
            i += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_min_epi32(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 8 {
            let av = __r_u32(&a.0, i) as i32;
            let bv = __r_u32(&b.0, i) as i32;
            __w_u32(&mut out, i, if av < bv { av } else { bv } as u32);
            i += 1;
        }
        __m256i(out)
    }
    #[rustc_legacy_const_generics(1)]
    #[target_feature(enable = "avx2")]
    pub fn _mm256_srai_epi32<const IMM8: i32>(a: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let sh = if IMM8 < 0 || IMM8 > 31 { 31u32 } else { IMM8 as u32 };
        let mut i = 0;
        while i < 8 {
            __w_u32(&mut out, i, ((__r_u32(&a.0, i) as i32) >> sh) as u32);
            i += 1;
        }
        __m256i(out)
    }
    #[rustc_legacy_const_generics(2)]
    #[target_feature(enable = "avx2")]
    pub fn _mm256_blend_epi32<const IMM8: i32>(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut i = 0;
        while i < 8 {
            let v = if ((IMM8 >> i) & 1) != 0 { __r_u32(&b.0, i) } else { __r_u32(&a.0, i) };
            __w_u32(&mut out, i, v);
            i += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_packs_epi32(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut lane = 0;
        while lane < 2 {
            let mut i = 0;
            while i < 4 {
                let va = __r_u32(&a.0, lane * 4 + i) as i32;
                let sa = if va > 32767 { 32767 } else if va < -32768 { -32768 } else { va };
                __w_u16(&mut out, lane * 8 + i, sa as i16 as u16);
                let vb = __r_u32(&b.0, lane * 4 + i) as i32;
                let sb = if vb > 32767 { 32767 } else if vb < -32768 { -32768 } else { vb };
                __w_u16(&mut out, lane * 8 + 4 + i, sb as i16 as u16);
                i += 1;
            }
            lane += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_packus_epi32(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut lane = 0;
        while lane < 2 {
            let mut i = 0;
            while i < 4 {
                let va = __r_u32(&a.0, lane * 4 + i) as i32;
                let sa = if va > 65535 { 65535 } else if va < 0 { 0 } else { va };
                __w_u16(&mut out, lane * 8 + i, sa as u16);
                let vb = __r_u32(&b.0, lane * 4 + i) as i32;
                let sb = if vb > 65535 { 65535 } else if vb < 0 { 0 } else { vb };
                __w_u16(&mut out, lane * 8 + 4 + i, sb as u16);
                i += 1;
            }
            lane += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_unpacklo_epi16(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut lane = 0;
        while lane < 2 {
            let mut i = 0;
            while i < 4 {
                __w_u16(&mut out, lane * 8 + 2 * i, __r_u16(&a.0, lane * 8 + i));
                __w_u16(&mut out, lane * 8 + 2 * i + 1, __r_u16(&b.0, lane * 8 + i));
                i += 1;
            }
            lane += 1;
        }
        __m256i(out)
    }
    #[target_feature(enable = "avx2")]
    pub fn _mm256_unpackhi_epi16(a: __m256i, b: __m256i) -> __m256i {
        let mut out = [0u8; 32];
        let mut lane = 0;
        while lane < 2 {
            let mut i = 0;
            while i < 4 {
                __w_u16(&mut out, lane * 8 + 2 * i, __r_u16(&a.0, lane * 8 + 4 + i));
                __w_u16(&mut out, lane * 8 + 2 * i + 1, __r_u16(&b.0, lane * 8 + 4 + i));
                i += 1;
            }
            lane += 1;
        }
        __m256i(out)
    }
}
pub use self::__arch_x86::*;
