//! One UTC translation time for the date and time builtins of the frontends.

/// Gregorian `(year, month, day)` of a day count from 1970-01-01
/// (Howard Hinnant's `civil_from_days`, era-based, valid for any day).
pub(crate) fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// The translation time a preprocessor starts with when its driver
/// names none: the clock, or the epoch where the build has no clock
/// (C99 6.10.8p1 lets an implementation supply a valid date when the
/// date of translation is not available).
pub(crate) fn default_translation_time() -> i64 {
    #[cfg(feature = "std")]
    if crate::badc_backend::host::STD_HAS_CLOCK {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    } else {
        0
    }
    #[cfg(not(feature = "std"))]
    {
        0
    }
}

#[cfg(feature = "c3")]
pub(crate) fn iso_date(secs: i64) -> alloc::string::String {
    let (y, m, d) = civil_from_days(secs.div_euclid(86_400));
    alloc::format!("{y:04}-{m:02}-{d:02}")
}

pub(crate) fn time_of_day(secs: i64) -> alloc::string::String {
    let tod = secs.rem_euclid(86_400);
    alloc::format!("{:02}:{:02}:{:02}", tod / 3600, (tod % 3600) / 60, tod % 60)
}
