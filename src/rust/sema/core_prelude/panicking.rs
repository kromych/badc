/// What the standard macros and the failed checks of operators call.
pub mod panicking {
    use crate::fmt::{self, Debug, Display};
    use crate::panic::{__End, Location, PanicInfo};

    /// Calls the `#[panic_handler]` of the program, else the one of the standard library.
    #[rustc_intrinsic]
    const fn panic_impl(info: &PanicInfo<'_>) -> !;

    /// The type of a `#[panic_handler]` is that of this function.
    fn __handler(info: &PanicInfo<'_>) -> ! {
        panic_impl(info)
    }

    #[cold]
    #[inline(never)]
    #[track_caller]
    pub const fn panic_fmt(message: fmt::Arguments<'_>) -> ! {
        panic_impl(&PanicInfo::__new(&message, Location::caller()))
    }

    /// A panic that ends the program after its message.
    #[cold]
    #[inline(never)]
    #[track_caller]
    const fn last_panic(message: fmt::Arguments<'_>, end: __End) -> ! {
        let info = PanicInfo::__new(&message, Location::caller());
        panic_impl(&PanicInfo { end, ..info })
    }

    #[cold]
    pub(crate) const fn panic_out_of_memory(size: usize) -> ! {
        last_panic(format_args!("memory allocation of {size} bytes failed"), __End::OutOfMemory)
    }

    /// For a panic that leaves a function whose ABI does not allow that.
    #[cold]
    #[inline(never)]
    pub(crate) fn panic_cannot_unwind() -> ! {
        let message = fmt::Arguments::from_str("panic in a function that cannot unwind");
        last_panic(message, __End::Abort)
    }

    /// For a panic that leaves what another one runs.
    #[cold]
    #[inline(never)]
    pub(crate) fn panic_in_cleanup() -> ! {
        let message = fmt::Arguments::from_str("panic in a destructor during cleanup");
        last_panic(message, __End::AbortInCleanup)
    }

    /// Ends a program that calls an unsafe function without what this demands.
    #[cold]
    #[inline(never)]
    #[track_caller]
    pub(crate) const fn __demand_violated(demand: fmt::Arguments<'_>) -> ! {
        let message = format_args!(
            "unsafe precondition(s) violated: {demand}\n\nThis indicates a bug in the program. \
             This Undefined Behavior check is optional, and cannot be relied on for safety."
        );
        last_panic(message, __End::Abort)
    }

    #[cold]
    #[inline(never)]
    #[track_caller]
    fn panic_misaligned_pointer_dereference(required: usize, found: usize) -> ! {
        let message = format_args!(
            "misaligned pointer dereference: address must be a multiple of {required:#x} but is \
             {found:#x}"
        );
        last_panic(message, __End::Abort)
    }
    #[cold]
    #[inline(never)]
    #[track_caller]
    fn panic_null_pointer_dereference() -> ! {
        last_panic(fmt::Arguments::from_str("null pointer dereference occurred"), __End::Abort)
    }
    #[cold]
    #[inline(never)]
    #[track_caller]
    fn panic_null_reference_constructed() -> ! {
        last_panic(fmt::Arguments::from_str("null reference produced"), __End::Abort)
    }
    #[cold]
    #[inline(never)]
    #[track_caller]
    fn panic_invalid_enum_construction(source: usize) -> ! {
        let message =
            format_args!("trying to construct an enum from an invalid value {source:#x}");
        last_panic(message, __End::Abort)
    }

    /// The text of a message, with which the compiler reports a panic in a constant.
    fn constant_message(message: fmt::Arguments<'_>) -> &'static str {
        crate::fmt::format(message).leak()
    }

    #[cold]
    #[inline(never)]
    #[track_caller]
    pub const fn panic(message: &'static str) -> ! {
        panic_fmt(fmt::Arguments::from_str(message))
    }

    #[cold]
    #[track_caller]
    pub const fn panic_display<T: Display>(value: &T) -> ! {
        panic_fmt(format_args!("{}", *value))
    }

    #[cold]
    #[track_caller]
    pub const fn panic_str_2015(message: &str) -> ! {
        panic_display(&message)
    }

    #[cold]
    #[track_caller]
    pub fn unreachable_display<T: Display>(value: &T) -> ! {
        panic_fmt(format_args!("internal error: entered unreachable code: {}", *value))
    }

    #[cold]
    #[inline(never)]
    #[track_caller]
    pub(crate) fn panic_bounds_check(index: usize, len: usize) -> ! {
        panic_fmt(format_args!("index out of bounds: the len is {len} but the index is {index}"))
    }

    macro_rules! checks {
        ($($name:ident = $message:literal,)*) => {
            $(
                #[cold]
                #[inline(never)]
                #[track_caller]
                pub(crate) const fn $name() -> ! {
                    panic($message)
                }
            )*
        };
    }
    checks! {
        panic_const_add_overflow = "attempt to add with overflow",
        panic_const_sub_overflow = "attempt to subtract with overflow",
        panic_const_mul_overflow = "attempt to multiply with overflow",
        panic_const_div_overflow = "attempt to divide with overflow",
        panic_const_rem_overflow = "attempt to calculate the remainder with overflow",
        panic_const_neg_overflow = "attempt to negate with overflow",
        panic_const_shl_overflow = "attempt to shift left with overflow",
        panic_const_shr_overflow = "attempt to shift right with overflow",
        panic_const_div_by_zero = "attempt to divide by zero",
        panic_const_rem_by_zero = "attempt to calculate the remainder with a divisor of zero",
        panic_const_async_fn_resumed = "`async fn` resumed after completion",
        panic_const_async_fn_resumed_panic = "`async fn` resumed after panicking",
    }

    pub enum AssertKind {
        Eq,
        Ne,
        Match,
    }

    #[cold]
    #[track_caller]
    pub fn assert_failed<T: Debug + ?Sized, U: Debug + ?Sized>(
        kind: AssertKind,
        left: &T,
        right: &U,
        message: Option<fmt::Arguments<'_>>,
    ) -> ! {
        comparison_failed(kind, &left, &right, message)
    }

    /// `pattern` is the text of the pattern that `left` does not match.
    #[cold]
    #[track_caller]
    pub fn assert_matches_failed<T: Debug + ?Sized>(
        left: &T,
        pattern: &str,
        message: Option<fmt::Arguments<'_>>,
    ) -> ! {
        comparison_failed(AssertKind::Match, &left, &format_args!("{pattern}"), message)
    }

    #[cold]
    #[inline(never)]
    #[track_caller]
    fn comparison_failed(
        kind: AssertKind,
        left: &dyn Debug,
        right: &dyn Debug,
        message: Option<fmt::Arguments<'_>>,
    ) -> ! {
        let op = match kind {
            AssertKind::Eq => "==",
            AssertKind::Ne => "!=",
            AssertKind::Match => "matches",
        };
        let (colon, message) = match message {
            Some(message) => (": ", message),
            None => ("", fmt::Arguments::from_str("")),
        };
        panic_fmt(format_args!(
            "assertion `left {op} right` failed{colon}{message}\n  left: {left:?}\n right: {right:?}"
        ))
    }
}
