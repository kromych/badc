// Random bytes from the operating system.
mod __random {
    use crate::cell::Cell;
    use crate::fmt;
    use crate::hash::{BuildHasher, DefaultHasher};

    #[derive(Clone)]
    pub struct RandomState {
        keys: (u64, u64),
    }

    impl RandomState {
        /// The first state of a thread has random keys, each further one those of the last plus 1.
        pub fn new() -> RandomState {
            #[thread_local]
            static KEYS: Cell<Option<(u64, u64)>> = Cell::new(None);
            let keys = match KEYS.get() {
                Some((key0, key1)) => (key0.wrapping_add(1), key1),
                None => keys(),
            };
            KEYS.set(Some(keys));
            RandomState { keys }
        }
    }

    impl Default for RandomState {
        fn default() -> RandomState {
            RandomState::new()
        }
    }

    impl BuildHasher for RandomState {
        type Hasher = DefaultHasher;
        #[inline]
        fn build_hasher(&self) -> DefaultHasher {
            DefaultHasher::__with_keys(self.keys.0, self.keys.1)
        }
    }

    impl fmt::Debug for RandomState {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("RandomState").finish_non_exhaustive()
        }
    }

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

    #[cfg(target_os = "wasi")]
    fn fill(keys: &mut [u64; 2]) {
        #[link(wasm_import_module = "wasi_snapshot_preview1")]
        unsafe extern "C" {
            /// The addresses of WASI have 32 bits, also on `wasm64`.
            fn random_get(bytes: u32, count: u32) -> i32;
        }
        let status = unsafe { random_get(keys.as_mut_ptr().addr() as u32, 16) };
        assert_eq!(status, 0, "failed to generate random data");
    }
}
