pub mod time {
    use crate::fmt;
    use crate::iter::Sum;
    use crate::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Sub, SubAssign};

    const NANOS_PER_SEC: u32 = 1_000_000_000;

    /// The nanoseconds of a time that are less than a second.
    #[repr(transparent)]
    #[rustc_layout_scalar_valid_range_end(999_999_999)]
    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    struct Nanos(u32);

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct Duration {
        secs: u64,
        nanos: Nanos,
    }

    impl Duration {
        pub const ZERO: Duration = Duration::of(0, 0);
        pub const MAX: Duration = Duration::of(u64::MAX, NANOS_PER_SEC - 1);
        #[unstable(feature = "duration_constants")]
        pub const NANOSECOND: Duration = Duration::from_nanos(1);
        #[unstable(feature = "duration_constants")]
        pub const MICROSECOND: Duration = Duration::from_micros(1);
        #[unstable(feature = "duration_constants")]
        pub const MILLISECOND: Duration = Duration::from_millis(1);
        #[unstable(feature = "duration_constants")]
        pub const SECOND: Duration = Duration::from_secs(1);
        #[unstable(feature = "duration_constants")]
        pub const MINUTE: Duration = Duration::from_mins(1);
        #[unstable(feature = "duration_constants")]
        pub const HOUR: Duration = Duration::from_hours(1);
        #[unstable(feature = "duration_constants")]
        pub const DAY: Duration = Duration::from_days(1);
        #[unstable(feature = "duration_constants")]
        pub const WEEK: Duration = Duration::from_weeks(1);

        /// `nanos` is less than a second.
        const fn of(secs: u64, nanos: u32) -> Duration {
            Duration { secs, nanos: Nanos(nanos) }
        }
        pub const fn new(secs: u64, nanos: u32) -> Duration {
            let more = (nanos / NANOS_PER_SEC) as u64;
            let secs = secs.checked_add(more).expect("overflow in Duration::new");
            Duration::of(secs, nanos % NANOS_PER_SEC)
        }
        pub const fn from_secs(secs: u64) -> Duration {
            Duration::of(secs, 0)
        }
        pub const fn from_mins(mins: u64) -> Duration {
            Duration::from_secs(mins.checked_mul(60).expect("overflow in Duration::from_mins"))
        }
        pub const fn from_hours(hours: u64) -> Duration {
            Duration::from_secs(hours.checked_mul(60 * 60).expect("overflow in Duration::from_hours"))
        }
        #[unstable(feature = "duration_constructors")]
        pub const fn from_days(days: u64) -> Duration {
            let secs = days.checked_mul(24 * 60 * 60);
            Duration::from_secs(secs.expect("overflow in Duration::from_days"))
        }
        #[unstable(feature = "duration_constructors")]
        pub const fn from_weeks(weeks: u64) -> Duration {
            let secs = weeks.checked_mul(7 * 24 * 60 * 60);
            Duration::from_secs(secs.expect("overflow in Duration::from_weeks"))
        }
        pub const fn from_millis(millis: u64) -> Duration {
            Duration::of(millis / 1_000, (millis % 1_000) as u32 * 1_000_000)
        }
        pub const fn from_micros(micros: u64) -> Duration {
            Duration::of(micros / 1_000_000, (micros % 1_000_000) as u32 * 1_000)
        }
        pub const fn from_nanos(nanos: u64) -> Duration {
            let unit = NANOS_PER_SEC as u64;
            Duration::of(nanos / unit, (nanos % unit) as u32)
        }
        #[track_caller]
        pub const fn from_nanos_u128(nanos: u128) -> Duration {
            let unit = NANOS_PER_SEC as u128;
            if nanos / unit > u64::MAX as u128 {
                panic!("overflow in `Duration::from_nanos_u128`");
            }
            Duration::of((nanos / unit) as u64, (nanos % unit) as u32)
        }

        pub const fn is_zero(&self) -> bool {
            self.secs == 0 && self.nanos.0 == 0
        }
        pub const fn as_secs(&self) -> u64 {
            self.secs
        }
        pub const fn subsec_millis(&self) -> u32 {
            self.nanos.0 / 1_000_000
        }
        pub const fn subsec_micros(&self) -> u32 {
            self.nanos.0 / 1_000
        }
        pub const fn subsec_nanos(&self) -> u32 {
            self.nanos.0
        }
        pub const fn as_millis(&self) -> u128 {
            self.secs as u128 * 1_000 + self.subsec_millis() as u128
        }
        pub const fn as_micros(&self) -> u128 {
            self.secs as u128 * 1_000_000 + self.subsec_micros() as u128
        }
        pub const fn as_nanos(&self) -> u128 {
            self.secs as u128 * NANOS_PER_SEC as u128 + self.nanos.0 as u128
        }
        pub const fn as_secs_f64(&self) -> f64 {
            self.secs as f64 + self.nanos.0 as f64 / NANOS_PER_SEC as f64
        }
        pub const fn as_secs_f32(&self) -> f32 {
            self.secs as f32 + self.nanos.0 as f32 / NANOS_PER_SEC as f32
        }
        #[unstable(feature = "duration_millis_float")]
        pub const fn as_millis_f64(&self) -> f64 {
            self.secs as f64 * 1e3 + self.nanos.0 as f64 / 1e6
        }
        #[unstable(feature = "duration_millis_float")]
        pub const fn as_millis_f32(&self) -> f32 {
            self.secs as f32 * 1e3 + self.nanos.0 as f32 / 1e6
        }

        pub const fn checked_add(self, rhs: Duration) -> Option<Duration> {
            let nanos = self.nanos.0 + rhs.nanos.0;
            let carry = (nanos / NANOS_PER_SEC) as u64;
            let Some(secs) = self.secs.checked_add(rhs.secs) else {
                return None;
            };
            match secs.checked_add(carry) {
                Some(secs) => Some(Duration::of(secs, nanos % NANOS_PER_SEC)),
                None => None,
            }
        }
        pub const fn checked_sub(self, rhs: Duration) -> Option<Duration> {
            let (nanos, borrow) = match self.nanos.0.checked_sub(rhs.nanos.0) {
                Some(nanos) => (nanos, 0),
                None => (self.nanos.0 + NANOS_PER_SEC - rhs.nanos.0, 1),
            };
            let Some(secs) = self.secs.checked_sub(rhs.secs) else {
                return None;
            };
            match secs.checked_sub(borrow) {
                Some(secs) => Some(Duration::of(secs, nanos)),
                None => None,
            }
        }
        pub const fn checked_mul(self, rhs: u32) -> Option<Duration> {
            let nanos = self.nanos.0 as u64 * rhs as u64;
            let Some(secs) = self.secs.checked_mul(rhs as u64) else {
                return None;
            };
            match secs.checked_add(nanos / NANOS_PER_SEC as u64) {
                Some(secs) => Some(Duration::of(secs, (nanos % NANOS_PER_SEC as u64) as u32)),
                None => None,
            }
        }
        pub const fn checked_div(self, rhs: u32) -> Option<Duration> {
            if rhs == 0 {
                return None;
            }
            let rhs = rhs as u64;
            // The remaining seconds are divided together with the nanoseconds.
            let rest = self.secs % rhs * NANOS_PER_SEC as u64 + self.nanos.0 as u64;
            Some(Duration::of(self.secs / rhs, (rest / rhs) as u32))
        }
        pub const fn saturating_add(self, rhs: Duration) -> Duration {
            match self.checked_add(rhs) {
                Some(d) => d,
                None => Duration::MAX,
            }
        }
        pub const fn saturating_sub(self, rhs: Duration) -> Duration {
            match self.checked_sub(rhs) {
                Some(d) => d,
                None => Duration::ZERO,
            }
        }
        pub const fn saturating_mul(self, rhs: u32) -> Duration {
            match self.checked_mul(rhs) {
                Some(d) => d,
                None => Duration::MAX,
            }
        }
        pub const fn abs_diff(self, other: Duration) -> Duration {
            match self.checked_sub(other) {
                Some(d) => d,
                None => other.saturating_sub(self),
            }
        }

        /// The exact value of `secs` rounded to nanoseconds, a tie to the even one.
        pub const fn try_from_secs_f64(secs: f64) -> Result<Duration, TryFromFloatSecsError> {
            const MANTISSA_BITS: u32 = 52;
            if secs < 0.0 {
                return Err(TryFromFloatSecsError { kind: TryFromFloatSecsErrorKind::Negative });
            }
            // 2^64 seconds do not fit.
            if secs.is_nan() || secs >= 18446744073709551616.0 {
                let kind = TryFromFloatSecsErrorKind::OverflowOrNan;
                return Err(TryFromFloatSecsError { kind });
            }
            let bits = secs.to_bits();
            let mantissa = (bits & ((1 << MANTISSA_BITS) - 1)) | (1 << MANTISSA_BITS);
            let exponent = ((bits >> MANTISSA_BITS) & 0x7ff) as i32 - 1023 - MANTISSA_BITS as i32;
            if exponent >= 0 {
                return Ok(Duration::from_secs(mantissa << exponent));
            }
            // Below 2^-32 seconds the nearest number of nanoseconds is zero.
            if exponent < -84 {
                return Ok(Duration::ZERO);
            }
            let scaled = mantissa as u128 * NANOS_PER_SEC as u128;
            let floor = scaled >> -exponent;
            let rest = scaled - (floor << -exponent);
            let half = 1u128 << (-exponent - 1);
            let up = rest > half || (rest == half && floor & 1 == 1);
            Ok(Duration::from_nanos_u128(floor + up as u128))
        }
        pub const fn try_from_secs_f32(secs: f32) -> Result<Duration, TryFromFloatSecsError> {
            Duration::try_from_secs_f64(secs as f64)
        }
        pub const fn from_secs_f64(secs: f64) -> Duration {
            match Duration::try_from_secs_f64(secs) {
                Ok(d) => d,
                Err(e) => panic!("{}", e.description()),
            }
        }
        pub const fn from_secs_f32(secs: f32) -> Duration {
            Duration::from_secs_f64(secs as f64)
        }
        pub const fn mul_f64(self, rhs: f64) -> Duration {
            Duration::from_secs_f64(rhs * self.as_secs_f64())
        }
        pub const fn mul_f32(self, rhs: f32) -> Duration {
            self.mul_f64(rhs as f64)
        }
        pub const fn div_f64(self, rhs: f64) -> Duration {
            Duration::from_secs_f64(self.as_secs_f64() / rhs)
        }
        pub const fn div_f32(self, rhs: f32) -> Duration {
            self.div_f64(rhs as f64)
        }
        pub const fn div_duration_f64(self, rhs: Duration) -> f64 {
            let unit = NANOS_PER_SEC as f64;
            (self.secs as f64 * unit + self.nanos.0 as f64)
                / (rhs.secs as f64 * unit + rhs.nanos.0 as f64)
        }
        pub const fn div_duration_f32(self, rhs: Duration) -> f32 {
            let unit = NANOS_PER_SEC as f32;
            (self.secs as f32 * unit + self.nanos.0 as f32)
                / (rhs.secs as f32 * unit + rhs.nanos.0 as f32)
        }
        #[unstable(feature = "duration_integer_division")]
        pub const fn div_duration_floor(self, rhs: Duration) -> u128 {
            self.as_nanos() / rhs.as_nanos()
        }
        #[unstable(feature = "duration_integer_division")]
        pub const fn div_duration_ceil(self, rhs: Duration) -> u128 {
            self.as_nanos().div_ceil(rhs.as_nanos())
        }
    }

    const impl Default for Duration {
        fn default() -> Duration {
            Duration::ZERO
        }
    }

    impl fmt::Debug for Duration {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let nanos = self.nanos.0;
            // The whole units, the nanoseconds that are left, and the digits that they have.
            let (whole, rest, digits, unit) = match nanos {
                _ if self.secs > 0 => (self.secs, nanos, 9, "s"),
                1_000_000.. => ((nanos / 1_000_000).into(), nanos % 1_000_000, 6, "ms"),
                1_000.. => ((nanos / 1_000).into(), nanos % 1_000, 3, "\u{b5}s"),
                _ => (nanos.into(), 0, 0, "ns"),
            };
            let mut shown = u128::from(whole) * 10u128.pow(digits) + u128::from(rest);
            let mut places = digits;
            match f.precision() {
                Some(p) if p < digits as usize => {
                    // The nearest number with these digits, a tie to the even one.
                    let step = 10u128.pow(digits - p as u32);
                    let (floor, left) = (shown / step, shown % step);
                    let up = left * 2 > step || left * 2 == step && floor % 2 == 1;
                    (shown, places) = (floor + u128::from(up), p as u32);
                }
                Some(_) => {}
                None => {
                    while places > 0 && shown % 10 == 0 {
                        (shown, places) = (shown / 10, places - 1);
                    }
                }
            }
            let (whole, rest) = (shown / 10u128.pow(places), shown % 10u128.pow(places));
            // Zeros follow if the precision asks for more digits than there are.
            let width = f.precision().unwrap_or(places as usize);
            let sign = if f.sign_plus() { "+" } else { "" };
            let write = |f: &mut fmt::Formatter<'_>| {
                write!(f, "{sign}{whole}")?;
                if width > 0 {
                    let zeros = width - places as usize;
                    match places {
                        0 => f.write_str(".")?,
                        _ => write!(f, ".{rest:0places$}", places = places as usize)?,
                    }
                    write!(f, "{:0<zeros$}", "")?;
                }
                f.write_str(unit)
            };
            let fraction = if width > 0 { width + 1 } else { 0 };
            let len = sign.len() + whole.checked_ilog10().unwrap_or(0) as usize + 1 + fraction;
            let missing = f.width().unwrap_or(0).saturating_sub(len + unit.chars().count());
            f.__padded(missing, fmt::Alignment::Left, write)
        }
    }

    const impl Add for Duration {
        type Output = Duration;
        fn add(self, rhs: Duration) -> Duration {
            self.checked_add(rhs).expect("overflow when adding durations")
        }
    }
    const impl AddAssign for Duration {
        fn add_assign(&mut self, rhs: Duration) {
            *self = *self + rhs;
        }
    }
    const impl Sub for Duration {
        type Output = Duration;
        fn sub(self, rhs: Duration) -> Duration {
            self.checked_sub(rhs).expect("overflow when subtracting durations")
        }
    }
    const impl SubAssign for Duration {
        fn sub_assign(&mut self, rhs: Duration) {
            *self = *self - rhs;
        }
    }
    const impl Mul<u32> for Duration {
        type Output = Duration;
        fn mul(self, rhs: u32) -> Duration {
            self.checked_mul(rhs).expect("overflow when multiplying duration by scalar")
        }
    }
    const impl Mul<Duration> for u32 {
        type Output = Duration;
        fn mul(self, rhs: Duration) -> Duration {
            rhs * self
        }
    }
    const impl MulAssign<u32> for Duration {
        fn mul_assign(&mut self, rhs: u32) {
            *self = *self * rhs;
        }
    }
    const impl Div<u32> for Duration {
        type Output = Duration;
        #[track_caller]
        fn div(self, rhs: u32) -> Duration {
            self.checked_div(rhs).expect("divide by zero error when dividing duration by scalar")
        }
    }
    const impl DivAssign<u32> for Duration {
        #[track_caller]
        fn div_assign(&mut self, rhs: u32) {
            *self = *self / rhs;
        }
    }
    impl Sum for Duration {
        fn sum<I: Iterator<Item = Duration>>(iter: I) -> Duration {
            iter.fold(Duration::ZERO, |sum, d| {
                sum.checked_add(d).expect("overflow in iter::sum over durations")
            })
        }
    }
    impl<'a> Sum<&'a Duration> for Duration {
        fn sum<I: Iterator<Item = &'a Duration>>(iter: I) -> Duration {
            iter.copied().sum()
        }
    }

    #[derive(Clone, PartialEq, Eq, Debug)]
    enum TryFromFloatSecsErrorKind {
        Negative,
        OverflowOrNan,
    }

    #[derive(Clone, PartialEq, Eq, Debug)]
    pub struct TryFromFloatSecsError {
        kind: TryFromFloatSecsErrorKind,
    }

    impl TryFromFloatSecsError {
        const fn description(&self) -> &'static str {
            match self.kind {
                TryFromFloatSecsErrorKind::Negative => {
                    "cannot convert float seconds to Duration: value is negative"
                }
                TryFromFloatSecsErrorKind::OverflowOrNan => {
                    "cannot convert float seconds to Duration: value is either too big or NaN"
                }
            }
        }
    }
    impl fmt::Display for TryFromFloatSecsError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.pad(self.description())
        }
    }
    impl crate::error::Error for TryFromFloatSecsError {}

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
            nanos: i64,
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
                Ok(Duration::of(self.secs.wrapping_sub(other.secs) as u64 - borrow, nanos))
            }
            pub fn after(self, d: Duration) -> Option<Point> {
                let nanos = self.nanos.0 + d.nanos.0;
                let secs = self.secs.checked_add_unsigned(d.secs)?;
                let secs = secs.checked_add((nanos / NANOS_PER_SEC).into())?;
                Some(Point { secs, nanos: Nanos(nanos % NANOS_PER_SEC) })
            }
            pub fn before(self, d: Duration) -> Option<Point> {
                let secs = self.secs.checked_sub_unsigned(d.secs)?;
                match self.nanos.0.checked_sub(d.nanos.0) {
                    Some(nanos) => Some(Point { secs, nanos: Nanos(nanos) }),
                    None => {
                        let nanos = Nanos(self.nanos.0 + NANOS_PER_SEC - d.nanos.0);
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
            let whole = d.secs.checked_mul(PER_SEC)?;
            i64::try_from(whole.checked_add(u64::from(d.nanos.0 / 100))?).ok()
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
                let d = Duration::of(apart / PER_SEC, (apart % PER_SEC) as u32 * 100);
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
