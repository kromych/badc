// Random bytes from the operating system.
#[cfg(badc_next)]
mod __random {
    /// The keys of the first `RandomState` of a thread.
    pub fn keys() -> (u64, u64) {
        let mut keys = [0u64; 2];
        fill(&mut keys);
        (keys[0], keys[1])
    }

    #[cfg(target_os = "macos")]
    fn fill(keys: &mut [u64; 2]) {
        unsafe extern "C" {
            fn CCRandomGenerateBytes(bytes: *mut u8, count: usize) -> i32;
        }
        let status = unsafe { CCRandomGenerateBytes(keys.as_mut_ptr().cast(), 16) };
        assert_eq!(status, 0, "failed to generate random data");
    }

    #[cfg(target_os = "linux")]
    fn fill(keys: &mut [u64; 2]) {
        use crate::io::Read;
        unsafe extern "C" {
            fn syscall(number: i64, ...) -> i64;
        }
        const GETRANDOM: i64 = if cfg!(target_arch = "x86_64") { 318 } else { 278 };
        const GRND_NONBLOCK: u32 = 1;
        const GRND_INSECURE: u32 = 4;
        let bytes = keys.as_mut_ptr().cast::<u8>();
        // Neither call waits for the random pool to be ready. Old kernels lack the first flag.
        for flags in [GRND_INSECURE, GRND_NONBLOCK] {
            if unsafe { syscall(GETRANDOM, bytes, 16usize, flags) } == 16 {
                return;
            }
        }
        let bytes = unsafe { crate::slice::from_raw_parts_mut(bytes, 16) };
        crate::fs::File::open("/dev/urandom")
            .and_then(|mut device| device.read_exact(bytes))
            .expect("failed to generate random data");
    }

    #[cfg(windows)]
    fn fill(keys: &mut [u64; 2]) {
        #[link(name = "bcrypt")]
        unsafe extern "system" {
            fn BCryptGenRandom(algorithm: usize, bytes: *mut u8, count: u32, flags: u32) -> i32;
        }
        const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 2;
        let bytes = keys.as_mut_ptr().cast();
        let status = unsafe { BCryptGenRandom(0, bytes, 16, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
        assert_eq!(status, 0, "failed to generate random data");
    }

    /// There is no source of randomness but the addresses of objects.
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    fn fill(keys: &mut [u64; 2]) {
        let local = 0u8;
        *keys = [&raw const local as u64, fill as fn(&mut [u64; 2]) as usize as u64];
    }
}
