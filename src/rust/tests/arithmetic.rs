//! Integer overflow, operator evaluation order, and the numeric library functions.

use super::*;

#[test]
fn integer_overflow_panics_with_debug_assertions() {
    run_rust_jit(
        r#"
use std::hint::black_box;
use std::panic::{AssertUnwindSafe, catch_unwind};

fn panics<T>(f: impl FnOnce() -> T) -> bool {
    catch_unwind(AssertUnwindSafe(f)).is_err()
}

macro_rules! limits {
    ($($t:ident)*) => {$(
        let (min, max, one) = (black_box($t::MIN), black_box($t::MAX), black_box(1 as $t));
        assert!(panics(|| max + one));
        assert!(panics(|| min - one));
        assert!(panics(|| max * 2));
        assert!(panics(|| { let mut v = max; v += one; v }));
        assert!(panics(|| { let mut v = min; v -= one; v }));
        assert!(panics(|| one << black_box($t::BITS)));
        assert!(panics(|| one >> black_box($t::BITS)));
        assert!(panics(|| one << black_box(-1i32)));
        assert!(panics(|| one / black_box(0 as $t)));
        assert!(panics(|| one % black_box(0 as $t)));
        assert!(panics(|| max.pow(2)));
        assert!(panics(|| max.strict_add(one)));
        assert!(panics(|| min.strict_sub(one)));
        assert!(panics(|| max.strict_mul(2)));
        assert!(panics(|| one.strict_shl($t::BITS)));
        assert!(panics(|| [max, one].iter().sum::<$t>()));
        assert!(panics(|| [max, 2].into_iter().product::<$t>()));
        assert_eq!(max - one + one, max);
        assert_eq!(min + one - one, min);
        assert_eq!((max / 2) * 2, max - 1);
        assert_eq!(max.wrapping_add(one), min);
        assert_eq!(max.strict_sub(one), max - 1);
        assert_eq!((one << ($t::BITS - 2)) >> ($t::BITS - 2), 1);
    )*};
}

macro_rules! signed_limits {
    ($($t:ident)*) => {$(
        let (min, minus_one) = (black_box($t::MIN), black_box(-1 as $t));
        assert!(panics(|| -min));
        assert!(panics(|| min.abs()));
        assert!(panics(|| min / minus_one));
        assert!(panics(|| min % minus_one));
        assert!(panics(|| min * minus_one));
        assert!(panics(|| min.strict_neg()));
        assert_eq!(min.wrapping_div(minus_one), min);
        assert_eq!(min.checked_rem(minus_one), None);
        assert_eq!((min + 1) * minus_one, $t::MAX);
        assert_eq!((min / 2) * 2, min);
    )*};
}

fn add<T: std::ops::Add<Output = T>>(a: T, b: T) -> T {
    a + b
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    limits!(i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize);
    signed_limits!(i8 i16 i32 i64 i128 isize);
    assert!(panics(|| add(black_box(250u8), 10)));
    assert!(panics(|| black_box(200u8).next_power_of_two()));
    assert!(panics(|| black_box(250u8).next_multiple_of(100)));
    assert!(panics(|| black_box(0u32).ilog2()));
    assert!(panics(|| black_box(9u32).ilog(1)));
    assert_eq!(-128i8, i8::MIN);
}
"#,
        0,
    );
}

#[test]
fn operands_are_evaluated_left_to_right_and_copied_when_read() {
    run_rust_both(
        r#"
#[derive(Clone, Copy, PartialEq, Debug)]
struct Big(u64, u64, u64);

impl Big {
    fn first(self, _: u64) -> u64 {
        self.0
    }
}

fn first(b: Big, _: u64) -> u64 {
    b.0
}

fn main() {
    // With primitive operands the right side of a compound assignment comes first.
    let mut x = 1;
    x += { x = 10; 1 };
    assert_eq!(x, 11);
    let mut a = [1, 2, 3];
    let mut i = 0;
    a[i] += { i = 2; 10 };
    assert_eq!((a, i), ([1, 2, 13], 2));
    let mut t = (2.0f64, 1u8);
    t.0 *= { t.0 = 5.0; 2.0 };
    t.1 <<= { t.1 = 3; 1 };
    assert_eq!(t, (10.0, 6));

    // An operand read from a place keeps the value it had when it was evaluated.
    let mut b = Big(1, 2, 3);
    assert_eq!(first(b, { b.0 = 9; 1 }), 1);
    assert_eq!(b.first({ b.0 = 7; 1 }), 9);
    let mut w = 5u128;
    assert_eq!(w + { w = 1; 1 }, 6);
    assert_eq!(w < { w = 9; 2 }, true);
    let mut list = [Big(0, 0, 0); 2];
    list[{ b.0 = 100; 1 }] = b;
    assert_eq!((list[1], b.0), (Big(7, 2, 3), 100));
}
"#,
        0,
    );
}

#[test]
fn duration_and_system_time_arithmetic() {
    run_rust_jit(
        r#"
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn panics<T>(f: impl FnOnce() -> T) -> bool {
    catch_unwind(AssertUnwindSafe(f)).is_err()
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let (ns, max) = (Duration::from_nanos(1), Duration::MAX);
    assert_eq!(Duration::new(1, 2_500_000_000), Duration::from_millis(3500));
    assert_eq!(Duration::from_secs(1) - ns, Duration::new(0, 999_999_999));
    assert_eq!(Duration::new(1, 500_000_000) * 3, Duration::from_millis(4500));
    assert_eq!(Duration::from_secs(10) / 4, Duration::from_millis(2500));
    assert_eq!(max.checked_add(ns), None);
    assert_eq!(max.saturating_mul(2), max);
    assert_eq!(ns.abs_diff(Duration::from_secs(1)), Duration::new(0, 999_999_999));
    assert_eq!(Duration::from_secs_f64(2.7), Duration::new(2, 700_000_000));
    assert_eq!(Duration::from_secs_f64(0.999_999_999_499), Duration::new(0, 999_999_999));
    assert_eq!(Duration::from_secs_f64(1e-20), Duration::ZERO);
    assert_eq!(Duration::try_from_secs_f32(0.5), Ok(Duration::from_millis(500)));
    assert!(Duration::try_from_secs_f64(f64::NAN).is_err());
    assert!(panics(|| max + ns));
    assert!(panics(|| Duration::ZERO - ns));
    assert!(panics(|| max * 2));
    assert!(panics(|| ns / 0));
    assert!(panics(|| Duration::new(u64::MAX, 1_000_000_000)));
    assert!(panics(|| Duration::from_secs_f64(-1.0)));

    let start = Instant::now();
    assert_eq!((start + Duration::from_secs(5)).duration_since(start), Duration::from_secs(5));
    // Windows takes times that are closer than its clock tells for the same one.
    assert_eq!(start.checked_duration_since(start + Duration::from_secs(1)), None);
    let before = UNIX_EPOCH - Duration::from_millis(1500);
    assert_eq!(UNIX_EPOCH.duration_since(before).unwrap(), Duration::from_millis(1500));
    assert_eq!(before.duration_since(UNIX_EPOCH).unwrap_err().duration(), Duration::from_millis(1500));
    assert_eq!(before + Duration::from_millis(1500), UNIX_EPOCH);
    assert!(SystemTime::now() > UNIX_EPOCH);
}
"#,
        0,
    );
}
