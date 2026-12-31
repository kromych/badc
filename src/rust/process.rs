//! The memory of the compiler's own process.

/// The memory that the process uses, in MiB; 0 where that is not known.
pub fn memory_mib() -> u64 {
    #[cfg(target_os = "macos")]
    {
        #[repr(C)]
        struct RUsageInfoV4 {
            uuid: [u8; 16],
            times: [u64; 2],
            counts: [u64; 3],
            wired_size: u64,
            resident_size: u64,
            phys_footprint: u64,
            rest: [u64; 27],
        }
        unsafe extern "C" {
            fn getpid() -> i32;
            fn proc_pid_rusage(pid: i32, flavor: i32, buffer: *mut RUsageInfoV4) -> i32;
        }
        let mut info = core::mem::MaybeUninit::<RUsageInfoV4>::zeroed();
        // SAFETY: the buffer has the layout and the size of flavor 4, and zeros are valid in it.
        let info = unsafe {
            match proc_pid_rusage(getpid(), 4, info.as_mut_ptr()) {
                0 => info.assume_init(),
                _ => return 0,
            }
        };
        info.phys_footprint >> 20
    }
    #[cfg(target_os = "linux")]
    {
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        let line = status.lines().find_map(|l| l.strip_prefix("VmRSS:"));
        let kib = line.and_then(|l| l.split_whitespace().next()?.parse::<u64>().ok());
        kib.unwrap_or(0) / 1024
    }
    #[cfg(windows)]
    {
        #[repr(C)]
        struct MemoryCounters {
            size: u32,
            page_faults: u32,
            /// The working set and the pools, each with its peak.
            others: [usize; 6],
            committed: usize,
            peak_committed: usize,
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentProcess() -> *mut core::ffi::c_void;
            fn K32GetProcessMemoryInfo(
                process: *mut core::ffi::c_void,
                counters: *mut MemoryCounters,
                size: u32,
            ) -> i32;
        }
        let size = size_of::<MemoryCounters>() as u32;
        let mut counters = core::mem::MaybeUninit::<MemoryCounters>::zeroed();
        // SAFETY: the buffer has the layout and the size that the function is told, and zeros are
        // valid in it.
        let counters = unsafe {
            match K32GetProcessMemoryInfo(GetCurrentProcess(), counters.as_mut_ptr(), size) {
                0 => return 0,
                _ => counters.assume_init(),
            }
        };
        counters.committed as u64 >> 20
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    0
}

/// Gives the memory that the allocator keeps back to the system.
pub fn trim_heap() {
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn malloc_zone_pressure_relief(zone: *mut core::ffi::c_void, goal: usize) -> usize;
        }
        // SAFETY: a null zone stands for all of them, and 0 for as much as possible.
        unsafe { malloc_zone_pressure_relief(core::ptr::null_mut(), 0) };
    }
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        unsafe extern "C" {
            fn malloc_trim(pad: usize) -> core::ffi::c_int;
        }
        // SAFETY: the function can be called at any time.
        unsafe { malloc_trim(0) };
    }
}
