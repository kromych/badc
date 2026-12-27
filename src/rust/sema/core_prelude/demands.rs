// What an unsafe function demands of its caller. A program with debug assertions checks that for
// calls from outside of the library, of functions with the attribute `badc_checked`.
macro_rules! __requires {
    ($holds:expr, $($demand:tt)+) => {
        if $crate::intrinsics::__is_checked() && !$holds {
            $crate::panicking::__demand_violated($crate::const_format_args!($($demand)+));
        }
    };
}
