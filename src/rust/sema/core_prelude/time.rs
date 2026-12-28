pub mod time {
    use crate::fmt;
    use crate::iter::Sum;
    use crate::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Sub, SubAssign};

    pub(crate) const NANOS_PER_SEC: u32 = 1_000_000_000;

    /// The nanoseconds of a time that are less than a second.
    #[repr(transparent)]
    #[rustc_layout_scalar_valid_range_end(999_999_999)]
    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub(crate) struct Nanos(pub(crate) u32);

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
        pub fn try_from_secs_f64(secs: f64) -> Result<Duration, TryFromFloatSecsError> {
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
        pub fn try_from_secs_f32(secs: f32) -> Result<Duration, TryFromFloatSecsError> {
            Duration::try_from_secs_f64(secs as f64)
        }
        pub fn from_secs_f64(secs: f64) -> Duration {
            match Duration::try_from_secs_f64(secs) {
                Ok(d) => d,
                Err(e) => panic!("{}", e.description()),
            }
        }
        pub fn from_secs_f32(secs: f32) -> Duration {
            Duration::from_secs_f64(secs as f64)
        }
        pub fn mul_f64(self, rhs: f64) -> Duration {
            Duration::from_secs_f64(rhs * self.as_secs_f64())
        }
        pub fn mul_f32(self, rhs: f32) -> Duration {
            self.mul_f64(rhs as f64)
        }
        pub fn div_f64(self, rhs: f64) -> Duration {
            Duration::from_secs_f64(self.as_secs_f64() / rhs)
        }
        pub fn div_f32(self, rhs: f32) -> Duration {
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

    #[cfg(any(unix, windows))]
    pub use crate::__clocks::{Instant, SystemTime, SystemTimeError, UNIX_EPOCH};
    #[cfg(windows)]
    pub(crate) use crate::__clocks::__milliseconds;
}
