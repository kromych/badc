pub mod ops {
    #[diagnostic::on_unimplemented(message = "cannot add `{Rhs}` to `{Self}`")]
    pub trait Add<Rhs = Self> {
        type Output;
        fn add(self, rhs: Rhs) -> Self::Output;
    }
    #[diagnostic::on_unimplemented(message = "cannot subtract `{Rhs}` from `{Self}`")]
    pub trait Sub<Rhs = Self> {
        type Output;
        fn sub(self, rhs: Rhs) -> Self::Output;
    }
    #[diagnostic::on_unimplemented(message = "cannot multiply `{Self}` by `{Rhs}`")]
    pub trait Mul<Rhs = Self> {
        type Output;
        fn mul(self, rhs: Rhs) -> Self::Output;
    }
    #[diagnostic::on_unimplemented(message = "cannot divide `{Self}` by `{Rhs}`")]
    pub trait Div<Rhs = Self> {
        type Output;
        fn div(self, rhs: Rhs) -> Self::Output;
    }
    #[diagnostic::on_unimplemented(message = "cannot calculate the remainder of `{Self}` divided by `{Rhs}`")]
    pub trait Rem<Rhs = Self> {
        type Output;
        fn rem(self, rhs: Rhs) -> Self::Output;
    }
    #[diagnostic::on_unimplemented(message = "no implementation for `{Self} & {Rhs}`")]
    pub trait BitAnd<Rhs = Self> {
        type Output;
        fn bitand(self, rhs: Rhs) -> Self::Output;
    }
    #[diagnostic::on_unimplemented(message = "no implementation for `{Self} | {Rhs}`")]
    pub trait BitOr<Rhs = Self> {
        type Output;
        fn bitor(self, rhs: Rhs) -> Self::Output;
    }
    #[diagnostic::on_unimplemented(message = "no implementation for `{Self} ^ {Rhs}`")]
    pub trait BitXor<Rhs = Self> {
        type Output;
        fn bitxor(self, rhs: Rhs) -> Self::Output;
    }
    #[diagnostic::on_unimplemented(message = "no implementation for `{Self} << {Rhs}`")]
    pub trait Shl<Rhs = Self> {
        type Output;
        fn shl(self, rhs: Rhs) -> Self::Output;
    }
    #[diagnostic::on_unimplemented(message = "no implementation for `{Self} >> {Rhs}`")]
    pub trait Shr<Rhs = Self> {
        type Output;
        fn shr(self, rhs: Rhs) -> Self::Output;
    }
    pub trait Not {
        type Output;
        fn not(self) -> Self::Output;
    }
    pub trait Neg {
        type Output;
        fn neg(self) -> Self::Output;
    }
    #[diagnostic::on_unimplemented(message = "cannot add-assign `{Rhs}` to `{Self}`")]
    pub trait AddAssign<Rhs = Self> {
        fn add_assign(&mut self, rhs: Rhs);
    }
    #[diagnostic::on_unimplemented(message = "cannot subtract-assign `{Rhs}` from `{Self}`")]
    pub trait SubAssign<Rhs = Self> {
        fn sub_assign(&mut self, rhs: Rhs);
    }
    #[diagnostic::on_unimplemented(message = "cannot multiply-assign `{Self}` by `{Rhs}`")]
    pub trait MulAssign<Rhs = Self> {
        fn mul_assign(&mut self, rhs: Rhs);
    }
    #[diagnostic::on_unimplemented(message = "cannot divide-assign `{Self}` by `{Rhs}`")]
    pub trait DivAssign<Rhs = Self> {
        fn div_assign(&mut self, rhs: Rhs);
    }
    #[diagnostic::on_unimplemented(message = "cannot calculate and assign the remainder of `{Self}` divided by `{Rhs}`")]
    pub trait RemAssign<Rhs = Self> {
        fn rem_assign(&mut self, rhs: Rhs);
    }
    #[diagnostic::on_unimplemented(message = "no implementation for `{Self} &= {Rhs}`")]
    pub trait BitAndAssign<Rhs = Self> {
        fn bitand_assign(&mut self, rhs: Rhs);
    }
    #[diagnostic::on_unimplemented(message = "no implementation for `{Self} |= {Rhs}`")]
    pub trait BitOrAssign<Rhs = Self> {
        fn bitor_assign(&mut self, rhs: Rhs);
    }
    #[diagnostic::on_unimplemented(message = "no implementation for `{Self} ^= {Rhs}`")]
    pub trait BitXorAssign<Rhs = Self> {
        fn bitxor_assign(&mut self, rhs: Rhs);
    }
    #[diagnostic::on_unimplemented(message = "no implementation for `{Self} <<= {Rhs}`")]
    pub trait ShlAssign<Rhs = Self> {
        fn shl_assign(&mut self, rhs: Rhs);
    }
    #[diagnostic::on_unimplemented(message = "no implementation for `{Self} >>= {Rhs}`")]
    pub trait ShrAssign<Rhs = Self> {
        fn shr_assign(&mut self, rhs: Rhs);
    }

    /// A binary operator of primitive types, by value and by reference, and its assignment.
    macro_rules! __operator {
        ($Op:ident $op:ident $sym:tt $Assign:ident $assign:ident $asg:tt: $($t:ty)+) => {
            $(
                impl $Op for $t {
                    type Output = $t;
                    #[inline]
                    #[rustc_inherit_overflow_checks]
                    #[track_caller]
                    fn $op(self, rhs: $t) -> $t { self $sym rhs }
                }
                impl $Op<&$t> for $t {
                    type Output = $t;
                    #[inline]
                    #[rustc_inherit_overflow_checks]
                    #[track_caller]
                    fn $op(self, rhs: &$t) -> $t { self $sym *rhs }
                }
                impl $Op<$t> for &$t {
                    type Output = $t;
                    #[inline]
                    #[rustc_inherit_overflow_checks]
                    #[track_caller]
                    fn $op(self, rhs: $t) -> $t { *self $sym rhs }
                }
                impl $Op<&$t> for &$t {
                    type Output = $t;
                    #[inline]
                    #[rustc_inherit_overflow_checks]
                    #[track_caller]
                    fn $op(self, rhs: &$t) -> $t { *self $sym *rhs }
                }
                impl $Assign for $t {
                    #[inline]
                    #[rustc_inherit_overflow_checks]
                    #[track_caller]
                    fn $assign(&mut self, rhs: $t) { *self $asg rhs; }
                }
                impl $Assign<&$t> for $t {
                    #[inline]
                    #[rustc_inherit_overflow_checks]
                    #[track_caller]
                    fn $assign(&mut self, rhs: &$t) { *self $asg *rhs; }
                }
            )+
        };
    }
    __operator!(Add add + AddAssign add_assign +=:
        i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64);
    __operator!(Sub sub - SubAssign sub_assign -=:
        i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64);
    __operator!(Mul mul * MulAssign mul_assign *=:
        i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64);
    __operator!(Div div / DivAssign div_assign /=:
        i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64);
    __operator!(Rem rem % RemAssign rem_assign %=:
        i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64);
    __operator!(BitAnd bitand & BitAndAssign bitand_assign &=:
        i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize bool);
    __operator!(BitOr bitor | BitOrAssign bitor_assign |=:
        i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize bool);
    __operator!(BitXor bitxor ^ BitXorAssign bitxor_assign ^=:
        i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize bool);

    /// The types of the right operand of a shift: every integer type and a reference to one.
    pub trait __ShiftCount: Copy {
        /// The count with its low bits kept. One that is out of the range of `u32` stays larger
        /// than the width of every type.
        fn __count(self) -> u32;
    }
    impl<N: __ShiftCount> __ShiftCount for &N {
        #[inline]
        fn __count(self) -> u32 { (*self).__count() }
    }

    macro_rules! __shifts {
        ($($t:ty)+) => {
            $(
                impl __ShiftCount for $t {
                    #[inline]
                    fn __count(self) -> u32 {
                        let low = self as u32;
                        if low as $t == self { low } else { low | 1 << 31 }
                    }
                }
                impl<N: __ShiftCount> Shl<N> for $t {
                    type Output = $t;
                    #[inline]
                    #[rustc_inherit_overflow_checks]
                    #[track_caller]
                    fn shl(self, rhs: N) -> $t { self << rhs.__count() }
                }
                impl<N: __ShiftCount> Shl<N> for &$t {
                    type Output = $t;
                    #[inline]
                    #[rustc_inherit_overflow_checks]
                    #[track_caller]
                    fn shl(self, rhs: N) -> $t { *self << rhs.__count() }
                }
                impl<N: __ShiftCount> Shr<N> for $t {
                    type Output = $t;
                    #[inline]
                    #[rustc_inherit_overflow_checks]
                    #[track_caller]
                    fn shr(self, rhs: N) -> $t { self >> rhs.__count() }
                }
                impl<N: __ShiftCount> Shr<N> for &$t {
                    type Output = $t;
                    #[inline]
                    #[rustc_inherit_overflow_checks]
                    #[track_caller]
                    fn shr(self, rhs: N) -> $t { *self >> rhs.__count() }
                }
                impl<N: __ShiftCount> ShlAssign<N> for $t {
                    #[inline]
                    #[rustc_inherit_overflow_checks]
                    #[track_caller]
                    fn shl_assign(&mut self, rhs: N) { *self <<= rhs.__count(); }
                }
                impl<N: __ShiftCount> ShrAssign<N> for $t {
                    #[inline]
                    #[rustc_inherit_overflow_checks]
                    #[track_caller]
                    fn shr_assign(&mut self, rhs: N) { *self >>= rhs.__count(); }
                }
            )+
        };
    }
    __shifts!(i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize);

    macro_rules! __unary_operator {
        ($Op:ident $op:ident $sym:tt: $($t:ty)+) => {
            $(
                impl $Op for $t {
                    type Output = $t;
                    #[inline]
                    #[rustc_inherit_overflow_checks]
                    #[track_caller]
                    fn $op(self) -> $t { $sym self }
                }
                impl $Op for &$t {
                    type Output = $t;
                    #[inline]
                    #[rustc_inherit_overflow_checks]
                    fn $op(self) -> $t { $sym *self }
                }
            )+
        };
    }
    __unary_operator!(Neg neg -: i8 i16 i32 i64 i128 isize f32 f64);
    __unary_operator!(Not not !: i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize bool);

    pub trait Drop {
        fn drop(&mut self);
    }

    /// Holds for pointers that can be made to point to an unsized type. The compiler implements
    /// it for references and raw pointers.
    #[unstable(feature = "coerce_unsized")]
    pub trait CoerceUnsized<T: ?Sized>: Sized {}

    pub trait Deref {
        type Target: ?Sized;
        fn deref(&self) -> &Self::Target;
    }

    pub trait DerefMut: Deref {
        fn deref_mut(&mut self) -> &mut Self::Target;
    }

    /// The pointers in the type of `self` can be of these types.
    #[unstable(feature = "legacy_receiver_trait")]
    pub trait LegacyReceiver: crate::marker::PointeeSized {}

    impl<T: ?Sized> LegacyReceiver for &T {}
    impl<T: ?Sized> LegacyReceiver for &mut T {}

    /// Patterns look through pointers of these types.
    ///
    /// # Safety
    /// `deref` and `deref_mut` have no effects, do not panic, and always return the same place.
    #[unstable(feature = "deref_pure_trait")]
    pub unsafe trait DerefPure: crate::marker::PointeeSized {}

    unsafe impl<T: ?Sized> DerefPure for &T {}
    unsafe impl<T: ?Sized> DerefPure for &mut T {}

    #[diagnostic::on_unimplemented(message = "the type `{Self}` cannot be indexed by `{Idx}`")]
    pub trait Index<Idx: ?Sized> {
        type Output: ?Sized;
        #[track_caller]
        fn index(&self, index: Idx) -> &Self::Output;
    }

    #[diagnostic::on_unimplemented(message = "the type `{Self}` cannot be mutably indexed by `{Idx}`")]
    pub trait IndexMut<Idx: ?Sized>: Index<Idx> {
        #[track_caller]
        fn index_mut(&mut self, index: Idx) -> &mut Self::Output;
    }

    pub use crate::__range::{
        Bound, IntoBounds, OneSidedRange, OneSidedRangeBound, Range, RangeBounds, RangeFrom, RangeFull,
        RangeInclusive, RangeTo, RangeToInclusive,
    };

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub enum ControlFlow<B, C = ()> {
        Continue(C),
        Break(B),
    }

    impl<B, C> ControlFlow<B, C> {
        #[inline]
        pub const fn is_break(&self) -> bool {
            matches!(self, ControlFlow::Break(_))
        }
        #[inline]
        pub const fn is_continue(&self) -> bool {
            matches!(self, ControlFlow::Continue(_))
        }
        #[inline]
        #[rustc_const_unstable(feature = "const_control_flow")]
        pub const fn break_value(self) -> crate::option::Option<B> {
            match self {
                ControlFlow::Break(b) => crate::option::Option::Some(b),
                ControlFlow::Continue(_) => crate::option::Option::None,
            }
        }
        #[inline]
        #[rustc_const_unstable(feature = "const_control_flow")]
        pub const fn continue_value(self) -> crate::option::Option<C> {
            match self {
                ControlFlow::Continue(c) => crate::option::Option::Some(c),
                ControlFlow::Break(_) => crate::option::Option::None,
            }
        }
        #[inline]
        #[rustc_const_unstable(feature = "const_control_flow")]
        pub const fn map_break<T, F: crate::ops::FnOnce(B) -> T>(self, f: F) -> ControlFlow<T, C> {
            match self {
                ControlFlow::Continue(c) => ControlFlow::Continue(c),
                ControlFlow::Break(b) => ControlFlow::Break(f(b)),
            }
        }
        #[inline]
        #[rustc_const_unstable(feature = "const_control_flow")]
        pub const fn map_continue<T, F: crate::ops::FnOnce(C) -> T>(self, f: F) -> ControlFlow<B, T> {
            match self {
                ControlFlow::Continue(c) => ControlFlow::Continue(f(c)),
                ControlFlow::Break(b) => ControlFlow::Break(b),
            }
        }
    }
    impl<T> ControlFlow<T, T> {
        #[inline]
        #[unstable(feature = "control_flow_into_value")]
        pub const fn into_value(self) -> T {
            match self {
                ControlFlow::Continue(x) | ControlFlow::Break(x) => x,
            }
        }
    }

    #[unstable(feature = "try_trait_v2_yeet")]
    pub struct Yeet<T>(pub T);

    const impl<T> FromResidual<Yeet<()>> for crate::option::Option<T> {
        fn from_residual(_: Yeet<()>) -> Self {
            crate::option::Option::None
        }
    }

    const impl<T, E, F: crate::convert::From<E>> FromResidual<Yeet<E>>
        for crate::result::Result<T, F>
    {
        fn from_residual(residual: Yeet<E>) -> Self {
            crate::result::Result::Err(crate::convert::From::from(residual.0))
        }
    }

    #[unstable(feature = "try_trait_v2")]
    pub trait FromResidual<R = <Self as Try>::Residual> {
        #[unstable(feature = "try_trait_v2")]
        fn from_residual(residual: R) -> Self;
    }

    #[unstable(feature = "try_trait_v2_residual")]
    pub trait Residual<O>: Sized {
        type TryType: Try<Output = O, Residual = Self>;
    }

    /// Calls that give futures. The compiler implements the three traits for async closures, and
    /// for functions, closures, and pointers to them whose result is a future.
    pub trait AsyncFnOnce<Args> {
        #[unstable(feature = "async_fn_traits")]
        type CallOnceFuture: crate::future::Future<Output = Self::Output>;
        #[unstable(feature = "async_fn_traits")]
        type Output;
        #[unstable(feature = "async_fn_traits")]
        extern "rust-call" fn async_call_once(self, args: Args) -> Self::CallOnceFuture;
    }
    pub trait AsyncFnMut<Args>: AsyncFnOnce<Args> {
        #[unstable(feature = "async_fn_traits")]
        type CallRefFuture<'a>: crate::future::Future<Output = Self::Output>
        where
            Self: 'a;
        #[unstable(feature = "async_fn_traits")]
        extern "rust-call" fn async_call_mut(&mut self, args: Args) -> Self::CallRefFuture<'_>;
    }
    pub trait AsyncFn<Args>: AsyncFnMut<Args> {
        #[unstable(feature = "async_fn_traits")]
        extern "rust-call" fn async_call(&self, args: Args) -> Self::CallRefFuture<'_>;
    }

    /// Calls that take ownership of the callee. The compiler implements the three traits for
    /// functions, closures, and pointers to them.
    #[diagnostic::on_unimplemented(message = "expected `{this:resolved}` signature, found `{Self}`")]
    pub trait FnOnce<Args> {
        type Output;
        #[unstable(feature = "fn_traits")]
        extern "rust-call" fn call_once(self, args: Args) -> Self::Output;
    }

    #[diagnostic::on_unimplemented(message = "expected `{this:resolved}` signature, found `{Self}`")]
    pub trait FnMut<Args>: FnOnce<Args> {
        #[unstable(feature = "fn_traits")]
        extern "rust-call" fn call_mut(&mut self, args: Args) -> Self::Output;
    }

    #[diagnostic::on_unimplemented(message = "expected `{this:resolved}` signature, found `{Self}`")]
    pub trait Fn<Args>: FnMut<Args> {
        #[unstable(feature = "fn_traits")]
        extern "rust-call" fn call(&self, args: Args) -> Self::Output;
    }

    /// Holds for function pointer types only. The compiler decides it.
    #[unstable(feature = "fn_static")]
    #[rustc_deny_explicit_impl]
    pub trait FnPtr: crate::marker::Copy {
        #[inline]
        #[unstable(feature = "fn_static")]
        fn addr(self) -> usize {
            unsafe { crate::mem::transmute_copy::<Self, usize>(&self) }
        }
    }

    #[unstable(feature = "try_trait_v2")]
    pub trait Try: FromResidual {
        type Output;
        type Residual;
        #[unstable(feature = "try_trait_v2")]
        fn from_output(output: Self::Output) -> Self;
        #[unstable(feature = "try_trait_v2")]
        fn branch(self) -> ControlFlow<Self::Residual, Self::Output>;
    }

    impl<T> FromResidual<crate::option::Option<crate::convert::Infallible>> for crate::option::Option<T> {
        #[inline]
        fn from_residual(_r: crate::option::Option<crate::convert::Infallible>) -> crate::option::Option<T> {
            crate::option::Option::None
        }
    }

    const impl<T> Try for crate::option::Option<T> {
        type Output = T;
        type Residual = crate::option::Option<crate::convert::Infallible>;
        fn from_output(output: T) -> crate::option::Option<T> {
            crate::option::Option::Some(output)
        }
        fn branch(self) -> ControlFlow<crate::option::Option<crate::convert::Infallible>, T> {
            match self {
                crate::option::Option::Some(v) => ControlFlow::Continue(v),
                crate::option::Option::None => ControlFlow::Break(crate::option::Option::None),
            }
        }
    }

    impl<T, E, F: crate::convert::From<E>> FromResidual<crate::result::Result<crate::convert::Infallible, E>> for crate::result::Result<T, F> {
        #[inline]
        fn from_residual(r: crate::result::Result<crate::convert::Infallible, E>) -> crate::result::Result<T, F> {
            match r {
                crate::result::Result::Err(e) => crate::result::Result::Err(crate::convert::From::from(e)),
                crate::result::Result::Ok(inf) => match inf {},
            }
        }
    }

    const impl<T, E> Try for crate::result::Result<T, E> {
        type Output = T;
        type Residual = crate::result::Result<crate::convert::Infallible, E>;
        fn from_output(output: T) -> crate::result::Result<T, E> {
            crate::result::Result::Ok(output)
        }
        fn branch(self) -> ControlFlow<crate::result::Result<crate::convert::Infallible, E>, T> {
            match self {
                crate::result::Result::Ok(v) => ControlFlow::Continue(v),
                crate::result::Result::Err(e) => ControlFlow::Break(crate::result::Result::Err(e)),
            }
        }
    }

    impl<B, C> FromResidual<ControlFlow<B, crate::convert::Infallible>> for ControlFlow<B, C> {
        #[inline]
        fn from_residual(r: ControlFlow<B, crate::convert::Infallible>) -> ControlFlow<B, C> {
            match r {
                ControlFlow::Break(b) => ControlFlow::Break(b),
                ControlFlow::Continue(inf) => match inf {},
            }
        }
    }

    const impl<B, C> Try for ControlFlow<B, C> {
        type Output = C;
        type Residual = ControlFlow<B, crate::convert::Infallible>;
        #[inline]
        fn from_output(output: C) -> ControlFlow<B, C> {
            ControlFlow::Continue(output)
        }
        #[inline]
        fn branch(self) -> ControlFlow<ControlFlow<B, crate::convert::Infallible>, C> {
            match self {
                ControlFlow::Continue(c) => ControlFlow::Continue(c),
                ControlFlow::Break(b) => ControlFlow::Break(ControlFlow::Break(b)),
            }
        }
    }

    impl<O> Residual<O> for crate::option::Option<crate::convert::Infallible> {
        type TryType = crate::option::Option<O>;
    }

    impl<O, E> Residual<O> for crate::result::Result<crate::convert::Infallible, E> {
        type TryType = crate::result::Result<O, E>;
    }

    impl<B, O> Residual<O> for ControlFlow<B, crate::convert::Infallible> {
        type TryType = ControlFlow<B, O>;
    }

    const impl<T: ?Sized> Deref for &T {
        type Target = T;
        #[inline]
        fn deref(&self) -> &T { *self }
    }
    const impl<T: ?Sized> Deref for &mut T {
        type Target = T;
        #[inline]
        fn deref(&self) -> &T { *self }
    }
    impl<T: ?Sized> !DerefMut for &T {}
    const impl<T: ?Sized> DerefMut for &mut T {
        #[inline]
        fn deref_mut(&mut self) -> &mut T { *self }
    }

}

pub mod __fmath {
    unsafe extern "C" {
        #[link_name = "round"] fn c_round(x: f64) -> f64;
        #[link_name = "roundf"] fn c_roundf(x: f32) -> f32;
        #[link_name = "pow"] fn c_pow(x: f64, y: f64) -> f64;
        #[link_name = "powf"] fn c_powf(x: f32, y: f32) -> f32;
        #[link_name = "exp"] fn c_exp(x: f64) -> f64;
        #[link_name = "expf"] fn c_expf(x: f32) -> f32;
        #[link_name = "log"] fn c_log(x: f64) -> f64;
        #[link_name = "logf"] fn c_logf(x: f32) -> f32;
        #[link_name = "log2"] fn c_log2(x: f64) -> f64;
        #[link_name = "log2f"] fn c_log2f(x: f32) -> f32;
        #[link_name = "log10"] fn c_log10(x: f64) -> f64;
        #[link_name = "log10f"] fn c_log10f(x: f32) -> f32;
        #[link_name = "sin"] fn c_sin(x: f64) -> f64;
        #[link_name = "sinf"] fn c_sinf(x: f32) -> f32;
        #[link_name = "cos"] fn c_cos(x: f64) -> f64;
        #[link_name = "cosf"] fn c_cosf(x: f32) -> f32;
        #[link_name = "tan"] fn c_tan(x: f64) -> f64;
        #[link_name = "tanf"] fn c_tanf(x: f32) -> f32;
        #[link_name = "asin"] fn c_asin(x: f64) -> f64;
        #[link_name = "asinf"] fn c_asinf(x: f32) -> f32;
        #[link_name = "acos"] fn c_acos(x: f64) -> f64;
        #[link_name = "acosf"] fn c_acosf(x: f32) -> f32;
        #[link_name = "atan"] fn c_atan(x: f64) -> f64;
        #[link_name = "atanf"] fn c_atanf(x: f32) -> f32;
        #[link_name = "atan2"] fn c_atan2(y: f64, x: f64) -> f64;
        #[link_name = "atan2f"] fn c_atan2f(y: f32, x: f32) -> f32;
        #[link_name = "sinh"] fn c_sinh(x: f64) -> f64;
        #[link_name = "sinhf"] fn c_sinhf(x: f32) -> f32;
        #[link_name = "cosh"] fn c_cosh(x: f64) -> f64;
        #[link_name = "coshf"] fn c_coshf(x: f32) -> f32;
        #[link_name = "tanh"] fn c_tanh(x: f64) -> f64;
        #[link_name = "tanhf"] fn c_tanhf(x: f32) -> f32;
        #[link_name = "asinh"] fn c_asinh(x: f64) -> f64;
        #[link_name = "asinhf"] fn c_asinhf(x: f32) -> f32;
        #[link_name = "acosh"] fn c_acosh(x: f64) -> f64;
        #[link_name = "acoshf"] fn c_acoshf(x: f32) -> f32;
        #[link_name = "atanh"] fn c_atanh(x: f64) -> f64;
        #[link_name = "atanhf"] fn c_atanhf(x: f32) -> f32;
        #[link_name = "cbrt"] fn c_cbrt(x: f64) -> f64;
        #[link_name = "cbrtf"] fn c_cbrtf(x: f32) -> f32;
        #[link_name = "hypot"] fn c_hypot(x: f64, y: f64) -> f64;
        #[link_name = "hypotf"] fn c_hypotf(x: f32, y: f32) -> f32;
        #[link_name = "exp2"] fn c_exp2(x: f64) -> f64;
        #[link_name = "exp2f"] fn c_exp2f(x: f32) -> f32;
        #[link_name = "expm1"] fn c_expm1(x: f64) -> f64;
        #[link_name = "expm1f"] fn c_expm1f(x: f32) -> f32;
        #[link_name = "log1p"] fn c_log1p(x: f64) -> f64;
        #[link_name = "log1pf"] fn c_log1pf(x: f32) -> f32;
        #[link_name = "fma"] fn c_fma(x: f64, y: f64, z: f64) -> f64;
        #[link_name = "fmaf"] fn c_fmaf(x: f32, y: f32, z: f32) -> f32;
        #[link_name = "rint"] fn c_rint(x: f64) -> f64;
        #[link_name = "rintf"] fn c_rintf(x: f32) -> f32;
    }
    #[inline] pub fn round(x: f64) -> f64 { unsafe { c_round(x) } }
    #[inline] pub fn roundf(x: f32) -> f32 { unsafe { c_roundf(x) } }
    #[inline] pub fn rint(x: f64) -> f64 { unsafe { c_rint(x) } }
    #[inline] pub fn rintf(x: f32) -> f32 { unsafe { c_rintf(x) } }
    #[inline] pub fn pow(x: f64, y: f64) -> f64 { unsafe { c_pow(x, y) } }
    #[inline] pub fn powf(x: f32, y: f32) -> f32 { unsafe { c_powf(x, y) } }
    #[inline] pub fn exp(x: f64) -> f64 { unsafe { c_exp(x) } }
    #[inline] pub fn expf(x: f32) -> f32 { unsafe { c_expf(x) } }
    #[inline] pub fn log(x: f64) -> f64 { unsafe { c_log(x) } }
    #[inline] pub fn logf(x: f32) -> f32 { unsafe { c_logf(x) } }
    #[inline] pub fn log2(x: f64) -> f64 { unsafe { c_log2(x) } }
    #[inline] pub fn log2f(x: f32) -> f32 { unsafe { c_log2f(x) } }
    #[inline] pub fn log10(x: f64) -> f64 { unsafe { c_log10(x) } }
    #[inline] pub fn log10f(x: f32) -> f32 { unsafe { c_log10f(x) } }
    #[inline] pub fn sin(x: f64) -> f64 { unsafe { c_sin(x) } }
    #[inline] pub fn sinf(x: f32) -> f32 { unsafe { c_sinf(x) } }
    #[inline] pub fn cos(x: f64) -> f64 { unsafe { c_cos(x) } }
    #[inline] pub fn cosf(x: f32) -> f32 { unsafe { c_cosf(x) } }
    #[inline] pub fn tan(x: f64) -> f64 { unsafe { c_tan(x) } }
    #[inline] pub fn tanf(x: f32) -> f32 { unsafe { c_tanf(x) } }
    #[inline] pub fn asin(x: f64) -> f64 { unsafe { c_asin(x) } }
    #[inline] pub fn asinf(x: f32) -> f32 { unsafe { c_asinf(x) } }
    #[inline] pub fn acos(x: f64) -> f64 { unsafe { c_acos(x) } }
    #[inline] pub fn acosf(x: f32) -> f32 { unsafe { c_acosf(x) } }
    #[inline] pub fn atan(x: f64) -> f64 { unsafe { c_atan(x) } }
    #[inline] pub fn atanf(x: f32) -> f32 { unsafe { c_atanf(x) } }
    #[inline] pub fn atan2(y: f64, x: f64) -> f64 { unsafe { c_atan2(y, x) } }
    #[inline] pub fn atan2f(y: f32, x: f32) -> f32 { unsafe { c_atan2f(y, x) } }
    #[inline] pub fn sinh(x: f64) -> f64 { unsafe { c_sinh(x) } }
    #[inline] pub fn sinhf(x: f32) -> f32 { unsafe { c_sinhf(x) } }
    #[inline] pub fn cosh(x: f64) -> f64 { unsafe { c_cosh(x) } }
    #[inline] pub fn coshf(x: f32) -> f32 { unsafe { c_coshf(x) } }
    #[inline] pub fn tanh(x: f64) -> f64 { unsafe { c_tanh(x) } }
    #[inline] pub fn tanhf(x: f32) -> f32 { unsafe { c_tanhf(x) } }
    #[inline] pub fn asinh(x: f64) -> f64 { unsafe { c_asinh(x) } }
    #[inline] pub fn asinhf(x: f32) -> f32 { unsafe { c_asinhf(x) } }
    #[inline] pub fn acosh(x: f64) -> f64 { unsafe { c_acosh(x) } }
    #[inline] pub fn acoshf(x: f32) -> f32 { unsafe { c_acoshf(x) } }
    #[inline] pub fn atanh(x: f64) -> f64 { unsafe { c_atanh(x) } }
    #[inline] pub fn atanhf(x: f32) -> f32 { unsafe { c_atanhf(x) } }
    #[inline] pub fn cbrt(x: f64) -> f64 { unsafe { c_cbrt(x) } }
    #[inline] pub fn cbrtf(x: f32) -> f32 { unsafe { c_cbrtf(x) } }
    #[inline] pub fn hypot(x: f64, y: f64) -> f64 { unsafe { c_hypot(x, y) } }
    #[inline] pub fn hypotf(x: f32, y: f32) -> f32 { unsafe { c_hypotf(x, y) } }
    #[inline] pub fn exp2(x: f64) -> f64 { unsafe { c_exp2(x) } }
    #[inline] pub fn exp2f(x: f32) -> f32 { unsafe { c_exp2f(x) } }
    #[inline] pub fn expm1(x: f64) -> f64 { unsafe { c_expm1(x) } }
    #[inline] pub fn expm1f(x: f32) -> f32 { unsafe { c_expm1f(x) } }
    #[inline] pub fn log1p(x: f64) -> f64 { unsafe { c_log1p(x) } }
    #[inline] pub fn log1pf(x: f32) -> f32 { unsafe { c_log1pf(x) } }
    #[inline] pub fn fma(x: f64, y: f64, z: f64) -> f64 { unsafe { c_fma(x, y, z) } }
    #[inline] pub fn fmaf(x: f32, y: f32, z: f32) -> f32 { unsafe { c_fmaf(x, y, z) } }
    #[inline] pub fn sin_cos_f64(x: f64) -> (f64, f64) { unsafe { (c_sin(x), c_cos(x)) } }
    #[inline] pub fn sin_cos_f32(x: f32) -> (f32, f32) { unsafe { (c_sinf(x), c_cosf(x)) } }
    #[inline] pub fn rem_euclid_f64(a: f64, b: f64) -> f64 {
        let r = a % b;
        if r < 0.0 { r + b.abs() } else { r }
    }
    #[inline] pub fn rem_euclid_f32(a: f32, b: f32) -> f32 {
        let r = a % b;
        if r < 0.0 { r + b.abs() } else { r }
    }
    #[inline] pub fn div_euclid_f64(a: f64, b: f64) -> f64 {
        let q = (a / b).trunc();
        if a % b < 0.0 {
            if b > 0.0 { q - 1.0 } else { q + 1.0 }
        } else {
            q
        }
    }
    #[inline] pub fn div_euclid_f32(a: f32, b: f32) -> f32 {
        let q = (a / b).trunc();
        if a % b < 0.0 {
            if b > 0.0 { q - 1.0 } else { q + 1.0 }
        } else {
            q
        }
    }
    pub fn powi_f64(mut base: f64, exp: i32) -> f64 {
        let mut n: i64 = exp as i64;
        if n < 0 {
            base = 1.0 / base;
            n = -n;
        }
        let mut acc: f64 = 1.0;
        while n > 0 {
            if (n & 1) != 0 { acc = acc * base; }
            base = base * base;
            n >>= 1;
        }
        acc
    }
    pub fn powi_f32(mut base: f32, exp: i32) -> f32 {
        let mut n: i64 = exp as i64;
        if n < 0 {
            base = 1.0 / base;
            n = -n;
        }
        let mut acc: f32 = 1.0;
        while n > 0 {
            if (n & 1) != 0 { acc = acc * base; }
            base = base * base;
            n >>= 1;
        }
        acc
    }
    #[inline] pub fn midpoint_f64(a: f64, b: f64) -> f64 {
        let lo: f64 = 4.450147717014403e-308;
        let hi: f64 = 8.988465674311579e+307;
        let aa = a.abs();
        let ba = b.abs();
        if aa <= hi && ba <= hi {
            (a + b) * 0.5
        } else if aa < lo {
            a + (b * 0.5)
        } else if ba < lo {
            (a * 0.5) + b
        } else {
            (a * 0.5) + (b * 0.5)
        }
    }
    #[inline] pub fn midpoint_f32(a: f32, b: f32) -> f32 {
        let lo: f32 = 2.3509887e-38;
        let hi: f32 = 1.7014117e+38;
        let aa = a.abs();
        let ba = b.abs();
        if aa <= hi && ba <= hi {
            (a + b) * 0.5
        } else if aa < lo {
            a + (b * 0.5)
        } else if ba < lo {
            (a * 0.5) + b
        } else {
            (a * 0.5) + (b * 0.5)
        }
    }
}

pub mod num {
    use crate::result::Result;

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub enum FpCategory {
        Nan,
        Infinite,
        Zero,
        Subnormal,
        Normal,
    }

    pub(crate) fn classify_f32(x: f32) -> FpCategory {
        let bits = x.to_bits();
        let exp = (bits >> 23) & 0xff;
        let mant = bits & 0x7f_ffff;
        if exp == 0 {
            if mant == 0 { FpCategory::Zero } else { FpCategory::Subnormal }
        } else if exp == 0xff {
            if mant == 0 { FpCategory::Infinite } else { FpCategory::Nan }
        } else {
            FpCategory::Normal
        }
    }

    pub(crate) fn classify_f64(x: f64) -> FpCategory {
        let bits = x.to_bits();
        let exp = (bits >> 52) & 0x7ff;
        let mant = bits & 0xf_ffff_ffff_ffff;
        if exp == 0 {
            if mant == 0 { FpCategory::Zero } else { FpCategory::Subnormal }
        } else if exp == 0x7ff {
            if mant == 0 { FpCategory::Infinite } else { FpCategory::Nan }
        } else {
            FpCategory::Normal
        }
    }

    #[non_exhaustive]
    #[derive(Copy, Clone, PartialEq, Eq, Hash, Debug)]
    pub enum IntErrorKind {
        Empty,
        InvalidDigit,
        PosOverflow,
        NegOverflow,
        Zero,
        NotAPowerOfTwo,
    }
    impl IntErrorKind {
        const fn description(&self) -> &'static str {
            match self {
                IntErrorKind::Empty => "cannot parse integer from empty string",
                IntErrorKind::InvalidDigit => "invalid digit found in string",
                IntErrorKind::PosOverflow => "number too large to fit in target type",
                IntErrorKind::NegOverflow => "number too small to fit in target type",
                IntErrorKind::Zero => "number would be zero for non-zero type",
                IntErrorKind::NotAPowerOfTwo => "number is not a power of two",
            }
        }
    }
    #[derive(Clone, PartialEq, Eq, Debug)]
    pub struct ParseIntError {
        pub(crate) kind: IntErrorKind,
    }
    impl ParseIntError {
        pub const fn kind(&self) -> &IntErrorKind { &self.kind }
    }
    impl crate::fmt::Display for ParseIntError {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.pad(self.kind.description())
        }
    }
    impl crate::error::Error for ParseIntError {}
    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct TryFromIntError(pub(crate) IntErrorKind);
    impl TryFromIntError {
        #[unstable(feature = "try_from_int_error_kind")]
        pub const fn kind(&self) -> &IntErrorKind { &self.0 }
        pub(crate) const fn __out_of_range(negative: bool) -> TryFromIntError {
            TryFromIntError(if negative { IntErrorKind::NegOverflow } else { IntErrorKind::PosOverflow })
        }
    }
    impl crate::fmt::Display for TryFromIntError {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.pad(self.0.description())
        }
    }
    impl crate::error::Error for TryFromIntError {}

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    enum FloatErrorKind {
        Empty,
        Invalid,
    }
    #[derive(Clone, PartialEq, Eq, Debug)]
    pub struct ParseFloatError {
        kind: FloatErrorKind,
    }
    impl ParseFloatError {
        pub(crate) const fn __for(text: &str) -> ParseFloatError {
            let kind = if text.is_empty() { FloatErrorKind::Empty } else { FloatErrorKind::Invalid };
            ParseFloatError { kind }
        }
    }
    impl crate::fmt::Display for ParseFloatError {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.pad(match self.kind {
                FloatErrorKind::Empty => "cannot parse float from empty string",
                FloatErrorKind::Invalid => "invalid float literal",
            })
        }
    }
    impl crate::error::Error for ParseFloatError {}

    #[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Copy, Default, Hash)]
    #[repr(transparent)]
    pub struct Wrapping<T>(pub T);

    #[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Copy, Default, Hash)]
    #[repr(transparent)]
    pub struct Saturating<T>(pub T);

    pub use crate::__nonzero::*;

}

impl bool {
    #[rustc_const_unstable(feature = "const_bool")]
    pub const fn ok_or<E>(self, err: E) -> crate::result::Result<(), E> {
        if self { crate::result::Result::Ok(()) } else { crate::result::Result::Err(err) }
    }
    pub const fn ok_or_else<E, F: crate::ops::FnOnce() -> E>(self, err: F) -> crate::result::Result<(), E> {
        if self { crate::result::Result::Ok(()) } else { crate::result::Result::Err(err()) }
    }
}

