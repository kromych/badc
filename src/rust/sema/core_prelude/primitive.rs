/// The methods of numbers and raw pointers that the compiler expands at the call, and those that
/// are computed with them.
mod __primitive {
    use crate::num::FpCategory;
    use crate::option::Option::{self, None, Some};

    macro_rules! integers {
        ($($t:ident $bytes:literal)*) => {$(
            impl $t {
                pub const BITS: u32 = $bytes * 8;
                #[rustc_intrinsic]
                pub const fn wrapping_add(self, rhs: $t) -> $t;
                #[rustc_intrinsic]
                pub const fn wrapping_sub(self, rhs: $t) -> $t;
                #[rustc_intrinsic]
                pub const fn wrapping_mul(self, rhs: $t) -> $t;
                #[rustc_intrinsic]
                #[badc_checked = "__checked_add"]
                pub const unsafe fn unchecked_add(self, rhs: $t) -> $t;
                #[rustc_intrinsic]
                #[badc_checked = "__checked_sub"]
                pub const unsafe fn unchecked_sub(self, rhs: $t) -> $t;
                #[rustc_intrinsic]
                #[badc_checked = "__checked_mul"]
                pub const unsafe fn unchecked_mul(self, rhs: $t) -> $t;
                #[rustc_intrinsic]
                #[badc_checked = "__checked_shl"]
                pub const unsafe fn unchecked_shl(self, rhs: u32) -> $t;
                #[rustc_intrinsic]
                #[badc_checked = "__checked_shr"]
                pub const unsafe fn unchecked_shr(self, rhs: u32) -> $t;
                const unsafe fn __checked_add(self, rhs: $t) -> $t {
                    let (sum, overflows) = self.overflowing_add(rhs);
                    __requires!(!overflows, "{}::unchecked_add cannot overflow", stringify!($t));
                    sum
                }
                const unsafe fn __checked_sub(self, rhs: $t) -> $t {
                    let (difference, overflows) = self.overflowing_sub(rhs);
                    __requires!(!overflows, "{}::unchecked_sub cannot overflow", stringify!($t));
                    difference
                }
                const unsafe fn __checked_mul(self, rhs: $t) -> $t {
                    let (product, overflows) = self.overflowing_mul(rhs);
                    __requires!(!overflows, "{}::unchecked_mul cannot overflow", stringify!($t));
                    product
                }
                const unsafe fn __checked_shl(self, rhs: u32) -> $t {
                    __requires!(rhs < $t::BITS, "{}::unchecked_shl cannot overflow", stringify!($t));
                    self << rhs
                }
                const unsafe fn __checked_shr(self, rhs: u32) -> $t {
                    __requires!(rhs < $t::BITS, "{}::unchecked_shr cannot overflow", stringify!($t));
                    self >> rhs
                }
                #[rustc_intrinsic]
                pub const fn saturating_add(self, rhs: $t) -> $t;
                #[rustc_intrinsic]
                pub const fn saturating_sub(self, rhs: $t) -> $t;
                #[rustc_intrinsic]
                pub const fn rotate_left(self, n: u32) -> $t;
                #[rustc_intrinsic]
                pub const fn rotate_right(self, n: u32) -> $t;
                #[rustc_intrinsic]
                pub const fn swap_bytes(self) -> $t;
                #[rustc_intrinsic]
                pub const fn count_ones(self) -> u32;
                #[rustc_intrinsic]
                pub const fn leading_zeros(self) -> u32;
                #[rustc_intrinsic]
                pub const fn trailing_zeros(self) -> u32;
                #[rustc_intrinsic = "transmute"]
                pub const fn to_ne_bytes(self) -> [u8; $bytes];
                #[rustc_intrinsic = "transmute"]
                pub const fn from_ne_bytes(bytes: [u8; $bytes]) -> $t;

                #[inline]
                pub const fn wrapping_neg(self) -> $t {
                    (0 as $t).wrapping_sub(self)
                }
                #[inline]
                pub const fn checked_add(self, rhs: $t) -> Option<$t> {
                    let (sum, overflows) = self.overflowing_add(rhs);
                    if overflows { None } else { Some(sum) }
                }
                #[inline]
                pub const fn checked_sub(self, rhs: $t) -> Option<$t> {
                    let (difference, overflows) = self.overflowing_sub(rhs);
                    if overflows { None } else { Some(difference) }
                }
                #[inline]
                pub const fn to_be_bytes(self) -> [u8; $bytes] {
                    self.to_be().to_ne_bytes()
                }
                #[inline]
                pub const fn to_le_bytes(self) -> [u8; $bytes] {
                    self.to_le().to_ne_bytes()
                }
                #[inline]
                pub const fn from_be_bytes(bytes: [u8; $bytes]) -> $t {
                    $t::from_be($t::from_ne_bytes(bytes))
                }
                #[inline]
                pub const fn from_le_bytes(bytes: [u8; $bytes]) -> $t {
                    $t::from_le($t::from_ne_bytes(bytes))
                }
                #[rustc_promotable]
                pub const fn min_value() -> $t {
                    $t::MIN
                }
                #[rustc_promotable]
                pub const fn max_value() -> $t {
                    $t::MAX
                }
            }
        )*};
    }
    integers!(u8 1 u16 2 u32 4 u64 8 u128 16 i8 1 i16 2 i32 4 i64 8 i128 16);
    #[cfg(target_pointer_width = "64")]
    integers!(usize 8 isize 8);
    #[cfg(target_pointer_width = "32")]
    integers!(usize 4 isize 4);

    macro_rules! unsigned {
        ($($t:ident)*) => {$(
            impl $t {
                pub const MIN: $t = 0;
                pub const MAX: $t = !0;
                pub const fn bit_width(self) -> u32 {
                    $t::BITS - self.leading_zeros()
                }
                pub const fn checked_neg(self) -> Option<$t> {
                    if self == 0 { Some(0) } else { None }
                }
            }
        )*};
    }
    unsigned!(u8 u16 u32 u64 usize u128);

    macro_rules! signed {
        ($($t:ident)*) => {$(
            impl $t {
                pub const MIN: $t = 1 << ($t::BITS - 1);
                pub const MAX: $t = !$t::MIN;
                #[inline]
                #[badc_checked]
                pub const unsafe fn unchecked_neg(self) -> $t {
                    __requires!(self != $t::MIN, "{}::unchecked_neg cannot overflow", stringify!($t));
                    self.wrapping_neg()
                }
            }
        )*};
    }
    signed!(i8 i16 i32 i64 isize i128);

    macro_rules! floats {
        ($($t:ident $bits:ident $signed:ident $bytes:literal, $sign:literal $exponent:literal
            $degrees:literal, { $($method:ident($($arg:ident)?) = $c:ident;)* })*) => {$(
            impl $t {
                pub const RADIX: u32 = 2;
                pub const NAN: $t = 0.0 / 0.0;
                pub const INFINITY: $t = 1.0 / 0.0;
                pub const NEG_INFINITY: $t = -1.0 / 0.0;
                pub const MIN: $t = -$t::MAX;
                pub const SIGN_MASK: $bits = $sign;
                pub const EXPONENT_MASK: $bits = $exponent;
                pub const MANTISSA_MASK: $bits = !($sign | $exponent);

                #[rustc_intrinsic = "fabs"]
                pub const fn abs(self) -> $t;
                #[rustc_intrinsic]
                pub fn sqrt(self) -> $t;
                #[rustc_intrinsic]
                pub const fn floor(self) -> $t;
                #[rustc_intrinsic]
                pub const fn ceil(self) -> $t;
                #[rustc_intrinsic]
                pub const fn trunc(self) -> $t;
                pub const fn round(self) -> $t {
                    // The difference is exact, and that of an infinite number is no number.
                    let whole = self.trunc();
                    match (self - whole).abs() {
                        0.5.. => whole + (1.0 as $t).copysign(self),
                        _ => whole,
                    }
                }
                pub const fn round_ties_even(self) -> $t {
                    let whole = self.trunc();
                    let rest = (self - whole).abs();
                    let is_up = rest > 0.5 || rest == 0.5 && whole % 2.0 != 0.0;
                    if is_up { whole + (1.0 as $t).copysign(self) } else { whole }
                }
                #[rustc_intrinsic = "transmute"]
                pub const fn to_bits(self) -> $bits;
                #[rustc_intrinsic = "transmute"]
                pub const fn from_bits(v: $bits) -> $t;
                #[rustc_intrinsic = "float_to_int_unchecked"]
                pub unsafe fn to_int_unchecked<Int>(self) -> Int
                where
                    $t: crate::convert::FloatToInt<Int>;

                $(
                    #[inline]
                    pub fn $method(self $(, $arg: $t)?) -> $t {
                        crate::__fmath::$c(self $(, $arg)?)
                    }
                )*

                pub const fn is_nan(self) -> bool {
                    self != self
                }
                pub const fn is_infinite(self) -> bool {
                    self == $t::INFINITY || self == $t::NEG_INFINITY
                }
                pub const fn is_finite(self) -> bool {
                    self.abs() < $t::INFINITY
                }
                pub const fn is_subnormal(self) -> bool {
                    matches!(self.classify(), FpCategory::Subnormal)
                }
                pub const fn is_normal(self) -> bool {
                    matches!(self.classify(), FpCategory::Normal)
                }
                pub const fn classify(self) -> FpCategory {
                    let mantissa = self.to_bits() & $t::MANTISSA_MASK;
                    match self.to_bits() & $t::EXPONENT_MASK {
                        0 if mantissa == 0 => FpCategory::Zero,
                        0 => FpCategory::Subnormal,
                        $t::EXPONENT_MASK if mantissa == 0 => FpCategory::Infinite,
                        $t::EXPONENT_MASK => FpCategory::Nan,
                        _ => FpCategory::Normal,
                    }
                }
                pub const fn is_sign_positive(self) -> bool {
                    !self.is_sign_negative()
                }
                pub const fn is_sign_negative(self) -> bool {
                    self.to_bits() & $t::SIGN_MASK != 0
                }
                pub const fn next_up(self) -> $t {
                    let bits = self.to_bits();
                    if self.is_nan() || self == $t::INFINITY {
                        return self;
                    }
                    if self == 0.0 {
                        return $t::from_bits(1);
                    }
                    let is_negative = bits & $t::SIGN_MASK != 0;
                    $t::from_bits(if is_negative { bits - 1 } else { bits + 1 })
                }
                pub const fn next_down(self) -> $t {
                    -(-self).next_up()
                }
                pub const fn recip(self) -> $t {
                    1.0 / self
                }
                pub const fn to_degrees(self) -> $t {
                    self * $degrees
                }
                pub const fn to_radians(self) -> $t {
                    self * (crate::$t::consts::PI / 180.0)
                }
                pub const fn max(self, other: $t) -> $t {
                    if other.is_nan() || self > other { self } else { other }
                }
                pub const fn min(self, other: $t) -> $t {
                    if other.is_nan() || self < other { self } else { other }
                }
                pub const fn maximum(self, other: $t) -> $t {
                    if self > other || (self == other && self.is_sign_positive()) {
                        self
                    } else if self <= other {
                        other
                    } else {
                        self + other
                    }
                }
                pub const fn minimum(self, other: $t) -> $t {
                    if self < other || (self == other && self.is_sign_negative()) {
                        self
                    } else if self >= other {
                        other
                    } else {
                        self + other
                    }
                }
                pub const fn to_be_bytes(self) -> [u8; $bytes] {
                    self.to_bits().to_be_bytes()
                }
                pub const fn to_le_bytes(self) -> [u8; $bytes] {
                    self.to_bits().to_le_bytes()
                }
                pub const fn to_ne_bytes(self) -> [u8; $bytes] {
                    self.to_bits().to_ne_bytes()
                }
                pub const fn from_be_bytes(bytes: [u8; $bytes]) -> $t {
                    $t::from_bits($bits::from_be_bytes(bytes))
                }
                pub const fn from_le_bytes(bytes: [u8; $bytes]) -> $t {
                    $t::from_bits($bits::from_le_bytes(bytes))
                }
                pub const fn from_ne_bytes(bytes: [u8; $bytes]) -> $t {
                    $t::from_bits($bits::from_ne_bytes(bytes))
                }
                #[rustc_const_unstable(feature = "const_cmp")]
                pub const fn total_cmp(&self, other: &$t) -> crate::cmp::Ordering {
                    let mut left = self.to_bits() as $signed;
                    let mut right = other.to_bits() as $signed;
                    // The order of the bits of negative numbers is reversed.
                    left ^= (((left >> ($signed::BITS - 1)) as $bits) >> 1) as $signed;
                    right ^= (((right >> ($signed::BITS - 1)) as $bits) >> 1) as $signed;
                    left.cmp(&right)
                }
                pub const fn clamp(self, min: $t, max: $t) -> $t {
                    if !(min <= max) {
                        panic!("min > max, or either was NaN. min = {:?}, max = {:?}", min, max);
                    }
                    if self < min {
                        min
                    } else if self > max {
                        max
                    } else {
                        self
                    }
                }
                #[track_caller]
                #[unstable(feature = "clamp_magnitude")]
                pub fn clamp_magnitude(self, limit: $t) -> $t {
                    assert!(limit >= 0.0, "limit must be non-negative and not NaN");
                    self.clamp(-limit.abs(), limit.abs())
                }
                pub const fn signum(self) -> $t {
                    if self.is_nan() { $t::NAN } else { (1.0 as $t).copysign(self) }
                }
                pub const fn copysign(self, sign: $t) -> $t {
                    let sign = sign.to_bits() & $t::SIGN_MASK;
                    $t::from_bits(self.to_bits() & !$t::SIGN_MASK | sign)
                }
                pub const fn nan_to(self, replacement: $t) -> $t {
                    if self.is_nan() { replacement } else { self }
                }
                pub const fn algebraic_add(self, rhs: $t) -> $t {
                    self + rhs
                }
                pub const fn algebraic_sub(self, rhs: $t) -> $t {
                    self - rhs
                }
                pub const fn algebraic_mul(self, rhs: $t) -> $t {
                    self * rhs
                }
                pub const fn algebraic_div(self, rhs: $t) -> $t {
                    self / rhs
                }
                pub const fn algebraic_rem(self, rhs: $t) -> $t {
                    self % rhs
                }
                pub const fn fract(self) -> $t {
                    self - self.trunc()
                }
                pub fn div_euclid(self, rhs: $t) -> $t {
                    let q = (self / rhs).trunc();
                    if self % rhs < 0.0 {
                        return if rhs > 0.0 { q - 1.0 } else { q + 1.0 };
                    }
                    q
                }
                pub fn rem_euclid(self, rhs: $t) -> $t {
                    let r = self % rhs;
                    if r < 0.0 { r + rhs.abs() } else { r }
                }
                pub fn powi(self, n: i32) -> $t {
                    let (mut power, mut rest) = (self, n.unsigned_abs());
                    let mut product = 1.0;
                    loop {
                        if rest & 1 == 1 {
                            product *= power;
                        }
                        rest >>= 1;
                        if rest == 0 {
                            break;
                        }
                        power *= power;
                    }
                    if n < 0 { 1.0 / product } else { product }
                }
                pub fn log(self, base: $t) -> $t {
                    self.ln() / base.ln()
                }
                pub fn sin_cos(self) -> ($t, $t) {
                    (self.sin(), self.cos())
                }
                pub fn atanh(self) -> $t {
                    0.5 * ((2.0 * self) / (1.0 - self)).ln_1p()
                }
                pub fn abs_sub(self, other: $t) -> $t {
                    if self <= other { 0.0 } else { self - other }
                }
            }
        )*};
    }
    floats! {
        f32 u32 i32 4, 0x8000_0000 0x7f80_0000 57.2957795130823208767981548141051703, {
            powf(n) = powf;
            exp() = expf;
            exp2() = exp2f;
            exp_m1() = expm1f;
            ln() = logf;
            ln_1p() = log1pf;
            log2() = log2f;
            log10() = log10f;
            cbrt() = cbrtf;
            hypot(other) = hypotf;
            sin() = sinf;
            cos() = cosf;
            tan() = tanf;
            asin() = asinf;
            acos() = acosf;
            atan() = atanf;
            atan2(other) = atan2f;
            sinh() = sinhf;
            cosh() = coshf;
            tanh() = tanhf;
            asinh() = asinhf;
            acosh() = acoshf;
        }
        f64 u64 i64 8, 0x8000_0000_0000_0000 0x7ff0_0000_0000_0000
            57.2957795130823208767981548141051703, {
            powf(n) = pow;
            exp() = exp;
            exp2() = exp2;
            exp_m1() = expm1;
            ln() = log;
            ln_1p() = log1p;
            log2() = log2;
            log10() = log10;
            cbrt() = cbrt;
            hypot(other) = hypot;
            sin() = sin;
            cos() = cos;
            tan() = tan;
            asin() = asin;
            acos() = acos;
            atan() = atan;
            atan2(other) = atan2;
            sinh() = sinh;
            cosh() = cosh;
            tanh() = tanh;
            asinh() = asinh;
            acosh() = acosh;
        }
    }
    impl f32 {
        pub const MANTISSA_DIGITS: u32 = 24;
        pub const DIGITS: u32 = 6;
        pub const EPSILON: f32 = 1.19209290e-07;
        pub const MIN_POSITIVE: f32 = 1.17549435e-38;
        pub const MAX: f32 = 3.40282347e+38;
        pub const MIN_EXP: i32 = -125;
        pub const MAX_EXP: i32 = 128;
        pub const MIN_10_EXP: i32 = -37;
        pub const MAX_10_EXP: i32 = 38;
        pub const fn mul_add(self, a: f32, b: f32) -> f32 {
            crate::__fmath::fmaf(self, a, b)
        }
        pub const fn midpoint(self, other: f32) -> f32 {
            ((self as f64 + other as f64) * 0.5) as f32
        }
    }
    impl f64 {
        pub const MANTISSA_DIGITS: u32 = 53;
        pub const DIGITS: u32 = 15;
        pub const EPSILON: f64 = 2.2204460492503131e-16;
        pub const MIN_POSITIVE: f64 = 2.2250738585072014e-308;
        pub const MAX: f64 = 1.7976931348623157e+308;
        pub const MIN_EXP: i32 = -1021;
        pub const MAX_EXP: i32 = 1024;
        pub const MIN_10_EXP: i32 = -307;
        pub const MAX_10_EXP: i32 = 308;
        pub const fn mul_add(self, a: f64, b: f64) -> f64 {
            crate::__fmath::fma(self, a, b)
        }
        pub const fn midpoint(self, other: f64) -> f64 {
            let high = f64::MAX * 0.5;
            if self.abs() <= high && other.abs() <= high {
                (self + other) * 0.5
            } else {
                self * 0.5 + other * 0.5
            }
        }
    }

    macro_rules! raw_pointers {
        ($($m:tt)*) => {$(
            impl<T: ?Sized> *$m T {
                #[rustc_intrinsic = "ptr_add"]
                pub const unsafe fn add(self, count: usize) -> *$m T
                where
                    T: Sized;
                #[rustc_intrinsic = "ptr_sub"]
                pub const unsafe fn sub(self, count: usize) -> *$m T
                where
                    T: Sized;
                #[rustc_intrinsic = "ptr_add"]
                pub const unsafe fn offset(self, count: isize) -> *$m T
                where
                    T: Sized;
                #[rustc_intrinsic = "wrapping_ptr_add"]
                pub const fn wrapping_add(self, count: usize) -> *$m T
                where
                    T: Sized;
                #[rustc_intrinsic = "wrapping_ptr_sub"]
                pub const fn wrapping_sub(self, count: usize) -> *$m T
                where
                    T: Sized;
                #[rustc_intrinsic = "wrapping_ptr_add"]
                pub const fn wrapping_offset(self, count: isize) -> *$m T
                where
                    T: Sized;
                #[rustc_intrinsic = "read_via_copy"]
                #[badc_checked = "__checked_read"]
                pub const unsafe fn read(self) -> T
                where
                    T: Sized;
                #[rustc_intrinsic = "volatile_load"]
                #[badc_checked = "__checked_read_volatile"]
                pub unsafe fn read_volatile(self) -> T
                where
                    T: Sized;
                #[rustc_intrinsic]
                pub const unsafe fn read_unaligned(self) -> T
                where
                    T: Sized;

                const unsafe fn __checked_read(self) -> T
                where
                    T: Sized,
                {
                    __requires!(
                        crate::ptr::__is_place(self, false),
                        "ptr::read requires that the pointer argument is aligned and non-null",
                    );
                    unsafe { self.read() }
                }
                unsafe fn __checked_read_volatile(self) -> T
                where
                    T: Sized,
                {
                    __requires!(
                        self.addr() % align_of::<T>() == 0,
                        "ptr::read_volatile requires that the pointer argument is aligned",
                    );
                    unsafe { self.read_volatile() }
                }

                #[inline(always)]
                pub fn addr(self) -> usize {
                    self as *const () as usize
                }
                #[inline]
                pub fn expose_provenance(self) -> usize {
                    self.addr()
                }
                #[inline]
                pub const fn is_null(self) -> bool {
                    self as *const () as usize == 0
                }
                #[inline(always)]
                pub const fn cast<U>(self) -> *$m U {
                    self as *$m U
                }
                #[unstable(feature = "pointer_try_cast_aligned")]
                pub fn try_cast_aligned<U>(self) -> Option<*$m U> {
                    if self.is_aligned_to(crate::mem::align_of::<U>()) {
                        Some(self as *$m U)
                    } else {
                        None
                    }
                }
                pub fn with_addr(self, addr: usize) -> *$m T {
                    // SAFETY: only the address changes.
                    unsafe { crate::ptr::__with_metadata_of(addr as *mut u8, self) as *$m T }
                }
                pub fn map_addr(self, f: impl FnOnce(usize) -> usize) -> *$m T {
                    self.with_addr(f(self.addr()))
                }
                pub const unsafe fn byte_add(self, count: usize) -> *$m T {
                    self.wrapping_byte_add(count)
                }
                pub const unsafe fn byte_sub(self, count: usize) -> *$m T {
                    self.wrapping_byte_sub(count)
                }
                pub const unsafe fn byte_offset(self, count: isize) -> *$m T {
                    self.wrapping_byte_offset(count)
                }
                pub const fn wrapping_byte_add(self, count: usize) -> *$m T {
                    let start = (self as *mut u8).wrapping_add(count);
                    // SAFETY: only the address changes.
                    unsafe { crate::ptr::__with_metadata_of(start, self) as *$m T }
                }
                pub const fn wrapping_byte_sub(self, count: usize) -> *$m T {
                    self.wrapping_byte_add(count.wrapping_neg())
                }
                pub const fn wrapping_byte_offset(self, count: isize) -> *$m T {
                    self.wrapping_byte_add(count as usize)
                }
                #[inline]
                pub const unsafe fn offset_from(self, origin: *const T) -> isize
                where
                    T: Sized,
                {
                    let size = crate::mem::size_of::<T>();
                    assert!(0 < size && size <= isize::MAX as usize);
                    let distance = (self as usize).wrapping_sub(origin as usize);
                    distance as isize / size as isize
                }
                #[inline]
                #[badc_checked]
                pub const unsafe fn offset_from_unsigned(self, origin: *const T) -> usize
                where
                    T: Sized,
                {
                    __requires!(
                        self.addr() >= origin.addr(),
                        "ptr::offset_from_unsigned requires `self >= origin`",
                    );
                    let size = crate::mem::size_of::<T>();
                    assert!(0 < size && size <= isize::MAX as usize);
                    (self as usize).wrapping_sub(origin as usize) / size
                }
                pub const unsafe fn byte_offset_from<U: ?Sized>(self, origin: *const U) -> isize {
                    (self as *const u8 as usize).wrapping_sub(origin as *const u8 as usize) as isize
                }
                pub const unsafe fn byte_offset_from_unsigned<U: ?Sized>(
                    self,
                    origin: *const U,
                ) -> usize {
                    (self as *const u8 as usize).wrapping_sub(origin as *const u8 as usize)
                }
                #[inline]
                pub const unsafe fn as_ref<'a>(self) -> Option<&'a T> {
                    if self.is_null() { None } else { Some(unsafe { &*self }) }
                }
                #[inline]
                pub const unsafe fn as_ref_unchecked<'a>(self) -> &'a T {
                    unsafe { &*self }
                }
                #[inline]
                #[badc_checked]
                pub const unsafe fn copy_to(self, dest: *mut T, count: usize)
                where
                    T: Sized,
                {
                    unsafe { crate::ptr::copy(self, dest, count) }
                }
                #[inline]
                #[badc_checked]
                pub const unsafe fn copy_to_nonoverlapping(self, dest: *mut T, count: usize)
                where
                    T: Sized,
                {
                    unsafe { crate::ptr::copy_nonoverlapping(self, dest, count) }
                }
                pub fn align_offset(self, align: usize) -> usize
                where
                    T: Sized,
                {
                    if !align.is_power_of_two() {
                        panic!("align_offset: align is not a power-of-two");
                    }
                    crate::ptr::__align_offset(self, align)
                }
                pub fn is_aligned(self) -> bool
                where
                    T: Sized,
                {
                    self.is_aligned_to(crate::mem::align_of::<T>())
                }
                #[track_caller]
                #[unstable(feature = "pointer_is_aligned_to")]
                pub fn is_aligned_to(self, align: usize) -> bool {
                    if !align.is_power_of_two() {
                        panic!("is_aligned_to: align is not a power-of-two");
                    }
                    self.addr() & (align - 1) == 0
                }
            }
            impl<T> *$m T {
                #[unstable(feature = "ptr_cast_array")]
                pub const fn cast_array<const N: usize>(self) -> *$m [T; N] {
                    self as *$m [T; N]
                }
            }
            impl<T> *$m [T] {
                #[rustc_intrinsic = "ptr_metadata"]
                pub const fn len(self) -> usize;
                pub const fn is_empty(self) -> bool {
                    self.len() == 0
                }
            }
        )*};
    }
    raw_pointers!(const mut);

    impl<T: ?Sized> *const T {
        #[inline(always)]
        pub const fn cast_mut(self) -> *mut T {
            self as *mut T
        }
    }
    impl<T: ?Sized> *mut T {
        #[rustc_intrinsic = "write_via_move"]
        #[badc_checked = "__checked_write"]
        pub const unsafe fn write(self, val: T)
        where
            T: Sized;
        #[rustc_intrinsic = "volatile_store"]
        #[badc_checked = "__checked_write_volatile"]
        pub unsafe fn write_volatile(self, val: T)
        where
            T: Sized;
        const unsafe fn __checked_write(self, val: T)
        where
            T: Sized,
        {
            __requires!(
                crate::ptr::__is_place(self, false),
                "ptr::write requires that the pointer argument is aligned and non-null",
            );
            unsafe { self.write(val) }
        }
        unsafe fn __checked_write_volatile(self, val: T)
        where
            T: Sized,
        {
            __requires!(
                self.addr() % align_of::<T>() == 0,
                "ptr::write_volatile requires that the pointer argument is aligned",
            );
            unsafe { self.write_volatile(val) }
        }
        #[rustc_intrinsic]
        pub const unsafe fn write_unaligned(self, val: T)
        where
            T: Sized;
        #[rustc_intrinsic]
        pub unsafe fn drop_in_place(self);

        #[inline(always)]
        pub const fn cast_const(self) -> *const T {
            self as *const T
        }
        #[inline]
        pub const unsafe fn as_mut<'a>(self) -> Option<&'a mut T> {
            if self.is_null() { None } else { Some(unsafe { &mut *self }) }
        }
        #[inline]
        pub const unsafe fn as_mut_unchecked<'a>(self) -> &'a mut T {
            unsafe { &mut *self }
        }
        #[inline]
        #[badc_checked]
        pub const unsafe fn copy_from(self, src: *const T, count: usize)
        where
            T: Sized,
        {
            unsafe { crate::ptr::copy(src, self, count) }
        }
        #[inline]
        #[badc_checked]
        pub const unsafe fn copy_from_nonoverlapping(self, src: *const T, count: usize)
        where
            T: Sized,
        {
            unsafe { crate::ptr::copy_nonoverlapping(src, self, count) }
        }
        #[inline]
        #[badc_checked]
        pub const unsafe fn write_bytes(self, val: u8, count: usize)
        where
            T: Sized,
        {
            unsafe { crate::ptr::write_bytes(self, val, count) }
        }
        #[inline]
        #[badc_checked]
        pub const unsafe fn replace(self, src: T) -> T
        where
            T: Sized,
        {
            unsafe { crate::ptr::replace(self, src) }
        }
        #[inline]
        #[badc_checked]
        pub const unsafe fn swap(self, with: *mut T)
        where
            T: Sized,
        {
            unsafe { crate::ptr::swap(self, with) }
        }
    }
    impl<T> *const [T] {
        pub const fn as_array<const N: usize>(self) -> Option<*const [T; N]> {
            if self.len() == N { Some(self as *const [T; N]) } else { None }
        }
        #[unstable(feature = "slice_ptr_get")]
        pub const fn as_ptr(self) -> *const T {
            self as *const T
        }
        #[unstable(feature = "slice_ptr_get")]
        #[badc_checked]
        pub unsafe fn get_unchecked<I: crate::slice::SliceIndex<[T]>>(
            self,
            index: I,
        ) -> *const I::Output {
            unsafe { index.get_unchecked(self) }
        }
    }
    impl<T> *mut [T] {
        pub const fn as_mut_array<const N: usize>(self) -> Option<*mut [T; N]> {
            if self.len() == N { Some(self as *mut [T; N]) } else { None }
        }
        #[track_caller]
        #[unstable(feature = "raw_slice_split")]
        pub unsafe fn split_at_mut(self, mid: usize) -> (*mut [T], *mut [T]) {
            assert!(mid <= self.len());
            unsafe { self.split_at_mut_unchecked(mid) }
        }
        #[unstable(feature = "raw_slice_split")]
        pub unsafe fn split_at_mut_unchecked(self, mid: usize) -> (*mut [T], *mut [T]) {
            let start = self as *mut T;
            let rest = unsafe { start.add(mid) };
            let first = crate::ptr::slice_from_raw_parts_mut(start, mid);
            (first, crate::ptr::slice_from_raw_parts_mut(rest, self.len() - mid))
        }
        #[unstable(feature = "slice_ptr_get")]
        pub const fn as_mut_ptr(self) -> *mut T {
            self as *mut T
        }
        #[unstable(feature = "slice_ptr_get")]
        #[badc_checked]
        pub unsafe fn get_unchecked_mut<I: crate::slice::SliceIndex<[T]>>(
            self,
            index: I,
        ) -> *mut I::Output {
            unsafe { index.get_unchecked_mut(self) }
        }
    }
}
