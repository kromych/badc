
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

pub mod i8 { pub const MIN: i8 = -128; pub const MAX: i8 = 127; pub const BITS: u32 = 8; }
pub mod i16 { pub const MIN: i16 = -32768; pub const MAX: i16 = 32767; pub const BITS: u32 = 16; }
pub mod i32 { pub const MIN: i32 = -2147483648; pub const MAX: i32 = 2147483647; pub const BITS: u32 = 32; }
pub mod i64 { pub const MIN: i64 = -9223372036854775808; pub const MAX: i64 = 9223372036854775807; pub const BITS: u32 = 64; }
pub mod i128 { pub const MIN: i128 = -170141183460469231731687303715884105728; pub const MAX: i128 = 170141183460469231731687303715884105727; pub const BITS: u32 = 128; }
pub mod isize { pub const MIN: isize = -9223372036854775808; pub const MAX: isize = 9223372036854775807; pub const BITS: u32 = 64; }
pub mod u8 { pub const MIN: u8 = 0; pub const MAX: u8 = 255; pub const BITS: u32 = 8; }
pub mod u16 { pub const MIN: u16 = 0; pub const MAX: u16 = 65535; pub const BITS: u32 = 16; }
pub mod u32 { pub const MIN: u32 = 0; pub const MAX: u32 = 4294967295; pub const BITS: u32 = 32; }
pub mod u64 { pub const MIN: u64 = 0; pub const MAX: u64 = 18446744073709551615; pub const BITS: u32 = 64; }
pub mod u128 { pub const MIN: u128 = 0; pub const MAX: u128 = 340282366920938463463374607431768211455; pub const BITS: u32 = 128; }
pub mod usize { pub const MIN: usize = 0; pub const MAX: usize = 18446744073709551615; pub const BITS: u32 = 64; }
