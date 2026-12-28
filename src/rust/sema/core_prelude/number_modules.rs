
pub mod f32 {
    pub const RADIX: u32 = 2;
    pub const MANTISSA_DIGITS: u32 = 24;
    pub const DIGITS: u32 = 6;
    pub const EPSILON: f32 = 1.1920929e-7;
    pub const MIN: f32 = -3.40282347e+38;
    pub const MAX: f32 = 3.40282347e+38;
    pub const MIN_POSITIVE: f32 = 1.17549435e-38;
    pub const MIN_EXP: i32 = -125;
    pub const MAX_EXP: i32 = 128;
    pub const INFINITY: f32 = 1.0f32 / 0.0f32;
    pub const NEG_INFINITY: f32 = -1.0f32 / 0.0f32;
    pub const NAN: f32 = 0.0f32 / 0.0f32;

    pub mod consts {
        pub const PI: f32 = 3.14159265358979323846;
        pub const TAU: f32 = 6.28318530717958647692;
        pub const FRAC_PI_2: f32 = 1.57079632679489661923;
        pub const FRAC_PI_3: f32 = 1.04719755119659774615;
        pub const FRAC_PI_4: f32 = 0.78539816339744830961;
        pub const FRAC_PI_6: f32 = 0.52359877559829887307;
        pub const FRAC_PI_8: f32 = 0.39269908169872415480;
        pub const FRAC_1_PI: f32 = 0.31830988618379067153;
        pub const FRAC_2_PI: f32 = 0.63661977236758134307;
        pub const FRAC_2_SQRT_PI: f32 = 1.12837916709551257389;
        pub const SQRT_2: f32 = 1.41421356237309504880;
        pub const FRAC_1_SQRT_2: f32 = 0.70710678118654752440;
        pub const E: f32 = 2.71828182845904523536;
        pub const LOG2_E: f32 = 1.44269504088896340735;
        pub const LOG2_10: f32 = 3.32192809488736234787;
        pub const LOG10_E: f32 = 0.43429448190325182765;
        pub const LOG10_2: f32 = 0.30102999566398119521;
        pub const LN_2: f32 = 0.69314718055994530941;
        pub const LN_10: f32 = 2.30258509299404568401;
        pub const GOLDEN_RATIO: f32 = 1.618033988749894848204586834365638118;
        pub const EULER_GAMMA: f32 = 0.577215664901532860606512090082402431;
    }
}

pub mod f64 {
    pub const RADIX: u32 = 2;
    pub const MANTISSA_DIGITS: u32 = 53;
    pub const DIGITS: u32 = 15;
    pub const EPSILON: f64 = 2.2204460492503131e-16;
    pub const MIN: f64 = -1.7976931348623157e+308;
    pub const MAX: f64 = 1.7976931348623157e+308;
    pub const MIN_POSITIVE: f64 = 2.2250738585072014e-308;
    pub const MIN_EXP: i32 = -1021;
    pub const MAX_EXP: i32 = 1024;
    pub const INFINITY: f64 = 1.0f64 / 0.0f64;
    pub const NEG_INFINITY: f64 = -1.0f64 / 0.0f64;
    pub const NAN: f64 = 0.0f64 / 0.0f64;

    pub mod consts {
        pub const PI: f64 = 3.14159265358979323846;
        pub const TAU: f64 = 6.28318530717958647692;
        pub const FRAC_PI_2: f64 = 1.57079632679489661923;
        pub const FRAC_PI_3: f64 = 1.04719755119659774615;
        pub const FRAC_PI_4: f64 = 0.78539816339744830961;
        pub const FRAC_PI_6: f64 = 0.52359877559829887307;
        pub const FRAC_PI_8: f64 = 0.39269908169872415480;
        pub const FRAC_1_PI: f64 = 0.31830988618379067153;
        pub const FRAC_2_PI: f64 = 0.63661977236758134307;
        pub const FRAC_2_SQRT_PI: f64 = 1.12837916709551257389;
        pub const SQRT_2: f64 = 1.41421356237309504880;
        pub const FRAC_1_SQRT_2: f64 = 0.70710678118654752440;
        pub const E: f64 = 2.71828182845904523536;
        pub const LOG2_E: f64 = 1.44269504088896340735;
        pub const LOG2_10: f64 = 3.32192809488736234787;
        pub const LOG10_E: f64 = 0.43429448190325182765;
        pub const LOG10_2: f64 = 0.30102999566398119521;
        pub const LN_2: f64 = 0.69314718055994530941;
        pub const LN_10: f64 = 2.30258509299404568401;
        pub const GOLDEN_RATIO: f64 = 1.618033988749894848204586834365638118;
        pub const EULER_GAMMA: f64 = 0.577215664901532860606512090082402431;
    }
}

macro_rules! integer_modules {
    ($($int:ident)*) => { $(
        pub mod $int {
            pub const MIN: $int = $int::MIN;
            pub const MAX: $int = $int::MAX;
        }
    )* };
}
integer_modules!(i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize);
