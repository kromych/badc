/// Waiting until another thread changes a word.
pub(crate) mod __futex {
    use crate::sync::atomic::AtomicU32;
    use crate::time::Duration;

    /// Waits for `wake` or `wake_all` if the word has the value `expected`. The wait can end
    /// early. Returns `false` if it ended because the time is up.
    pub fn wait(word: &AtomicU32, expected: u32, timeout: Option<Duration>) -> bool {
        system::wait(word, expected, timeout)
    }

    /// Wakes one of the threads that wait for the word. Returns `false` if there is none, and
    /// where the system does not tell.
    pub fn wake(word: &AtomicU32) -> bool {
        system::wake(word)
    }

    pub fn wake_all(word: &AtomicU32) {
        system::wake_all(word);
    }

    #[cfg(target_os = "linux")]
    mod system {
        use crate::io::__errno;
        use crate::ptr;
        use crate::sync::atomic::{AtomicU32, Ordering};
        use crate::time::{Duration, Instant};

        #[repr(C)]
        struct Timespec {
            tv_sec: i64,
            tv_nsec: i64,
        }

        unsafe extern "C" {
            fn syscall(number: isize, ...) -> isize;
        }
        const FUTEX: isize = if cfg!(target_arch = "x86_64") { 202 } else { 98 };
        const PRIVATE: i32 = 128;
        const WAKE: i32 = 1 | PRIVATE;
        const WAIT_BITSET: i32 = 9 | PRIVATE;
        const ANY: u32 = u32::MAX;
        const EINTR: i32 = 4;
        const ETIMEDOUT: i32 = 110;

        pub fn wait(word: &AtomicU32, expected: u32, timeout: Option<Duration>) -> bool {
            // The end of the wait on the monotonic clock. Without one it can last forever.
            let end = timeout.and_then(|t| Instant::now().checked_add(t)).and_then(|t| {
                let t = t.__since_origin();
                let tv_sec = i64::try_from(t.as_secs()).ok()?;
                Some(Timespec { tv_sec, tv_nsec: t.subsec_nanos().into() })
            });
            let end = end.as_ref().map_or(ptr::null(), ptr::from_ref);
            loop {
                if word.load(Ordering::Relaxed) != expected {
                    return true;
                }
                let unused = ptr::null::<u32>();
                let failed = unsafe {
                    syscall(FUTEX, word.as_ptr(), WAIT_BITSET, expected, end, unused, ANY) < 0
                };
                match unsafe { *__errno() } {
                    ETIMEDOUT if failed => return false,
                    EINTR if failed => {}
                    _ => return true,
                }
            }
        }

        fn wake_some(word: &AtomicU32, count: i32) -> isize {
            unsafe { syscall(FUTEX, word.as_ptr(), WAKE, count) }
        }
        pub fn wake(word: &AtomicU32) -> bool {
            wake_some(word, 1) > 0
        }
        pub fn wake_all(word: &AtomicU32) {
            wake_some(word, i32::MAX);
        }
    }

    #[cfg(windows)]
    mod system {
        use crate::sync::atomic::AtomicU32;
        use crate::time::{Duration, __milliseconds};

        #[link(name = "api-ms-win-core-synch-l1-2-0")]
        unsafe extern "system" {
            fn WaitOnAddress(
                address: *const u32,
                compare: *const u32,
                size: usize,
                milliseconds: u32,
            ) -> i32;
            fn WakeByAddressSingle(address: *const u32);
            fn WakeByAddressAll(address: *const u32);
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetLastError() -> u32;
        }
        const INFINITE: u32 = u32::MAX;
        const ERROR_TIMEOUT: u32 = 1460;

        pub fn wait(word: &AtomicU32, expected: u32, timeout: Option<Duration>) -> bool {
            let time = timeout.map_or(INFINITE, __milliseconds);
            unsafe {
                WaitOnAddress(word.as_ptr(), &expected, size_of::<u32>(), time) != 0
                    || GetLastError() != ERROR_TIMEOUT
            }
        }
        pub fn wake(word: &AtomicU32) -> bool {
            unsafe { WakeByAddressSingle(word.as_ptr()) };
            false
        }
        pub fn wake_all(word: &AtomicU32) {
            unsafe { WakeByAddressAll(word.as_ptr()) };
        }
    }

    /// WASI has one thread, so nothing changes a word during a wait.
    #[cfg(target_os = "wasi")]
    mod system {
        use crate::sync::atomic::{AtomicU32, Ordering};
        use crate::time::Duration;

        pub fn wait(word: &AtomicU32, expected: u32, timeout: Option<Duration>) -> bool {
            if word.load(Ordering::Relaxed) != expected {
                return true;
            }
            crate::thread::sleep(timeout.expect("deadlock: the only thread waits for another one"));
            false
        }
        pub fn wake(_: &AtomicU32) -> bool {
            false
        }
        pub fn wake_all(_: &AtomicU32) {}
    }

    /// The calls for this are not public in all versions of the system. A table of the threads
    /// that wait, with locks and conditions of POSIX, takes their place.
    #[cfg(target_os = "macos")]
    mod system {
        use crate::cell::{Cell, UnsafeCell};
        use crate::ptr;
        use crate::sync::atomic::{AtomicU32, Ordering};
        use crate::time::Duration;

        #[repr(C)]
        struct Mutex {
            signature: usize,
            data: [usize; 7],
        }
        #[repr(C)]
        struct Condition {
            signature: usize,
            data: [usize; 5],
        }
        #[repr(C)]
        struct Timespec {
            tv_sec: i64,
            tv_nsec: i64,
        }

        unsafe extern "C" {
            fn pthread_mutex_lock(mutex: *mut Mutex) -> i32;
            fn pthread_mutex_unlock(mutex: *mut Mutex) -> i32;
            fn pthread_cond_wait(condition: *mut Condition, mutex: *mut Mutex) -> i32;
            fn pthread_cond_timedwait_relative_np(
                condition: *mut Condition,
                mutex: *mut Mutex,
                time: *const Timespec,
            ) -> i32;
            fn pthread_cond_signal(condition: *mut Condition) -> i32;
            fn pthread_cond_destroy(condition: *mut Condition) -> i32;
        }
        const ETIMEDOUT: i32 = 60;

        /// A thread that waits. It is in the variables of the thread.
        struct Waiter {
            word: *const AtomicU32,
            condition: Condition,
            is_woken: bool,
            next: *mut Waiter,
        }

        /// The threads that wait for the words of one part of the table, the oldest first.
        struct Queue {
            mutex: UnsafeCell<Mutex>,
            first: Cell<*mut Waiter>,
        }

        // The mutex guards `first` and what it leads to.
        unsafe impl Sync for Queue {}

        impl Queue {
            const fn new() -> Self {
                let mutex = Mutex { signature: 0x32AA_ABA7, data: [0; 7] };
                Self { mutex: UnsafeCell::new(mutex), first: Cell::new(ptr::null_mut()) }
            }

            fn of(word: &AtomicU32) -> &'static Self {
                static QUEUES: [Queue; 64] = [const { Queue::new() }; 64];
                let hash = ptr::from_ref(word).addr().wrapping_mul(0x9E37_79B9_7F4A_7C15);
                &QUEUES[hash >> 58]
            }

            fn with<R>(&self, f: impl FnOnce(&Self) -> R) -> R {
                unsafe { pthread_mutex_lock(self.mutex.get()) };
                let result = f(self);
                unsafe { pthread_mutex_unlock(self.mutex.get()) };
                result
            }

            /// Takes the first waiter that `is_wanted` holds for out of the queue.
            unsafe fn take(&self, is_wanted: impl Fn(*mut Waiter) -> bool) -> Option<*mut Waiter> {
                let mut link = self.first.as_ptr();
                unsafe {
                    while !(*link).is_null() {
                        let waiter = *link;
                        if is_wanted(waiter) {
                            *link = (*waiter).next;
                            return Some(waiter);
                        }
                        link = &raw mut (*waiter).next;
                    }
                }
                None
            }

            unsafe fn append(&self, waiter: *mut Waiter) {
                let mut link = self.first.as_ptr();
                unsafe {
                    while !(*link).is_null() {
                        link = &raw mut (**link).next;
                    }
                    *link = waiter;
                }
            }

            /// Wakes the oldest thread that waits for `word`. The thread cannot go on, and end the
            /// life of the waiter, before the mutex is free.
            fn wake_one(&self, word: &AtomicU32) -> bool {
                unsafe {
                    let Some(waiter) = self.take(|w| (*w).word == ptr::from_ref(word)) else {
                        return false;
                    };
                    (*waiter).is_woken = true;
                    pthread_cond_signal(&raw mut (*waiter).condition);
                }
                true
            }
        }

        pub fn wait(word: &AtomicU32, expected: u32, timeout: Option<Duration>) -> bool {
            let time = timeout.map(|t| Timespec {
                tv_sec: t.as_secs().try_into().unwrap_or(i64::MAX),
                tv_nsec: t.subsec_nanos().into(),
            });
            Queue::of(word).with(|queue| {
                // A thread that changes the word before it wakes others must take the mutex, too.
                if word.load(Ordering::Relaxed) != expected {
                    return true;
                }
                let mut waiter = Waiter {
                    word,
                    condition: Condition { signature: 0x3CB0_B1BB, data: [0; 5] },
                    is_woken: false,
                    next: ptr::null_mut(),
                };
                let waiter = &raw mut waiter;
                unsafe {
                    queue.append(waiter);
                    let (condition, mutex) = (&raw mut (*waiter).condition, queue.mutex.get());
                    let result = match &time {
                        Some(time) => pthread_cond_timedwait_relative_np(condition, mutex, time),
                        None => pthread_cond_wait(condition, mutex),
                    };
                    let is_woken = (*waiter).is_woken;
                    if !is_woken {
                        queue.take(|w| w == waiter);
                    }
                    pthread_cond_destroy(condition);
                    is_woken || result != ETIMEDOUT
                }
            })
        }
        pub fn wake(word: &AtomicU32) -> bool {
            Queue::of(word).with(|queue| queue.wake_one(word))
        }
        pub fn wake_all(word: &AtomicU32) {
            Queue::of(word).with(|queue| while queue.wake_one(word) {});
        }
    }
}
