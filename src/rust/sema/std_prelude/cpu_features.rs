/// What the processor has and the system lets programs use, for `is_x86_feature_detected!` and
/// `is_aarch64_feature_detected!`. The compiler has the bits of each feature.
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
mod __cpu_features {
    use crate::sync::atomic::{AtomicBool, AtomicU64, Ordering};

    #[cfg(target_arch = "x86_64")]
    type Words = [u32; 11];
    /// AT_HWCAP and AT_HWCAP2 of Linux. For other systems these are the bits of what they tell.
    #[cfg(target_arch = "aarch64")]
    type Words = [u64; 2];

    static IS_KNOWN: AtomicBool = AtomicBool::new(false);
    static WORDS: [AtomicU64; 11] = [const { AtomicU64::new(0) }; 11];

    /// Whether the bits of the mask are set in the word. The system is asked once, or by some
    /// threads at the same time, which get the same answer.
    pub fn has(word: usize, mask: u64) -> bool {
        if !IS_KNOWN.load(Ordering::Acquire) {
            for (to, word) in WORDS.iter().zip(detect()) {
                to.store(word.into(), Ordering::Relaxed);
            }
            IS_KNOWN.store(true, Ordering::Release);
        }
        WORDS[word].load(Ordering::Relaxed) & mask == mask
    }

    #[cfg(all(target_arch = "aarch64", target_os = "linux"))]
    fn detect() -> Words {
        unsafe extern "C" {
            fn getauxval(kind: usize) -> usize;
        }
        let [mut first, second] = [16, 26].map(|kind| unsafe { getauxval(kind) as u64 });
        // Numbers of half precision are in vectors as well, or these do not count.
        if first >> 9 & 3 == 1 {
            first &= !(1 << 1);
        }
        [first, second]
    }

    #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
    fn detect() -> Words {
        use crate::ffi::{CStr, c_char, c_int, c_void};
        use crate::ptr;

        unsafe extern "C" {
            fn sysctlbyname(
                name: *const c_char,
                old: *mut c_void,
                old_len: *mut usize,
                new: *const c_void,
                new_len: usize,
            ) -> c_int;
        }
        let is_set = |name: &CStr| {
            let (mut value, mut len) = (0i32, 4);
            let to = (&raw mut value).cast();
            unsafe { sysctlbyname(name.as_ptr(), to, &mut len, ptr::null(), 0) == 0 && value != 0 }
        };
        #[rustfmt::skip]
        let names = [
            (c"hw.optional.floatingpoint", 0, 1 << 0),
            (c"hw.optional.AdvSIMD", 0, 1 << 1),
            (c"hw.optional.arm.AdvSIMD", 0, 1 << 1),
            (c"hw.optional.arm.FEAT_AES", 0, 1 << 3),
            (c"hw.optional.arm.FEAT_PMULL", 0, 1 << 4),
            (c"hw.optional.arm.FEAT_SHA1", 0, 1 << 5),
            (c"hw.optional.arm.FEAT_SHA256", 0, 1 << 6),
            (c"hw.optional.armv8_crc32", 0, 1 << 7),
            (c"hw.optional.arm.FEAT_CRC32", 0, 1 << 7),
            (c"hw.optional.arm.FEAT_LSE", 0, 1 << 8),
            (c"hw.optional.arm.FEAT_FP16", 0, 3 << 9),
            (c"hw.optional.arm.FEAT_RDM", 0, 1 << 12),
            (c"hw.optional.arm.FEAT_JSCVT", 0, 1 << 13),
            (c"hw.optional.arm.FEAT_FCMA", 0, 1 << 14),
            (c"hw.optional.arm.FEAT_LRCPC", 0, 1 << 15),
            (c"hw.optional.arm.FEAT_DPB", 0, 1 << 16),
            (c"hw.optional.arm.FEAT_SHA3", 0, 1 << 17),
            (c"hw.optional.arm.FEAT_DotProd", 0, 1 << 20),
            (c"hw.optional.arm.FEAT_SHA512", 0, 1 << 21),
            (c"hw.optional.arm.FEAT_FHM", 0, 1 << 23),
            (c"hw.optional.arm.FEAT_DIT", 0, 1 << 24),
            (c"hw.optional.arm.FEAT_LSE2", 0, 1 << 25),
            (c"hw.optional.arm.FEAT_LRCPC2", 0, 1 << 26),
            (c"hw.optional.arm.FEAT_FlagM", 0, 1 << 27),
            (c"hw.optional.arm.FEAT_SSBS", 0, 1 << 28),
            (c"hw.optional.arm.FEAT_SB", 0, 1 << 29),
            (c"hw.optional.arm.FEAT_PAuth", 0, 3 << 30),
            (c"hw.optional.arm.FEAT_DPB2", 1, 1 << 0),
            (c"hw.optional.arm.FEAT_FlagM2", 1, 1 << 7),
            (c"hw.optional.arm.FEAT_FRINTTS", 1, 1 << 8),
            (c"hw.optional.arm.FEAT_I8MM", 1, 1 << 13),
            (c"hw.optional.arm.FEAT_BF16", 1, 1 << 14),
            (c"hw.optional.arm.FEAT_BTI", 1, 1 << 17),
            (c"hw.optional.arm.FEAT_MTE2", 1, 1 << 18),
            (c"hw.optional.arm.FEAT_ECV", 1, 1 << 19),
            (c"hw.optional.arm.FEAT_SME", 1, 1 << 23),
            (c"hw.optional.arm.FEAT_SME_I16I64", 1, 1 << 24),
            (c"hw.optional.arm.FEAT_SME_F64F64", 1, 1 << 25),
            (c"hw.optional.arm.FEAT_WFxT", 1, 1 << 31),
            (c"hw.optional.arm.FEAT_CSSC", 1, 1 << 34),
            (c"hw.optional.arm.FEAT_SME2", 1, 1 << 37),
            (c"hw.optional.arm.FEAT_SME2p1", 1, 1 << 38),
            (c"hw.optional.arm.FEAT_SME_B16B16", 1, 1 << 41),
            (c"hw.optional.arm.FEAT_SME_F16F16", 1, 1 << 42),
            (c"hw.optional.arm.FEAT_HBC", 1, 1 << 44),
            (c"hw.optional.arm.FEAT_SVE_B16B16", 1, 1 << 45),
        ];
        told(&names, |name| is_set(name))
    }

    #[cfg(all(target_arch = "aarch64", windows))]
    fn detect() -> Words {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn IsProcessorFeaturePresent(feature: u32) -> i32;
        }
        // The constants `PF_ARM_..._AVAILABLE`. The processors with the products of vectors (43)
        // have the rounding ones of ARMv8.1 as well, for which there is none.
        #[rustfmt::skip]
        let numbers = [
            (18, 0, 1 << 0), (19, 0, 1 << 1), (30, 0, 0xf << 3), (31, 0, 1 << 7), (34, 0, 1 << 8),
            (43, 0, 1 << 20 | 1 << 12), (44, 0, 1 << 13), (45, 0, 1 << 15), (46, 0, 1 << 22),
            (47, 1, 1 << 1), (48, 1, 1 << 36), (49, 1, 1 << 2), (50, 1, 1 << 3), (51, 1, 1 << 4),
            (54, 1, 1 << 45), (55, 1, 1 << 5), (56, 1, 1 << 6), (58, 1, 1 << 10), (59, 1, 1 << 11),
            (62, 0, 1 << 25), (64, 0, 1 << 17), (65, 0, 1 << 21), (66, 1, 1 << 13),
            (67, 0, 3 << 9), (68, 1, 1 << 14),
        ];
        told(&numbers, |&number| unsafe { IsProcessorFeaturePresent(number) != 0 })
    }

    #[cfg(all(target_arch = "aarch64", any(target_os = "macos", windows)))]
    fn told<T>(features: &[(T, usize, u64)], is_set: impl Fn(&T) -> bool) -> Words {
        let mut words = [0; 2];
        for (_, word, mask) in features.iter().filter(|(name, ..)| is_set(name)) {
            words[*word] |= mask;
        }
        words
    }

    #[cfg(all(target_arch = "aarch64", not(any(target_os = "linux", target_os = "macos", windows))))]
    fn detect() -> Words {
        [0; 2]
    }

    /// EAX, EBX, ECX, and EDX of CPUID.
    #[cfg(target_arch = "x86_64")]
    fn cpuid(leaf: u32, part: u32) -> [u32; 4] {
        let (eax, ebx, ecx, edx): (u32, u64, u32, u32);
        unsafe {
            // No operand can be in rbx.
            crate::arch::asm!("mov {ebx}, rbx", "cpuid", "xchg {ebx}, rbx", ebx = out(reg) ebx,
                inout("eax") leaf => eax, inout("ecx") part => ecx, out("edx") edx,
                options(nostack, preserves_flags));
        }
        [eax, ebx as u32, ecx, edx]
    }

    /// The parts of the state that the system saves, as XCR0 says.
    #[cfg(target_arch = "x86_64")]
    fn saved_state() -> u32 {
        let low;
        unsafe {
            crate::arch::asm!("xgetbv", in("ecx") 0, out("eax") low, out("edx") _,
                options(nomem, nostack, preserves_flags));
        }
        low
    }

    #[cfg(target_arch = "x86_64")]
    fn detect() -> Words {
        // The features that need more than the first registers, for each word.
        const AVX: Words = [1 << 12 | 1 << 26 | 1 << 28, 0, 1 << 5, 0, 0, 0x80_0017, 0x430, 0, !0, 0, 0];
        const AVX512: Words = [0, 0, 0xdc23_0000, 0x5842, 0x80_0100, 1 << 5, 1 << 19, 0, 0, 0, 1 << 31];
        const AMX: Words = [0, 0, 0, 0, 0x340_0000, 1 << 21, 1 << 8, 0, 0, 0, 0x190];
        const APX: Words = [0, 0, 0, 0, 0, 0, 1 << 21, 0, 0, 0, 0];

        let mut words = [0; 11];
        let [last, b, c, d] = cpuid(0, 0);
        if last == 0 {
            return words;
        }
        let vendor = [b, d, c].map(u32::to_le_bytes);
        let is_vendor = |name: &[u8; 12]| vendor.as_flattened() == name;
        let [.., c, d] = cpuid(1, 0);
        words[..2].copy_from_slice(&[c, d]);
        if last >= 7 {
            words[2..5].copy_from_slice(&cpuid(7, 0)[1..]);
            let [a, .., d] = cpuid(7, 1);
            words[5..7].copy_from_slice(&[a, d]);
        }
        if cpuid(0x8000_0000, 0)[0] > 0x8000_0000 {
            let is_amd = is_vendor(b"AuthenticAMD") || is_vendor(b"HygonGenuine");
            // TBM, XOP, and SSE4a are features of AMD.
            let others = if is_amd { 0 } else { 1 << 21 | 1 << 11 | 1 << 6 };
            words[7] = cpuid(0x8000_0001, 0)[2] & !others;
        }
        if last >= 0xd {
            words[8] = cpuid(0xd, 1)[0];
        }
        if words[3] >> 23 & 1 != 0 {
            words[9] = cpuid(0x19, 0)[1];
        }
        if last >= 0x1e {
            words[10] = cpuid(0x1e, 1)[0] & AMX[10];
        }
        // AVX10.2 has the masked forms of AVX-VNNI, of which it needs the others.
        let has_dots = words[5] & 0x80_0010 == 0x80_0010 && words[6] >> 4 & 1 != 0;
        if words[6] >> 19 & 1 != 0 && has_dots && cpuid(0x24, 0)[1] & 0xff >= 2 {
            words[10] |= 1 << 31;
        }

        let mut keep = |is_usable: bool, features: &Words| {
            for (word, features) in words.iter_mut().zip(features) {
                *word &= if is_usable { !0 } else { !features };
            }
        };
        let state = if c >> 26 & 3 == 3 { saved_state() } else { 0 };
        let has_avx = state & 6 == 6;
        // AVX-512 stands for FMA and F16C as well.
        let has_both = c >> 12 & c >> 29 & 1 != 0;
        keep(has_avx, &AVX);
        keep(has_avx && has_both && state & 0xe0 == 0xe0, &AVX512);
        keep(state & 0x6_0000 == 0x6_0000, &AMX);
        keep(state & 0x8_0000 != 0, &APX);
        // Some processors of Intel without AVX say that they have BMI (SKL052).
        if is_vendor(b"GenuineIntel") && words[0] >> 28 & 1 == 0 {
            words[2] &= !(1 << 3 | 1 << 8);
        }
        words
    }
}
