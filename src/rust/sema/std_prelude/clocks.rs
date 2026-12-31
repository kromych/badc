/// The clocks of the system.
mod __clocks {
    use crate::fmt;
    use crate::ops::{Add, AddAssign, Sub, SubAssign};
    use crate::time::{Duration, NANOS_PER_SEC, Nanos};

    /// Points of the clocks: seconds and nanoseconds that count forward from them.
    #[cfg(not(windows))]
    mod clock {
        use super::*;

        #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct Point {
            secs: i64,
            nanos: Nanos,
        }

        #[repr(C)]
        struct Timespec {
            secs: i64,
            nanos: crate::ffi::c_long,
        }

        unsafe extern "C" {
            fn clock_gettime(clock: i32, time: *mut Timespec) -> i32;
        }

        impl Point {
            pub const EPOCH: Point = Point { secs: 0, nanos: Nanos(0) };
            pub const MIN: Point = Point { secs: i64::MIN, nanos: Nanos(0) };
            pub const MAX: Point = Point { secs: i64::MAX, nanos: Nanos(NANOS_PER_SEC - 1) };

            fn of_clock(clock: i32) -> Point {
                let mut time = Timespec { secs: 0, nanos: 0 };
                let failed = unsafe { clock_gettime(clock, &mut time) };
                assert_eq!(failed, 0, "the clock cannot be read");
                Point { secs: time.secs, nanos: Nanos(time.nanos as u32) }
            }
            /// The clock that goes on without steps while the system runs.
            pub fn instant() -> Point {
                const CLOCK_UPTIME_RAW: i32 = 8;
                const CLOCK_MONOTONIC: i32 = 1;
                let is_mac = cfg!(target_os = "macos");
                Point::of_clock(if is_mac { CLOCK_UPTIME_RAW } else { CLOCK_MONOTONIC })
            }
            pub fn system_time() -> Point {
                const CLOCK_REALTIME: i32 = 0;
                Point::of_clock(CLOCK_REALTIME)
            }
            /// The time since `other`, or as an error the time until then.
            pub fn since(self, other: Point) -> Result<Duration, Duration> {
                if self < other {
                    return other.since(self).map_or_else(Ok, Err);
                }
                let (nanos, borrow) = match self.nanos.0.checked_sub(other.nanos.0) {
                    Some(nanos) => (nanos, 0),
                    None => (self.nanos.0 + NANOS_PER_SEC - other.nanos.0, 1),
                };
                Ok(Duration::new(self.secs.wrapping_sub(other.secs) as u64 - borrow, nanos))
            }
            pub fn after(self, d: Duration) -> Option<Point> {
                let nanos = self.nanos.0 + d.subsec_nanos();
                let secs = self.secs.checked_add_unsigned(d.as_secs())?;
                let secs = secs.checked_add((nanos / NANOS_PER_SEC).into())?;
                Some(Point { secs, nanos: Nanos(nanos % NANOS_PER_SEC) })
            }
            pub fn before(self, d: Duration) -> Option<Point> {
                let secs = self.secs.checked_sub_unsigned(d.as_secs())?;
                match self.nanos.0.checked_sub(d.subsec_nanos()) {
                    Some(nanos) => Some(Point { secs, nanos: Nanos(nanos) }),
                    None => {
                        let nanos = Nanos(self.nanos.0 + NANOS_PER_SEC - d.subsec_nanos());
                        Some(Point { secs: secs.checked_sub(1)?, nanos })
                    }
                }
            }
            pub fn show(self, name: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let mut shown = f.debug_struct(name);
                shown.field("tv_sec", &self.secs).field("tv_nsec", &self.nanos.0).finish()
            }
        }

        pub type Instant = Point;
        pub type SystemTime = Point;
        pub const UNIX_EPOCH: SystemTime = Point::EPOCH;
    }

    #[cfg(windows)]
    mod clock {
        use super::*;

        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn QueryPerformanceCounter(count: *mut i64) -> i32;
            fn QueryPerformanceFrequency(frequency: *mut i64) -> i32;
            fn GetSystemTimePreciseAsFileTime(time: *mut i64);
        }

        #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct Instant(Duration);

        fn frequency() -> u64 {
            let mut frequency = 0;
            let read = unsafe { QueryPerformanceFrequency(&mut frequency) };
            assert_ne!(read, 0, "the clock cannot be read");
            frequency as u64
        }

        impl Instant {
            pub fn instant() -> Instant {
                let mut count = 0;
                let read = unsafe { QueryPerformanceCounter(&mut count) };
                assert_ne!(read, 0, "the clock cannot be read");
                let nanos = count as u128 * u128::from(NANOS_PER_SEC) / u128::from(frequency());
                // The offset leaves room for times before the start of the system.
                Instant(Duration::from_nanos(nanos as u64 + u64::MAX / 4))
            }
            pub fn since(self, other: Instant) -> Result<Duration, Duration> {
                let Some(d) = self.0.checked_sub(other.0) else {
                    let behind = other.0 - self.0;
                    // The counters of processors can differ by one step.
                    let step = Duration::from_nanos(u64::from(NANOS_PER_SEC) / frequency());
                    return if behind <= step { Ok(Duration::ZERO) } else { Err(behind) };
                };
                Ok(d)
            }
            pub fn after(self, d: Duration) -> Option<Instant> {
                self.0.checked_add(d).map(Instant)
            }
            pub fn before(self, d: Duration) -> Option<Instant> {
                self.0.checked_sub(d).map(Instant)
            }
            pub fn show(self, name: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_struct(name).field("t", &self.0).finish()
            }
        }

        /// Intervals of 100 nanoseconds since the start of 1601.
        #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct SystemTime(i64);

        const PER_SEC: u64 = 10_000_000;
        pub const UNIX_EPOCH: SystemTime = SystemTime(11_644_473_600 * PER_SEC as i64);

        fn intervals(d: Duration) -> Option<i64> {
            let whole = d.as_secs().checked_mul(PER_SEC)?;
            i64::try_from(whole.checked_add(u64::from(d.subsec_nanos() / 100))?).ok()
        }

        impl SystemTime {
            pub const MIN: SystemTime = SystemTime(0);
            pub const MAX: SystemTime = SystemTime(i64::MAX);

            pub fn system_time() -> SystemTime {
                let mut time = 0;
                unsafe { GetSystemTimePreciseAsFileTime(&mut time) };
                SystemTime(time)
            }
            pub fn since(self, other: SystemTime) -> Result<Duration, Duration> {
                let apart = self.0.abs_diff(other.0);
                let d = Duration::new(apart / PER_SEC, (apart % PER_SEC) as u32 * 100);
                if self >= other { Ok(d) } else { Err(d) }
            }
            pub fn after(self, d: Duration) -> Option<SystemTime> {
                self.0.checked_add(intervals(d)?).map(SystemTime)
            }
            pub fn before(self, d: Duration) -> Option<SystemTime> {
                self.0.checked_sub(intervals(d)?).filter(|n| *n >= 0).map(SystemTime)
            }
            pub fn show(self, name: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_struct(name).field("intervals", &self.0).finish()
            }
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct Instant(clock::Instant);

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct SystemTime(clock::SystemTime);

    macro_rules! points {
        ($($Point:ident $what:literal;)*) => { $(
            impl $Point {
                pub fn checked_add(&self, duration: Duration) -> Option<$Point> {
                    self.0.after(duration).map($Point)
                }
                pub fn checked_sub(&self, duration: Duration) -> Option<$Point> {
                    self.0.before(duration).map($Point)
                }
            }
            impl Add<Duration> for $Point {
                type Output = $Point;
                #[track_caller]
                fn add(self, other: Duration) -> $Point {
                    self.checked_add(other)
                        .expect(concat!("overflow when adding duration to ", $what))
                }
            }
            impl AddAssign<Duration> for $Point {
                fn add_assign(&mut self, other: Duration) {
                    *self = *self + other;
                }
            }
            impl Sub<Duration> for $Point {
                type Output = $Point;
                #[track_caller]
                fn sub(self, other: Duration) -> $Point {
                    self.checked_sub(other)
                        .expect(concat!("overflow when subtracting duration from ", $what))
                }
            }
            impl SubAssign<Duration> for $Point {
                fn sub_assign(&mut self, other: Duration) {
                    *self = *self - other;
                }
            }
            impl fmt::Debug for $Point {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    self.0.show(stringify!($Point), f)
                }
            }
        )* };
    }
    points! {
        Instant "instant";
        SystemTime "`SystemTime`";
    }

    impl Instant {
        pub fn now() -> Instant {
            Instant(clock::Instant::instant())
        }
        pub fn duration_since(&self, earlier: Instant) -> Duration {
            self.saturating_duration_since(earlier)
        }
        pub fn checked_duration_since(&self, earlier: Instant) -> Option<Duration> {
            self.0.since(earlier.0).ok()
        }
        pub fn saturating_duration_since(&self, earlier: Instant) -> Duration {
            self.checked_duration_since(earlier).unwrap_or_default()
        }
        pub fn elapsed(&self) -> Duration {
            Instant::now() - *self
        }
        /// The time since the start of the clock, as the system counts it.
        #[cfg(not(windows))]
        pub(crate) fn __since_origin(self) -> Duration {
            self.0.since(clock::Point::EPOCH).unwrap_or_default()
        }
    }
    impl Sub<Instant> for Instant {
        type Output = Duration;
        #[track_caller]
        fn sub(self, other: Instant) -> Duration {
            self.duration_since(other)
        }
    }

    pub const UNIX_EPOCH: SystemTime = SystemTime(clock::UNIX_EPOCH);

    impl SystemTime {
        pub const UNIX_EPOCH: SystemTime = UNIX_EPOCH;
        #[unstable(feature = "time_systemtime_limits")]
        pub const MAX: SystemTime = SystemTime(clock::SystemTime::MAX);
        #[unstable(feature = "time_systemtime_limits")]
        pub const MIN: SystemTime = SystemTime(clock::SystemTime::MIN);

        pub fn now() -> SystemTime {
            SystemTime(clock::SystemTime::system_time())
        }
        pub fn duration_since(&self, earlier: SystemTime) -> Result<Duration, SystemTimeError> {
            self.0.since(earlier.0).map_err(SystemTimeError)
        }
        pub fn elapsed(&self) -> Result<Duration, SystemTimeError> {
            SystemTime::now().duration_since(*self)
        }
        #[unstable(feature = "time_saturating_systemtime")]
        pub fn saturating_add(&self, duration: Duration) -> SystemTime {
            self.checked_add(duration).unwrap_or(SystemTime::MAX)
        }
        #[unstable(feature = "time_saturating_systemtime")]
        pub fn saturating_sub(&self, duration: Duration) -> SystemTime {
            self.checked_sub(duration).unwrap_or(SystemTime::MIN)
        }
        #[unstable(feature = "time_saturating_systemtime")]
        pub fn saturating_duration_since(&self, earlier: SystemTime) -> Duration {
            self.duration_since(earlier).unwrap_or_default()
        }
    }

    #[derive(Clone, Debug)]
    pub struct SystemTimeError(Duration);

    impl SystemTimeError {
        pub fn duration(&self) -> Duration {
            self.0
        }
    }
    impl fmt::Display for SystemTimeError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("second time provided was later than self")
        }
    }
    impl crate::error::Error for SystemTimeError {}

    /// The time in the unit of the waits of Windows, rounded up. The largest number is a wait
    /// without an end.
    #[cfg(windows)]
    pub(crate) fn __milliseconds(time: Duration) -> u32 {
        time.as_nanos().div_ceil(1_000_000).try_into().unwrap_or(u32::MAX)
    }
}
