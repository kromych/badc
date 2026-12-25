pub mod marker {
    #[diagnostic::on_unimplemented(message = "values of type `{Self}` may or may not have a size")]
    pub trait PointeeSized {}
    impl<T: ?Sized> PointeeSized for T {}
    #[diagnostic::on_unimplemented(message = "the size for values of type `{Self}` cannot be known")]
    pub trait MetaSized: PointeeSized {}
    impl<T: ?Sized> MetaSized for T {}
    #[diagnostic::on_unimplemented(message = "the size for values of type `{Self}` cannot be known at compilation time")]
    pub trait Sized: MetaSized {}
    /// Holds for the types that a pointer to `Self` can be made to point to by adding metadata.
    /// The compiler decides it.
    pub trait Unsize<T: ?Sized> {}
    pub trait Copy: crate::clone::Clone {}
    /// Implemented with `derive(PartialEq)`: the constants of the type can be patterns.
    #[diagnostic::on_unimplemented(message = "the type `{Self}` does not `#[derive(PartialEq)]`")]
    pub trait StructuralPartialEq {}
    /// The type of the discriminants of `Self`. The compiler implements it for every type.
    #[cfg(badc_next)]
    pub use crate::ops::FnPtr;
    #[cfg(badc_next)]
    pub trait DiscriminantKind {
        type Discriminant: crate::clone::Clone
            + Copy
            + crate::fmt::Debug
            + crate::cmp::Eq
            + crate::cmp::PartialEq
            + crate::hash::Hash
            + Send
            + Sync
            + Unpin;
    }
    #[diagnostic::on_unimplemented(message = "`{Self}` cannot be sent between threads safely")]
    pub unsafe auto trait Send {}
    #[diagnostic::on_unimplemented(message = "`{Self}` cannot be shared between threads safely")]
    pub unsafe auto trait Sync {}
    #[diagnostic::on_unimplemented(message = "`{Self}` cannot be unpinned")]
    pub auto trait Unpin {}
    pub struct PhantomData<T: ?Sized>;
    impl<T: ?Sized> crate::marker::Copy for PhantomData<T> {}
    impl<T: ?Sized> crate::clone::Clone for PhantomData<T> {
        fn clone(&self) -> PhantomData<T> { PhantomData }
    }
    const impl<T: ?Sized> crate::default::Default for PhantomData<T> {
        fn default() -> PhantomData<T> { PhantomData }
    }
    impl<T: ?Sized> crate::cmp::PartialEq for PhantomData<T> {
        fn eq(&self, _other: &PhantomData<T>) -> bool { true }
    }
    impl<T: ?Sized> crate::cmp::Eq for PhantomData<T> {}
    impl<T: ?Sized> crate::cmp::PartialOrd for PhantomData<T> {
        fn partial_cmp(&self, _other: &PhantomData<T>) -> crate::option::Option<crate::cmp::Ordering> {
            crate::option::Option::Some(crate::cmp::Ordering::Equal)
        }
    }
    impl<T: ?Sized> crate::cmp::Ord for PhantomData<T> {
        fn cmp(&self, _other: &PhantomData<T>) -> crate::cmp::Ordering {
            crate::cmp::Ordering::Equal
        }
    }
    impl<T: ?Sized> crate::fmt::Debug for PhantomData<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("PhantomData<")?;
            f.write_str(crate::any::type_name::<T>())?;
            f.write_str(">")
        }
    }
    impl<T: ?Sized> crate::hash::Hash for PhantomData<T> {
        fn hash<H: crate::hash::Hasher>(&self, _state: &mut H) {}
    }
    #[derive(Copy, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
    pub struct PhantomPinned;
}

pub mod cmp {
    use crate::borrow::Cow;
    use crate::option::Option;
    use crate::vec::Vec;

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
    #[repr(i8)]
    pub enum Ordering {
        Less = -1,
        Equal = 0,
        Greater = 1,
    }

    impl Ordering {
        #[inline]
        pub const fn is_eq(self) -> bool {
            match self {
                Ordering::Equal => true,
                _ => false,
            }
        }
        #[inline]
        pub const fn is_ne(self) -> bool {
            !self.is_eq()
        }
        #[inline]
        pub const fn is_lt(self) -> bool {
            match self {
                Ordering::Less => true,
                _ => false,
            }
        }
        #[inline]
        pub const fn is_le(self) -> bool {
            match self {
                Ordering::Greater => false,
                _ => true,
            }
        }
        #[inline]
        pub const fn is_gt(self) -> bool {
            match self {
                Ordering::Greater => true,
                _ => false,
            }
        }
        #[inline]
        pub const fn is_ge(self) -> bool {
            match self {
                Ordering::Less => false,
                _ => true,
            }
        }
        #[inline]
        pub const fn reverse(self) -> Ordering {
            match self {
                Ordering::Less => Ordering::Greater,
                Ordering::Equal => Ordering::Equal,
                Ordering::Greater => Ordering::Less,
            }
        }
        #[inline]
        pub const fn then(self, other: Ordering) -> Ordering {
            match self {
                Ordering::Equal => other,
                _ => self,
            }
        }
        #[inline]
        pub const fn then_with<F: FnOnce() -> Ordering>(self, f: F) -> Ordering {
            match self {
                Ordering::Equal => f(),
                _ => self,
            }
        }
    }

    #[diagnostic::on_unimplemented(message = "can't compare `{Self}` with `{Rhs}`")]
    pub trait PartialEq<Rhs = Self> {
        fn eq(&self, other: &Rhs) -> bool;
        fn ne(&self, other: &Rhs) -> bool {
            !<Self as PartialEq<Rhs>>::eq(self, other)
        }
    }

    pub trait Eq: PartialEq<Self> {}

    #[diagnostic::on_unimplemented(message = "can't compare `{Self}` with `{Rhs}`")]
    pub trait PartialOrd<Rhs = Self>: PartialEq<Rhs> {
        fn partial_cmp(&self, other: &Rhs) -> Option<Ordering>;
        fn lt(&self, other: &Rhs) -> bool {
            match self.partial_cmp(other) {
                Option::Some(Ordering::Less) => true,
                _ => false,
            }
        }
        fn le(&self, other: &Rhs) -> bool {
            match self.partial_cmp(other) {
                Option::Some(Ordering::Less) | Option::Some(Ordering::Equal) => true,
                _ => false,
            }
        }
        fn gt(&self, other: &Rhs) -> bool {
            match self.partial_cmp(other) {
                Option::Some(Ordering::Greater) => true,
                _ => false,
            }
        }
        fn ge(&self, other: &Rhs) -> bool {
            match self.partial_cmp(other) {
                Option::Some(Ordering::Greater) | Option::Some(Ordering::Equal) => true,
                _ => false,
            }
        }
    }

    pub trait Ord: Eq + PartialOrd<Self> {
        fn cmp(&self, other: &Self) -> Ordering;
        fn max(self, other: Self) -> Self
        where
            Self: Sized,
        {
            if other < self { self } else { other }
        }
        fn min(self, other: Self) -> Self
        where
            Self: Sized,
        {
            if other < self { other } else { self }
        }
        fn clamp(self, min: Self, max: Self) -> Self
        where
            Self: Sized,
        {
            assert!(min <= max);
            if self < min {
                min
            } else if self > max {
                max
            } else {
                self
            }
        }
    }

    macro_rules! __primitive_eq {
        ($($t:ty)*) => { $(
            const impl PartialEq for $t {
                #[inline]
                fn eq(&self, other: &$t) -> bool { *self == *other }
                #[inline]
                fn ne(&self, other: &$t) -> bool { *self != *other }
            }
        )* };
    }
    __primitive_eq!(bool char i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64);

    macro_rules! __primitive_partial_ord {
        ($($t:ty)* => |$a:ident, $b:ident| $cmp:expr) => { $(
            const impl PartialOrd for $t {
                #[inline]
                fn partial_cmp(&self, other: &$t) -> Option<Ordering> {
                    let ($a, $b) = (self, other);
                    $cmp
                }
                #[inline]
                fn lt(&self, other: &$t) -> bool { *self < *other }
                #[inline]
                fn le(&self, other: &$t) -> bool { *self <= *other }
                #[inline]
                fn gt(&self, other: &$t) -> bool { *self > *other }
                #[inline]
                fn ge(&self, other: &$t) -> bool { *self >= *other }
            }
        )* };
    }
    __primitive_partial_ord!(f32 f64 => |a, b| match (*a <= *b, *a >= *b) {
        (false, false) => Option::None,
        (false, true) => Option::Some(Ordering::Greater),
        (true, false) => Option::Some(Ordering::Less),
        (true, true) => Option::Some(Ordering::Equal),
    });

    macro_rules! __primitive_ord {
        ($($t:ty)*) => { $(
            const impl Eq for $t {}
            __primitive_partial_ord!($t => |a, b| Option::Some(Ord::cmp(a, b)));
            const impl Ord for $t {
                #[inline]
                fn cmp(&self, other: &$t) -> Ordering {
                    if *self < *other {
                        Ordering::Less
                    } else if *self == *other {
                        Ordering::Equal
                    } else {
                        Ordering::Greater
                    }
                }
            }
        )* };
    }
    __primitive_ord!(bool char i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize);

    const impl PartialEq for () { fn eq(&self, _other: &()) -> bool { true } }
    impl Eq for () {}
    const impl PartialOrd for () {
        fn partial_cmp(&self, _other: &()) -> Option<Ordering> { Option::Some(Ordering::Equal) }
    }
    const impl Ord for () { fn cmp(&self, _other: &()) -> Ordering { Ordering::Equal } }

    const impl PartialEq for ! { fn eq(&self, _other: &!) -> bool { match *self {} } }
    const impl Eq for ! {}
    const impl PartialOrd for ! { fn partial_cmp(&self, _other: &!) -> Option<Ordering> { match *self {} } }
    const impl Ord for ! { fn cmp(&self, _other: &!) -> Ordering { match *self {} } }

    /// Forwards the comparison of `$a` with `$b` to `A: $trait<B>`.
    macro_rules! __reference_cmp {
        ($($a:ty, $b:ty;)*) => { $(
            impl<A: PartialEq<B> + ?Sized, B: ?Sized> PartialEq<$b> for $a {
                #[inline]
                fn eq(&self, other: &$b) -> bool { PartialEq::eq(&**self, &**other) }
                #[inline]
                fn ne(&self, other: &$b) -> bool { PartialEq::ne(&**self, &**other) }
            }
        )* };
        (ordered: $($a:ty, $b:ty;)*) => { $(
            impl<A: PartialOrd<B> + ?Sized, B: ?Sized> PartialOrd<$b> for $a {
                #[inline]
                fn partial_cmp(&self, other: &$b) -> Option<Ordering> {
                    PartialOrd::partial_cmp(&**self, &**other)
                }
                #[inline]
                fn lt(&self, other: &$b) -> bool { PartialOrd::lt(&**self, &**other) }
                #[inline]
                fn le(&self, other: &$b) -> bool { PartialOrd::le(&**self, &**other) }
                #[inline]
                fn gt(&self, other: &$b) -> bool { PartialOrd::gt(&**self, &**other) }
                #[inline]
                fn ge(&self, other: &$b) -> bool { PartialOrd::ge(&**self, &**other) }
            }
            impl<A: Eq + ?Sized> Eq for $a {}
            impl<A: Ord + ?Sized> Ord for $a {
                #[inline]
                fn cmp(&self, other: &$a) -> Ordering { Ord::cmp(&**self, &**other) }
            }
        )* };
    }
    __reference_cmp! { &A, &B; &mut A, &mut B; &A, &mut B; &mut A, &B; }
    __reference_cmp! { ordered: &A, &B; &mut A, &mut B; }

    macro_rules! __tuple_cmp {
        ($($T:ident $i:tt)+) => {
            const impl<$($T: PartialEq),+> PartialEq for ($($T,)+) {
                fn eq(&self, other: &($($T,)+)) -> bool { $(self.$i == other.$i)&&+ }
            }
            const impl<$($T: Eq),+> Eq for ($($T,)+) {}
            const impl<$($T: PartialOrd),+> PartialOrd for ($($T,)+) {
                fn partial_cmp(&self, other: &($($T,)+)) -> Option<Ordering> {
                    $(
                        match PartialOrd::partial_cmp(&self.$i, &other.$i) {
                            Option::Some(Ordering::Equal) => {}
                            ordering => return ordering,
                        }
                    )+
                    Option::Some(Ordering::Equal)
                }
            }
            const impl<$($T: Ord),+> Ord for ($($T,)+) {
                fn cmp(&self, other: &($($T,)+)) -> Ordering {
                    $(
                        match Ord::cmp(&self.$i, &other.$i) {
                            Ordering::Equal => {}
                            ordering => return ordering,
                        }
                    )+
                    Ordering::Equal
                }
            }
        };
    }
    __tuple_cmp!(A 0);
    __tuple_cmp!(A 0 B 1);
    __tuple_cmp!(A 0 B 1 C 2);
    __tuple_cmp!(A 0 B 1 C 2 D 3);
    __tuple_cmp!(A 0 B 1 C 2 D 3 E 4);
    __tuple_cmp!(A 0 B 1 C 2 D 3 E 4 F 5);
    __tuple_cmp!(A 0 B 1 C 2 D 3 E 4 F 5 G 6);
    __tuple_cmp!(A 0 B 1 C 2 D 3 E 4 F 5 G 6 H 7);
    __tuple_cmp!(A 0 B 1 C 2 D 3 E 4 F 5 G 6 H 7 I 8);
    __tuple_cmp!(A 0 B 1 C 2 D 3 E 4 F 5 G 6 H 7 I 8 J 9);
    __tuple_cmp!(A 0 B 1 C 2 D 3 E 4 F 5 G 6 H 7 I 8 J 9 K 10);
    __tuple_cmp!(A 0 B 1 C 2 D 3 E 4 F 5 G 6 H 7 I 8 J 9 K 10 L 11);

    impl<T: PartialEq + ?Sized> PartialEq for crate::boxed::Box<T> {
        fn eq(&self, other: &crate::boxed::Box<T>) -> bool { **self == **other }
    }
    impl<T: Eq + ?Sized> Eq for crate::boxed::Box<T> {}
    impl<T: PartialOrd + ?Sized> PartialOrd for crate::boxed::Box<T> {
        fn partial_cmp(&self, other: &crate::boxed::Box<T>) -> Option<Ordering> {
            PartialOrd::partial_cmp(&**self, &**other)
        }
    }
    impl<T: Ord + ?Sized> Ord for crate::boxed::Box<T> {
        fn cmp(&self, other: &crate::boxed::Box<T>) -> Ordering { Ord::cmp(&**self, &**other) }
    }

    const impl<T: PartialEq<U>, U> PartialEq<[U]> for [T] {
        fn eq(&self, other: &[U]) -> bool {
            if self.len() != other.len() {
                return false;
            }
            let mut i: usize = 0;
            while i < self.len() {
                if unsafe { *self.get_unchecked(i) != *other.get_unchecked(i) } {
                    return false;
                }
                i += 1;
            }
            true
        }
    }
    const impl<T: Eq> Eq for [T] {}
    const impl<T: PartialOrd> PartialOrd for [T] {
        fn partial_cmp(&self, other: &[T]) -> Option<Ordering> {
            let common = min(self.len(), other.len());
            let mut i: usize = 0;
            while i < common {
                let (a, b) = unsafe { (self.get_unchecked(i), other.get_unchecked(i)) };
                match PartialOrd::partial_cmp(a, b) {
                    Option::Some(Ordering::Equal) => {}
                    ordering => return ordering,
                }
                i += 1;
            }
            Option::Some(Ord::cmp(&self.len(), &other.len()))
        }
    }
    const impl<T: Ord> Ord for [T] {
        fn cmp(&self, other: &[T]) -> Ordering {
            let common = min(self.len(), other.len());
            let mut i: usize = 0;
            while i < common {
                let (a, b) = unsafe { (self.get_unchecked(i), other.get_unchecked(i)) };
                match Ord::cmp(a, b) {
                    Ordering::Equal => {}
                    ordering => return ordering,
                }
                i += 1;
            }
            Ord::cmp(&self.len(), &other.len())
        }
    }

    /// Compares sequences of elements in contiguous memory as slices.
    macro_rules! __sequence_eq {
        ($([$($g:tt)*] $a:ty, $b:ty $(where $c:ident: $bound:ident)?;)*) => { $(
            impl<T: PartialEq<U>, U, $($g)*> PartialEq<$b> for $a $(where $c: $bound)? {
                #[inline]
                fn eq(&self, other: &$b) -> bool { self[..] == other[..] }
                #[inline]
                fn ne(&self, other: &$b) -> bool { self[..] != other[..] }
            }
        )* };
    }
    __sequence_eq! {
        [const N: usize] [T; N], [U; N];
        [const N: usize] [T; N], [U];
        [const N: usize] [T], [U; N];
        [const N: usize] [T; N], &[U];
        [const N: usize] &[T], [U; N];
        [const N: usize] [T; N], &mut [U];
        [const N: usize] &mut [T], [U; N];
        [] Vec<T>, Vec<U>;
        [] Vec<T>, &[U];
        [] Vec<T>, &mut [U];
        [] &[T], Vec<U>;
        [] &mut [T], Vec<U>;
        [] Vec<T>, [U];
        [] [T], Vec<U>;
        [const N: usize] Vec<T>, [U; N];
        [const N: usize] Vec<T>, &[U; N];
        [] Cow<'_, [T]>, Vec<U> where T: Clone;
        [] Cow<'_, [T]>, &[U] where T: Clone;
        [] Cow<'_, [T]>, &mut [U] where T: Clone;
        [] Vec<T>, Cow<'_, [U]> where U: Clone;
        [] &[T], Cow<'_, [U]> where U: Clone;
        [] &mut [T], Cow<'_, [U]> where U: Clone;
    }
    macro_rules! __sequence_ord {
        ($([$($g:tt)*] $a:ty;)*) => { $(
            impl<T: Eq, $($g)*> Eq for $a {}
            impl<T: PartialOrd, $($g)*> PartialOrd for $a {
                fn partial_cmp(&self, other: &$a) -> Option<Ordering> {
                    PartialOrd::partial_cmp(&self[..], &other[..])
                }
            }
            impl<T: Ord, $($g)*> Ord for $a {
                fn cmp(&self, other: &$a) -> Ordering { Ord::cmp(&self[..], &other[..]) }
            }
        )* };
    }
    __sequence_ord! { [const N: usize] [T; N]; [] Vec<T>; }

    const impl PartialEq for str {
        #[inline]
        fn eq(&self, other: &str) -> bool { self.as_bytes() == other.as_bytes() }
    }
    const impl Eq for str {}
    const impl PartialOrd for str {
        #[inline]
        fn partial_cmp(&self, other: &str) -> Option<Ordering> { Option::Some(Ord::cmp(self, other)) }
    }
    const impl Ord for str {
        #[inline]
        fn cmp(&self, other: &str) -> Ordering { Ord::cmp(self.as_bytes(), other.as_bytes()) }
    }

    #[inline]
    pub const fn min<T: Ord>(v1: T, v2: T) -> T { v1.min(v2) }

    /// `v2` if both are equal.
    #[inline]
    pub const fn max<T: Ord>(v1: T, v2: T) -> T { v1.max(v2) }

    #[inline]
    pub fn min_by<T, F: crate::ops::FnOnce(&T, &T) -> Ordering>(v1: T, v2: T, compare: F) -> T {
        if compare(&v1, &v2).is_le() { v1 } else { v2 }
    }

    #[inline]
    pub fn max_by<T, F: crate::ops::FnOnce(&T, &T) -> Ordering>(v1: T, v2: T, compare: F) -> T {
        if compare(&v1, &v2).is_gt() { v1 } else { v2 }
    }

    #[inline]
    pub fn min_by_key<T, F: crate::ops::FnMut(&T) -> K, K: Ord>(v1: T, v2: T, mut f: F) -> T {
        if f(&v2) < f(&v1) { v2 } else { v1 }
    }

    #[inline]
    pub fn max_by_key<T, F: crate::ops::FnMut(&T) -> K, K: Ord>(v1: T, v2: T, mut f: F) -> T {
        if f(&v2) < f(&v1) { v1 } else { v2 }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug, Default, Hash)]
    #[repr(transparent)]
    pub struct Reverse<T>(pub T);

    const impl<T: PartialOrd> PartialOrd for Reverse<T> {
        fn partial_cmp(&self, other: &Reverse<T>) -> Option<Ordering> {
            PartialOrd::partial_cmp(&other.0, &self.0)
        }
    }
    const impl<T: Ord> Ord for Reverse<T> {
        fn cmp(&self, other: &Reverse<T>) -> Ordering {
            Ord::cmp(&other.0, &self.0)
        }
    }
}

pub mod mem {
    #[inline]
    pub const fn drop<T>(_x: T) {}
    #[inline]
    pub const fn forget<T>(t: T) {
        let _ = crate::mem::ManuallyDrop::new(t);
    }

    #[inline]
    pub const fn swap<T>(x: &mut T, y: &mut T) {
        unsafe {
            crate::ptr::swap(x as *mut T, y as *mut T);
        }
    }

    #[inline]
    pub const fn replace<T>(dest: &mut T, src: T) -> T {
        unsafe { crate::ptr::replace(dest as *mut T, src) }
    }

    #[inline]
    pub const fn take<T: crate::default::Default>(dest: &mut T) -> T {
        replace(dest, <T as crate::default::Default>::default())
    }

    #[rustc_intrinsic]
    #[rustc_promotable]
    pub const fn size_of<T>() -> usize {
        0
    }
    #[rustc_intrinsic]
    #[rustc_promotable]
    pub const fn align_of<T>() -> usize {
        1
    }
    #[rustc_intrinsic]
    pub const fn variant_count<T>() -> usize {
        0
    }
    #[rustc_intrinsic]
    pub const fn size_of_val<T: ?Sized>(_val: &T) -> usize {
        0
    }
    #[rustc_intrinsic]
    pub const unsafe fn size_of_val_raw<T: ?Sized>(_val: *const T) -> usize {
        0
    }
    #[rustc_intrinsic]
    pub const fn align_of_val<T: ?Sized>(_val: &T) -> usize {
        1
    }
    #[rustc_intrinsic]
    pub const unsafe fn align_of_val_raw<T: ?Sized>(_val: *const T) -> usize {
        1
    }
    #[rustc_intrinsic]
    pub const fn needs_drop<T: ?Sized>() -> bool {
        false
    }
    #[rustc_intrinsic]
    pub const fn __is_bitwise_clone<T>() -> bool {
        false
    }
    #[rustc_intrinsic]
    pub const unsafe fn zeroed<T>() -> T {
        panic!("zeroed intrinsic")
    }
    #[rustc_intrinsic]
    pub const unsafe fn conjure_zst<T>() -> T {
        panic!("conjure_zst intrinsic")
    }
    pub unsafe fn uninitialized<T>() -> T {
        unsafe { zeroed() }
    }
    #[rustc_intrinsic]
    pub const unsafe fn transmute<T, U>(e: T) -> U {
        let r = unsafe { crate::ptr::read(&e as *const T as *const U) };
        crate::mem::forget(e);
        r
    }
    pub const unsafe fn transmute_copy<T, U>(src: &T) -> U {
        unsafe { crate::ptr::read_unaligned(src as *const T as *const U) }
    }

    #[cfg(badc_next)]
    pub struct Discriminant<T>(<T as crate::marker::DiscriminantKind>::Discriminant);

    #[cfg(badc_next)]
    impl<T> Copy for Discriminant<T> {}
    #[cfg(badc_next)]
    impl<T> Clone for Discriminant<T> {
        fn clone(&self) -> Self {
            *self
        }
    }
    #[cfg(badc_next)]
    impl<T> PartialEq for Discriminant<T> {
        fn eq(&self, rhs: &Self) -> bool {
            self.0 == rhs.0
        }
    }
    #[cfg(badc_next)]
    impl<T> Eq for Discriminant<T> {}
    #[cfg(badc_next)]
    impl<T> crate::hash::Hash for Discriminant<T> {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            self.0.hash(state);
        }
    }
    #[cfg(badc_next)]
    impl<T> crate::fmt::Debug for Discriminant<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_tuple("Discriminant").field(&self.0).finish()
        }
    }

    #[cfg(badc_next)]
    pub const fn discriminant<T>(v: &T) -> Discriminant<T> {
        Discriminant(crate::intrinsics::discriminant_value(v))
    }

    /// An alignment, which is a power of two.
    #[cfg(badc_next)]
    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    #[repr(transparent)]
    pub struct Alignment(crate::num::NonZero<usize>);

    #[cfg(badc_next)]
    impl Alignment {
        pub const MIN: Self = Alignment(crate::num::NonZero::<usize>::MIN);

        #[unstable(feature = "ptr_alignment_type")]
        pub const fn of<T>() -> Self {
            unsafe { Self::new_unchecked(align_of::<T>()) }
        }
        #[unstable(feature = "ptr_alignment_type")]
        pub const fn of_val<T: ?Sized>(val: &T) -> Self {
            unsafe { Self::new_unchecked(align_of_val(val)) }
        }
        /// The metadata of `val` must be valid.
        #[unstable(feature = "ptr_alignment_type")]
        pub const unsafe fn of_val_raw<T: ?Sized>(val: *const T) -> Self {
            unsafe { Self::new_unchecked(align_of_val_raw(val)) }
        }
        #[unstable(feature = "ptr_alignment_type")]
        pub const fn new(align: usize) -> Option<Self> {
            match align.is_power_of_two() {
                true => Some(unsafe { Self::new_unchecked(align) }),
                false => None,
            }
        }
        /// `align` must be a power of two.
        #[unstable(feature = "ptr_alignment_type")]
        pub const unsafe fn new_unchecked(align: usize) -> Self {
            debug_assert!(align.is_power_of_two());
            Alignment(unsafe { crate::num::NonZero::new_unchecked(align) })
        }
        #[unstable(feature = "ptr_alignment_type")]
        pub const fn as_usize(self) -> usize {
            self.0.get()
        }
        #[unstable(feature = "ptr_alignment_type")]
        pub const fn as_nonzero_usize(self) -> crate::num::NonZero<usize> {
            self.0
        }
        #[unstable(feature = "ptr_alignment_type")]
        pub const fn as_nonzero(self) -> crate::num::NonZero<usize> {
            self.0
        }
        #[unstable(feature = "ptr_alignment_type")]
        pub const fn log2(self) -> u32 {
            self.0.get().trailing_zeros()
        }
        #[unstable(feature = "ptr_alignment_type")]
        pub const fn mask(self) -> usize {
            !(self.0.get() - 1)
        }
    }
    #[cfg(badc_next)]
    impl crate::fmt::Debug for Alignment {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            write!(f, "{:?} (1 << {:?})", self.0, self.log2())
        }
    }
    #[cfg(badc_next)]
    const impl TryFrom<usize> for Alignment {
        type Error = crate::num::TryFromIntError;
        fn try_from(align: usize) -> Result<Alignment, Self::Error> {
            let kind = crate::num::IntErrorKind::NotAPowerOfTwo;
            Self::new(align).ok_or(crate::num::TryFromIntError(kind))
        }
    }
    #[cfg(badc_next)]
    const impl TryFrom<crate::num::NonZero<usize>> for Alignment {
        type Error = crate::num::TryFromIntError;
        fn try_from(align: crate::num::NonZero<usize>) -> Result<Alignment, Self::Error> {
            align.get().try_into()
        }
    }
    #[cfg(badc_next)]
    const impl From<Alignment> for crate::num::NonZero<usize> {
        fn from(align: Alignment) -> Self {
            align.0
        }
    }
    #[cfg(badc_next)]
    const impl From<Alignment> for usize {
        fn from(align: Alignment) -> usize {
            align.0.get()
        }
    }
    #[cfg(badc_next)]
    const impl Default for Alignment {
        fn default() -> Alignment {
            Alignment::MIN
        }
    }

    #[cfg(not(badc_next))]
    #[derive(Copy, Clone, PartialEq, Eq, Debug, Hash)]
    pub struct Discriminant<T>(pub u64, pub crate::marker::PhantomData<T>);

    #[cfg(not(badc_next))]
    pub const fn discriminant<T>(v: &T) -> Discriminant<T> {
        Discriminant(crate::intrinsics::discriminant_value(v) as u64, crate::marker::PhantomData)
    }

    #[repr(transparent)]
    pub struct ManuallyDrop<T> {
        __md_value: T,
    }

    impl<T> ManuallyDrop<T> {
        #[inline(always)]
        pub const fn new(value: T) -> ManuallyDrop<T> {
            ManuallyDrop { __md_value: value }
        }
        #[inline(always)]
        pub const fn into_inner(slot: ManuallyDrop<T>) -> T {
            slot.__md_value
        }
        #[inline]
        pub const unsafe fn take(slot: &mut ManuallyDrop<T>) -> T {
            unsafe { crate::ptr::read(&slot.__md_value as *const T) }
        }
        #[inline]
        pub const unsafe fn drop(slot: &mut ManuallyDrop<T>) {
            unsafe {
                crate::ptr::drop_in_place(&mut slot.__md_value as *mut T);
            }
        }
    }
    unsafe impl<T: ?Sized> crate::ops::DerefPure for ManuallyDrop<T> {}
    const impl<T: ?Sized> crate::ops::Deref for ManuallyDrop<T> {
        type Target = T;
        #[inline(always)]
        fn deref(&self) -> &T {
            &self.__md_value
        }
    }
    const impl<T: ?Sized> crate::ops::DerefMut for ManuallyDrop<T> {
        #[inline(always)]
        fn deref_mut(&mut self) -> &mut T {
            &mut self.__md_value
        }
    }
    impl<T: crate::marker::Copy> crate::marker::Copy for ManuallyDrop<T> {}
    impl<T: crate::clone::Clone> crate::clone::Clone for ManuallyDrop<T> {
        #[inline]
        fn clone(&self) -> ManuallyDrop<T> {
            ManuallyDrop::new(crate::clone::Clone::clone(&self.__md_value))
        }
    }
    impl<T: crate::default::Default> crate::default::Default for ManuallyDrop<T> {
        #[inline]
        fn default() -> ManuallyDrop<T> {
            ManuallyDrop::new(crate::default::Default::default())
        }
    }
    impl<T: crate::fmt::Debug> crate::fmt::Debug for ManuallyDrop<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(&self.__md_value, f)
        }
    }
    impl<T: crate::cmp::PartialEq> crate::cmp::PartialEq for ManuallyDrop<T> {
        #[inline]
        fn eq(&self, other: &ManuallyDrop<T>) -> bool {
            crate::cmp::PartialEq::eq(&self.__md_value, &other.__md_value)
        }
    }
    impl<T: crate::cmp::Eq> crate::cmp::Eq for ManuallyDrop<T> {}

    #[repr(transparent)]
    #[lang = "maybe_uninit"]
    pub struct MaybeUninit<T> {
        value: T,
    }
    impl<T: crate::marker::Copy> crate::marker::Copy for MaybeUninit<T> {}
    impl<T: crate::marker::Copy> crate::clone::Clone for MaybeUninit<T> {
        #[inline]
        fn clone(&self) -> MaybeUninit<T> {
            *self
        }
    }
    impl<T> crate::fmt::Debug for MaybeUninit<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.write_str("MaybeUninit")
        }
    }

    impl<T> MaybeUninit<T> {
        pub const fn new(val: T) -> MaybeUninit<T> {
            MaybeUninit { value: val }
        }
        pub const fn uninit() -> MaybeUninit<T> {
            unsafe { zeroed::<MaybeUninit<T>>() }
        }
        pub const fn zeroed() -> MaybeUninit<T> {
            unsafe { zeroed::<MaybeUninit<T>>() }
        }
        pub const fn write(&mut self, val: T) -> &mut T {
            unsafe {
                crate::ptr::write(&mut self.value as *mut T, val);
            }
            &mut self.value
        }
        pub const fn as_ptr(&self) -> *const T {
            &self.value as *const T
        }
        pub const fn as_mut_ptr(&mut self) -> *mut T {
            &mut self.value as *mut T
        }
        pub const unsafe fn assume_init(self) -> T {
            self.value
        }
        pub const unsafe fn assume_init_ref(&self) -> &T {
            &self.value
        }
        pub const unsafe fn assume_init_mut(&mut self) -> &mut T {
            &mut self.value
        }
        pub const unsafe fn assume_init_read(&self) -> T {
            unsafe { crate::ptr::read(&self.value as *const T) }
        }
        pub const unsafe fn assume_init_drop(&mut self) {
            unsafe {
                crate::ptr::drop_in_place(self.as_mut_ptr());
            }
        }
    }

    pub struct DropGuard<T, F: crate::ops::FnOnce(T)> {
        inner: ManuallyDrop<T>,
        f: ManuallyDrop<F>,
    }
    impl<T, F: crate::ops::FnOnce(T)> DropGuard<T, F> {
        #[inline]
        pub const fn new(inner: T, f: F) -> Self {
            DropGuard {
                inner: ManuallyDrop::new(inner),
                f: ManuallyDrop::new(f),
            }
        }
        #[inline]
        pub const fn dismiss(guard: Self) -> T {
            let mut guard = ManuallyDrop::new(guard);
            unsafe {
                ManuallyDrop::drop(&mut guard.f);
                ManuallyDrop::take(&mut guard.inner)
            }
        }
    }
    const impl<T, F: crate::ops::FnOnce(T)> crate::ops::Deref for DropGuard<T, F> {
        type Target = T;
        #[inline]
        fn deref(&self) -> &T {
            &*self.inner
        }
    }
    const impl<T, F: crate::ops::FnOnce(T)> crate::ops::DerefMut for DropGuard<T, F> {
        #[inline]
        fn deref_mut(&mut self) -> &mut T {
            &mut *self.inner
        }
    }
    const impl<T, F: crate::ops::FnOnce(T)> crate::ops::Drop for DropGuard<T, F> {
        #[inline]
        fn drop(&mut self) {
            let inner = unsafe { ManuallyDrop::take(&mut self.inner) };
            let f = unsafe { ManuallyDrop::take(&mut self.f) };
            f(inner);
        }
    }
}

#[cfg(not(badc_next))]
pub mod ptr {
    use crate::option::Option;

    pub const fn null<T>() -> *const T {
        0 as *const T
    }
    pub const fn null_mut<T>() -> *mut T {
        0 as *mut T
    }
    pub const fn dangling<T>() -> *const T {
        crate::mem::align_of::<T>() as *const T
    }
    pub const fn dangling_mut<T>() -> *mut T {
        crate::mem::align_of::<T>() as *mut T
    }
    pub const fn without_provenance<T>(addr: usize) -> *const T {
        addr as *const T
    }
    pub const fn without_provenance_mut<T>(addr: usize) -> *mut T {
        addr as *mut T
    }
    pub const fn with_exposed_provenance<T>(addr: usize) -> *const T {
        addr as *const T
    }
    pub const fn with_exposed_provenance_mut<T>(addr: usize) -> *mut T {
        addr as *mut T
    }
    pub const fn from_ref<T>(r: &T) -> *const T {
        r as *const T
    }
    pub const fn from_mut<T>(r: &mut T) -> *mut T {
        r as *mut T
    }
    pub fn hash<T: ?Sized, S: crate::hash::Hasher>(hashee: *const T, state: &mut S) {
        let a: usize = hashee as *const () as usize;
        crate::hash::Hash::hash(&a, state);
    }
    #[rustc_intrinsic]
    pub unsafe fn drop_in_place<T: ?Sized>(_to_drop: *mut T) {}
    #[rustc_intrinsic = "read_via_copy"]
    #[inline(always)]
    pub const unsafe fn read<T>(src: *const T) -> T {
        unsafe { *src }
    }
    #[rustc_intrinsic = "write_via_move"]
    #[inline]
    pub const unsafe fn write<T>(dst: *mut T, src: T) {
        unsafe {
            *(dst as *mut crate::mem::ManuallyDrop<T>) = crate::mem::ManuallyDrop::new(src);
        }
    }
    // TODO: volatile accesses are ordinary ones.
    #[rustc_intrinsic = "read_via_copy"]
    pub unsafe fn read_volatile<T>(src: *const T) -> T {
        unsafe { *src }
    }
    #[rustc_intrinsic = "write_via_move"]
    pub unsafe fn write_volatile<T>(dst: *mut T, src: T) {
        unsafe {
            write(dst, src);
        }
    }
    #[rustc_intrinsic = "read_via_copy"]
    pub const unsafe fn read_unaligned<T>(src: *const T) -> T {
        unsafe { *src }
    }
    #[rustc_intrinsic]
    pub const unsafe fn write_unaligned<T>(dst: *mut T, src: T) {
        unsafe {
            write(dst, src);
        }
    }
    pub unsafe fn swap_nonoverlapping<T>(x: *mut T, y: *mut T, count: usize) {
        let mut i: usize = 0;
        while i < count {
            unsafe {
                swap(x.add(i), y.add(i));
            }
            i += 1;
        }
    }
    pub unsafe fn __copy_from<T>(dst: *mut T, src: *const T, count: usize) {
        unsafe { copy(src, dst, count); }
    }
    pub unsafe fn __copy_from_nonoverlapping<T>(dst: *mut T, src: *const T, count: usize) {
        unsafe { copy_nonoverlapping(src, dst, count); }
    }
    pub fn __align_offset<T>(p: *const T, align: usize) -> usize {
        if align <= 1 {
            return 0;
        }
        let addr = p as usize;
        let rem = addr % align;
        if rem == 0 {
            return 0;
        }
        let needed = align - rem;
        let sz = crate::mem::size_of::<T>();
        if sz == 0 {
            return usize::MAX;
        }
        if needed % sz == 0 {
            needed / sz
        } else {
            usize::MAX
        }
    }
    #[rustc_intrinsic]
    pub const fn slice_from_raw_parts<T>(data: *const T, len: usize) -> *const [T] {
        unsafe { crate::slice::from_raw_parts(data, len) as *const [T] }
    }
    #[rustc_intrinsic = "slice_from_raw_parts"]
    pub const fn slice_from_raw_parts_mut<T>(data: *mut T, len: usize) -> *mut [T] {
        unsafe { crate::slice::from_raw_parts_mut(data, len) as *mut [T] }
    }
    #[inline]
    pub const unsafe fn replace<T>(dst: *mut T, src: T) -> T {
        unsafe {
            let old = read::<T>(dst);
            write::<T>(dst, src);
            old
        }
    }
    #[inline]
    pub const unsafe fn swap<T>(x: *mut T, y: *mut T) {
        if x == y || crate::mem::size_of::<T>() == 0 {
            return;
        }
        unsafe {
            let tmp = crate::mem::ManuallyDrop::new(crate::ptr::read(x));
            crate::ptr::write::<T>(x, crate::ptr::read(y));
            crate::ptr::write::<T>(y, crate::mem::ManuallyDrop::into_inner(tmp));
        }
    }
    #[inline]
    pub const unsafe fn copy_nonoverlapping<T>(src: *const T, dst: *mut T, count: usize) {
        let n = count * crate::mem::size_of::<T>();
        if n > 0 {
            unsafe {
                crate::alloc::memcpy(dst as *mut u8, src as *const u8, n);
            }
        }
    }
    #[inline]
    pub unsafe fn copy<T>(src: *const T, dst: *mut T, count: usize) {
        let n = count * crate::mem::size_of::<T>();
        if n > 0 {
            unsafe {
                crate::alloc::memmove(dst as *mut u8, src as *const u8, n);
            }
        }
    }
    pub unsafe fn write_bytes<T>(dst: *mut T, val: u8, count: usize) {
        let total = count * crate::mem::size_of::<T>();
        let p = dst as *mut u8;
        let mut i: usize = 0;
        while i < total {
            unsafe {
                *p.add(i) = val;
            }
            i += 1;
        }
    }
    pub fn eq<T>(a: *const T, b: *const T) -> bool {
        (a as usize) == (b as usize)
    }
    /// A pointer to `data` with the metadata of `like`.
    pub unsafe fn __with_metadata_of<T: ?Sized>(data: *mut u8, like: *const T) -> *mut T {
        let mut ptr = like as *mut T;
        unsafe { *(&raw mut ptr as *mut *mut u8) = data };
        ptr
    }
    pub fn addr_eq<T: ?Sized, U: ?Sized>(a: *const T, b: *const U) -> bool {
        (a as usize) == (b as usize)
    }

    #[repr(transparent)]
    #[rustc_layout_scalar_valid_range_start(1)]
    pub struct NonNull<T: ?Sized> {
        pointer: *const T,
    }

    impl<T: ?Sized, U: ?Sized> crate::ops::CoerceUnsized<NonNull<U>> for NonNull<T>
    where
        T: crate::marker::Unsize<U>,
    {
    }
    impl<T: ?Sized> crate::marker::Copy for NonNull<T> {}
    impl<T: ?Sized> crate::clone::Clone for NonNull<T> {
        fn clone(&self) -> NonNull<T> { *self }
    }
    impl<T: ?Sized> crate::cmp::PartialEq for NonNull<T> {
        fn eq(&self, other: &NonNull<T>) -> bool {
            (self.pointer as *const u8 as usize) == (other.pointer as *const u8 as usize)
        }
    }
    impl<T: ?Sized> crate::cmp::Eq for NonNull<T> {}
    impl<T: ?Sized> crate::cmp::PartialOrd for NonNull<T> {
        fn partial_cmp(&self, other: &NonNull<T>) -> Option<crate::cmp::Ordering> {
            Option::Some(crate::cmp::Ord::cmp(self, other))
        }
    }
    impl<T: ?Sized> crate::cmp::Ord for NonNull<T> {
        fn cmp(&self, other: &NonNull<T>) -> crate::cmp::Ordering {
            let a = self.pointer as *const u8 as usize;
            let b = other.pointer as *const u8 as usize;
            crate::cmp::Ord::cmp(&a, &b)
        }
    }
    impl<T: ?Sized> crate::fmt::Debug for NonNull<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(&(self.pointer as *const u8 as usize), f)
        }
    }
    impl<T: ?Sized> crate::fmt::Pointer for NonNull<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Pointer::fmt(&(self.pointer as *const u8), f)
        }
    }
    impl<T: ?Sized> crate::hash::Hash for NonNull<T> {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            state.write_usize(self.pointer as *const u8 as usize);
        }
    }
    const impl<T: ?Sized> crate::convert::From<&mut T> for NonNull<T> {
        fn from(reference: &mut T) -> NonNull<T> {
            NonNull {
                pointer: reference as *const T,
            }
        }
    }

    const impl<T: ?Sized> crate::convert::From<&T> for NonNull<T> {
        fn from(reference: &T) -> NonNull<T> {
            NonNull {
                pointer: reference as *const T,
            }
        }
    }

    impl<T> NonNull<T> {
        #[inline]
        pub const fn dangling() -> NonNull<T> {
            NonNull {
                pointer: crate::mem::align_of::<T>() as *const T,
            }
        }
        #[inline]
        pub fn align_offset(self, align: usize) -> usize {
            let addr = self.pointer as usize;
            let sz = crate::mem::size_of::<T>();
            let rem = addr & (align - 1);
            if rem == 0 {
                return 0;
            }
            if sz == 0 {
                return usize::MAX;
            }
            let mut off = align - rem;
            let mut steps: usize = 0;
            while steps < align {
                if off % sz == 0 {
                    return off / sz;
                }
                off += align;
                steps += 1;
            }
            usize::MAX
        }
        #[inline]
        pub const unsafe fn add(self, count: usize) -> NonNull<T> {
            unsafe {
                NonNull {
                    pointer: self.pointer.add(count),
                }
            }
        }
        #[inline]
        pub const unsafe fn sub(self, count: usize) -> NonNull<T> {
            unsafe {
                NonNull {
                    pointer: self.pointer.sub(count),
                }
            }
        }
        #[inline]
        pub const unsafe fn offset(self, count: isize) -> NonNull<T> {
            unsafe {
                NonNull {
                    pointer: self.pointer.offset(count),
                }
            }
        }
        #[inline]
        pub const unsafe fn read(self) -> T {
            unsafe { crate::ptr::read(self.pointer) }
        }
        #[inline]
        pub const unsafe fn write(self, val: T) {
            unsafe { crate::ptr::write(self.pointer as *mut T, val) }
        }
        #[inline]
        pub const unsafe fn byte_add(self, count: usize) -> NonNull<T> {
            NonNull {
                pointer: (((self.pointer as *const u8) as usize).wrapping_add(count)) as *const u8 as *const T,
            }
        }
        #[inline]
        pub const unsafe fn byte_sub(self, count: usize) -> NonNull<T> {
            NonNull {
                pointer: (((self.pointer as *const u8) as usize).wrapping_sub(count)) as *const u8 as *const T,
            }
        }
        #[inline]
        pub const unsafe fn byte_offset(self, count: isize) -> NonNull<T> {
            NonNull {
                pointer: (((self.pointer as *const u8) as usize).wrapping_add(count as usize)) as *const u8 as *const T,
            }
        }
    }

    impl<T: ?Sized> NonNull<T> {
        #[inline]
        pub const unsafe fn new_unchecked(ptr: *mut T) -> NonNull<T> {
            NonNull {
                pointer: ptr as *const T,
            }
        }
        #[inline]
        pub const fn new(ptr: *mut T) -> Option<NonNull<T>> {
            if (ptr as *const u8 as usize) == 0 {
                Option::None
            } else {
                Option::Some(NonNull {
                    pointer: ptr as *const T,
                })
            }
        }
        #[inline]
        pub const fn as_ptr(self) -> *mut T {
            self.pointer as *mut T
        }
        #[inline]
        pub const unsafe fn as_ref(&self) -> &T {
            unsafe { &*self.pointer }
        }
        #[inline]
        pub const unsafe fn as_mut(&mut self) -> &mut T {
            unsafe { &mut *(self.pointer as *mut T) }
        }
        #[inline]
        pub const fn cast<U>(self) -> NonNull<U> {
            NonNull {
                pointer: self.pointer as *const U,
            }
        }
        #[inline]
        pub const fn from_ref(r: &T) -> NonNull<T> {
            NonNull {
                pointer: r as *const T,
            }
        }
        #[inline]
        pub const fn from_mut(r: &mut T) -> NonNull<T> {
            NonNull {
                pointer: r as *const T,
            }
        }
        #[inline]
        pub fn addr(self) -> crate::num::NonZeroUsize {
            unsafe {
                crate::num::NonZeroUsize::new_unchecked(self.pointer as *const u8 as usize)
            }
        }
        #[inline]
        pub fn with_addr(self, addr: crate::num::NonZeroUsize) -> NonNull<T> {
            NonNull {
                pointer: self.pointer.with_addr(addr.get()),
            }
        }
        #[inline]
        pub fn map_addr(
            self,
            f: impl crate::ops::FnOnce(crate::num::NonZeroUsize) -> crate::num::NonZeroUsize,
        ) -> NonNull<T> {
            self.with_addr(f(self.addr()))
        }
    }

    impl<T> NonNull<[T]> {
        pub const fn slice_from_raw_parts(data: NonNull<T>, len: usize) -> NonNull<[T]> {
            NonNull {
                pointer: crate::ptr::slice_from_raw_parts(data.as_ptr() as *const T, len),
            }
        }
        pub const fn len(self) -> usize {
            self.pointer.len()
        }
        pub const fn is_empty(self) -> bool {
            self.pointer.len() == 0
        }
        pub const fn as_non_null_ptr(self) -> NonNull<T> {
            NonNull {
                pointer: self.pointer as *const T,
            }
        }
        pub const fn as_mut_ptr(self) -> *mut T {
            self.pointer as *mut T
        }
    }
}

pub mod cell {
    use crate::marker::Unsize;
    use crate::ops::CoerceUnsized;

    impl<T: CoerceUnsized<U>, U> CoerceUnsized<UnsafeCell<U>> for UnsafeCell<T> {}
    impl<T: CoerceUnsized<U>, U> CoerceUnsized<Cell<U>> for Cell<T> {}
    impl<T: CoerceUnsized<U>, U> CoerceUnsized<RefCell<U>> for RefCell<T> {}
    impl<'b, T: ?Sized + Unsize<U>, U: ?Sized> CoerceUnsized<Ref<'b, U>> for Ref<'b, T> {}
    impl<'b, T: ?Sized + Unsize<U>, U: ?Sized> CoerceUnsized<RefMut<'b, U>> for RefMut<'b, T> {}

    #[repr(transparent)]
    #[lang = "unsafe_cell"]
    pub struct UnsafeCell<T: ?Sized> {
        value: T,
    }

    impl<T> UnsafeCell<T> {
        #[inline]
        pub const fn new(value: T) -> UnsafeCell<T> {
            UnsafeCell { value }
        }
        #[inline]
        pub const fn into_inner(self) -> T {
            self.value
        }
        #[inline]
        pub const unsafe fn replace(&self, value: T) -> T {
            unsafe { crate::ptr::replace(self.get(), value) }
        }
    }

    impl<T: ?Sized> UnsafeCell<T> {
        #[inline]
        pub const fn get(&self) -> *mut T {
            (&self.value as *const T) as *mut T
        }
        #[inline]
        pub const fn raw_get(this: *const UnsafeCell<T>) -> *mut T {
            this as *mut T
        }
        #[inline]
        pub const fn from_mut(value: &mut T) -> &mut UnsafeCell<T> {
            unsafe { &mut *(value as *mut T as *mut UnsafeCell<T>) }
        }
        #[inline]
        pub const unsafe fn as_ref_unchecked(&self) -> &T {
            unsafe { &*self.get() }
        }
        #[inline]
        pub const unsafe fn as_mut_unchecked(&self) -> &mut T {
            unsafe { &mut *self.get() }
        }
        #[inline]
        pub const fn get_mut(&mut self) -> &mut T {
            &mut self.value
        }
    }

    const impl<T> crate::convert::From<T> for UnsafeCell<T> {
        #[inline]
        fn from(t: T) -> UnsafeCell<T> {
            UnsafeCell::new(t)
        }
    }

    const impl<T: crate::default::Default> crate::default::Default for UnsafeCell<T> {
        fn default() -> UnsafeCell<T> {
            UnsafeCell::new(T::default())
        }
    }

    impl<T: ?Sized> crate::fmt::Debug for UnsafeCell<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("UnsafeCell { .. }")
        }
    }

    #[repr(transparent)]
    pub struct Cell<T: ?Sized> {
        value: UnsafeCell<T>,
    }

    impl<T> Cell<T> {
        #[inline]
        pub const fn new(value: T) -> Cell<T> {
            Cell {
                value: UnsafeCell::new(value),
            }
        }
        #[inline]
        pub const fn set(&self, val: T) {
            self.replace(val);
        }
        #[inline]
        pub const fn replace(&self, val: T) -> T {
            crate::mem::replace(unsafe { &mut *self.value.get() }, val)
        }
        pub fn swap(&self, other: &Cell<T>) {
            let (a, b) = (self.as_ptr(), other.as_ptr());
            if a == b {
                return;
            }
            assert!(
                (a as usize).abs_diff(b as usize) >= crate::mem::size_of::<T>(),
                "`Cell::swap` on overlapping non-identical `Cell`s"
            );
            unsafe { crate::ptr::swap(a, b) }
        }
        #[inline]
        pub const fn take(&self) -> T
        where
            T: crate::default::Default,
        {
            self.replace(T::default())
        }
        #[inline]
        pub const fn into_inner(self) -> T {
            self.value.into_inner()
        }
    }
    impl<T: crate::marker::Copy> Cell<T> {
        #[inline]
        pub const fn get(&self) -> T {
            unsafe { *self.value.get() }
        }
        #[inline]
        pub const fn update(&self, f: impl FnOnce(T) -> T) {
            self.set(f(self.get()));
        }
    }
    impl<T: ?Sized> Cell<T> {
        #[inline]
        pub const fn as_ptr(&self) -> *mut T {
            self.value.get()
        }
        #[inline]
        pub const fn get_mut(&mut self) -> &mut T {
            self.value.get_mut()
        }
        #[inline]
        pub const fn from_mut(t: &mut T) -> &Cell<T> {
            unsafe { &*(t as *mut T as *const Cell<T>) }
        }
    }
    impl<T> Cell<[T]> {
        #[inline]
        pub const fn as_slice_of_cells(&self) -> &[Cell<T>] {
            unsafe { &*(self as *const Cell<[T]> as *const [Cell<T>]) }
        }
    }
    impl<T, const N: usize> Cell<[T; N]> {
        #[inline]
        pub const fn as_array_of_cells(&self) -> &[Cell<T>; N] {
            unsafe { &*(self as *const Cell<[T; N]> as *const [Cell<T>; N]) }
        }
    }
    impl<T: crate::marker::Copy + crate::cmp::PartialEq> crate::cmp::PartialEq for Cell<T> {
        fn eq(&self, other: &Cell<T>) -> bool {
            self.get() == other.get()
        }
    }
    impl<T: crate::marker::Copy + crate::cmp::Eq> crate::cmp::Eq for Cell<T> {}
    impl<T: crate::marker::Copy + crate::cmp::PartialOrd> crate::cmp::PartialOrd for Cell<T> {
        fn partial_cmp(&self, other: &Cell<T>) -> crate::option::Option<crate::cmp::Ordering> {
            self.get().partial_cmp(&other.get())
        }
    }
    impl<T: crate::marker::Copy + crate::cmp::Ord> crate::cmp::Ord for Cell<T> {
        fn cmp(&self, other: &Cell<T>) -> crate::cmp::Ordering {
            self.get().cmp(&other.get())
        }
    }
    impl<T: crate::marker::Copy> crate::clone::Clone for Cell<T> {
        fn clone(&self) -> Cell<T> {
            Cell::new(self.get())
        }
    }
    const impl<T> crate::convert::From<T> for Cell<T> {
        #[inline]
        fn from(t: T) -> Cell<T> {
            Cell::new(t)
        }
    }
    const impl<T: crate::default::Default> crate::default::Default for Cell<T> {
        fn default() -> Cell<T> {
            Cell::new(T::default())
        }
    }
    impl<T: crate::marker::Copy + crate::fmt::Debug> crate::fmt::Debug for Cell<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.debug_struct("Cell").field("value", &self.get()).finish()
        }
    }

    /// The borrows of a `RefCell`: the number of `Ref`s, or of `RefMut`s negated.
    type BorrowCounter = isize;

    struct BorrowRef<'b> {
        borrow: &'b Cell<BorrowCounter>,
    }
    impl<'b> BorrowRef<'b> {
        #[inline]
        fn new(borrow: &'b Cell<BorrowCounter>) -> crate::option::Option<BorrowRef<'b>> {
            // Zero or less after the increment: a mutable borrow, or an overflow of the count.
            let b = borrow.get().wrapping_add(1);
            if b <= 0 {
                return crate::option::Option::None;
            }
            borrow.set(b);
            crate::option::Option::Some(BorrowRef { borrow })
        }
    }
    const impl crate::ops::Drop for BorrowRef<'_> {
        #[inline]
        fn drop(&mut self) {
            self.borrow.set(self.borrow.get() - 1);
        }
    }
    const impl crate::clone::Clone for BorrowRef<'_> {
        #[inline]
        fn clone(&self) -> Self {
            let borrow = self.borrow.get();
            assert!(borrow != BorrowCounter::MAX);
            self.borrow.set(borrow + 1);
            BorrowRef { borrow: self.borrow }
        }
    }

    struct BorrowRefMut<'b> {
        borrow: &'b Cell<BorrowCounter>,
    }
    impl<'b> BorrowRefMut<'b> {
        #[inline]
        fn new(borrow: &'b Cell<BorrowCounter>) -> crate::option::Option<BorrowRefMut<'b>> {
            if borrow.get() != 0 {
                return crate::option::Option::None;
            }
            borrow.set(-1);
            crate::option::Option::Some(BorrowRefMut { borrow })
        }
        #[inline]
        fn split(&self) -> BorrowRefMut<'b> {
            let borrow = self.borrow.get();
            assert!(borrow != BorrowCounter::MIN);
            self.borrow.set(borrow - 1);
            BorrowRefMut { borrow: self.borrow }
        }
    }
    const impl crate::ops::Drop for BorrowRefMut<'_> {
        #[inline]
        fn drop(&mut self) {
            self.borrow.set(self.borrow.get() + 1);
        }
    }

    pub struct Ref<'b, T: ?Sized> {
        value: *const T,
        borrow: BorrowRef<'b>,
    }
    impl<'b, T: ?Sized> Ref<'b, T> {
        #[inline]
        pub const fn clone(orig: &Ref<'b, T>) -> Ref<'b, T> {
            Ref { value: orig.value, borrow: orig.borrow.clone() }
        }
        #[inline]
        pub fn map<U: ?Sized, F: FnOnce(&T) -> &U>(orig: Ref<'b, T>, f: F) -> Ref<'b, U> {
            Ref { value: f(&*orig) as *const U, borrow: orig.borrow }
        }
        #[inline]
        pub fn filter_map<U: ?Sized, F: FnOnce(&T) -> crate::option::Option<&U>>(
            orig: Ref<'b, T>,
            f: F,
        ) -> crate::result::Result<Ref<'b, U>, Ref<'b, T>> {
            match f(unsafe { &*orig.value }) {
                crate::option::Option::Some(u) => {
                    crate::result::Result::Ok(Ref { value: u as *const U, borrow: orig.borrow })
                }
                crate::option::Option::None => crate::result::Result::Err(orig),
            }
        }
        #[inline]
        pub fn map_split<U: ?Sized, V: ?Sized, F: FnOnce(&T) -> (&U, &V)>(
            orig: Ref<'b, T>,
            f: F,
        ) -> (Ref<'b, U>, Ref<'b, V>) {
            let (a, b) = f(&*orig);
            let borrow = orig.borrow.clone();
            (
                Ref { value: a as *const U, borrow },
                Ref { value: b as *const V, borrow: orig.borrow },
            )
        }
    }
    unsafe impl<T: ?Sized> crate::ops::DerefPure for Ref<'_, T> {}
    const impl<T: ?Sized> crate::ops::Deref for Ref<'_, T> {
        type Target = T;
        #[inline]
        fn deref(&self) -> &T { unsafe { &*self.value } }
    }
    impl<T: ?Sized + crate::fmt::Debug> crate::fmt::Debug for Ref<'_, T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(&**self, f)
        }
    }
    impl<T: ?Sized + crate::fmt::Display> crate::fmt::Display for Ref<'_, T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Display::fmt(&**self, f)
        }
    }

    pub struct RefMut<'b, T: ?Sized> {
        value: *mut T,
        borrow: BorrowRefMut<'b>,
    }
    impl<'b, T: ?Sized> RefMut<'b, T> {
        #[inline]
        pub fn map<U: ?Sized, F: FnOnce(&mut T) -> &mut U>(
            mut orig: RefMut<'b, T>,
            f: F,
        ) -> RefMut<'b, U> {
            RefMut { value: f(&mut *orig) as *mut U, borrow: orig.borrow }
        }
        #[inline]
        pub fn filter_map<U: ?Sized, F: FnOnce(&mut T) -> crate::option::Option<&mut U>>(
            orig: RefMut<'b, T>,
            f: F,
        ) -> crate::result::Result<RefMut<'b, U>, RefMut<'b, T>> {
            match f(unsafe { &mut *orig.value }) {
                crate::option::Option::Some(u) => {
                    crate::result::Result::Ok(RefMut { value: u as *mut U, borrow: orig.borrow })
                }
                crate::option::Option::None => crate::result::Result::Err(orig),
            }
        }
        #[inline]
        pub fn map_split<U: ?Sized, V: ?Sized, F: FnOnce(&mut T) -> (&mut U, &mut V)>(
            mut orig: RefMut<'b, T>,
            f: F,
        ) -> (RefMut<'b, U>, RefMut<'b, V>) {
            let borrow = orig.borrow.split();
            let (a, b) = f(&mut *orig);
            (
                RefMut { value: a as *mut U, borrow },
                RefMut { value: b as *mut V, borrow: orig.borrow },
            )
        }
    }
    unsafe impl<T: ?Sized> crate::ops::DerefPure for RefMut<'_, T> {}
    const impl<T: ?Sized> crate::ops::Deref for RefMut<'_, T> {
        type Target = T;
        #[inline]
        fn deref(&self) -> &T { unsafe { &*self.value } }
    }
    const impl<T: ?Sized> crate::ops::DerefMut for RefMut<'_, T> {
        #[inline]
        fn deref_mut(&mut self) -> &mut T { unsafe { &mut *self.value } }
    }
    impl<T: ?Sized + crate::fmt::Debug> crate::fmt::Debug for RefMut<'_, T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(&**self, f)
        }
    }
    impl<T: ?Sized + crate::fmt::Display> crate::fmt::Display for RefMut<'_, T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Display::fmt(&**self, f)
        }
    }

    pub struct RefCell<T: ?Sized> {
        borrow: Cell<BorrowCounter>,
        value: UnsafeCell<T>,
    }

    #[non_exhaustive]
    #[derive(Debug)]
    pub struct BorrowError {}
    impl crate::fmt::Display for BorrowError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Display::fmt("RefCell already mutably borrowed", f)
        }
    }
    impl crate::error::Error for BorrowError {}

    #[non_exhaustive]
    #[derive(Debug)]
    pub struct BorrowMutError {}
    impl crate::fmt::Display for BorrowMutError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Display::fmt("RefCell already borrowed", f)
        }
    }
    impl crate::error::Error for BorrowMutError {}

    impl<T> RefCell<T> {
        #[inline]
        pub const fn new(value: T) -> RefCell<T> {
            RefCell {
                borrow: Cell::new(0),
                value: UnsafeCell::new(value),
            }
        }
        #[inline]
        pub const fn into_inner(self) -> T {
            self.value.into_inner()
        }
        #[inline]
        pub const fn replace(&self, t: T) -> T {
            crate::mem::replace(&mut *self.borrow_mut(), t)
        }
        #[inline]
        pub fn replace_with<F: FnOnce(&mut T) -> T>(&self, f: F) -> T {
            let mut dst = self.borrow_mut();
            let replacement = f(&mut *dst);
            crate::mem::replace(&mut *dst, replacement)
        }
        #[inline]
        pub const fn swap(&self, other: &RefCell<T>) {
            crate::mem::swap(&mut *self.borrow_mut(), &mut *other.borrow_mut())
        }
        #[inline]
        pub fn take(&self) -> T
        where
            T: crate::default::Default,
        {
            self.replace(T::default())
        }
    }
    impl<T: ?Sized> RefCell<T> {
        #[inline]
        pub const fn borrow(&self) -> Ref<'_, T> {
            match self.try_borrow() {
                crate::result::Result::Ok(b) => b,
                crate::result::Result::Err(e) => panic!("{e}"),
            }
        }
        #[inline]
        pub const fn try_borrow(&self) -> crate::result::Result<Ref<'_, T>, BorrowError> {
            match BorrowRef::new(&self.borrow) {
                crate::option::Option::Some(borrow) => {
                    crate::result::Result::Ok(Ref { value: self.value.get() as *const T, borrow })
                }
                crate::option::Option::None => crate::result::Result::Err(BorrowError {}),
            }
        }
        #[inline]
        pub const fn borrow_mut(&self) -> RefMut<'_, T> {
            match self.try_borrow_mut() {
                crate::result::Result::Ok(b) => b,
                crate::result::Result::Err(e) => panic!("{e}"),
            }
        }
        #[inline]
        pub const fn try_borrow_mut(&self) -> crate::result::Result<RefMut<'_, T>, BorrowMutError> {
            match BorrowRefMut::new(&self.borrow) {
                crate::option::Option::Some(borrow) => {
                    crate::result::Result::Ok(RefMut { value: self.value.get(), borrow })
                }
                crate::option::Option::None => crate::result::Result::Err(BorrowMutError {}),
            }
        }
        #[inline]
        pub const unsafe fn try_borrow_unguarded(&self) -> crate::result::Result<&T, BorrowError> {
            if self.borrow.get() < 0 {
                return crate::result::Result::Err(BorrowError {});
            }
            crate::result::Result::Ok(unsafe { &*self.value.get() })
        }
        #[inline]
        pub const fn get_mut(&mut self) -> &mut T {
            self.value.get_mut()
        }
        #[inline]
        pub const fn as_ptr(&self) -> *mut T {
            self.value.get()
        }
    }
    impl<T: ?Sized + crate::cmp::PartialEq> crate::cmp::PartialEq for RefCell<T> {
        fn eq(&self, other: &RefCell<T>) -> bool {
            *self.borrow() == *other.borrow()
        }
    }
    impl<T: ?Sized + crate::cmp::Eq> crate::cmp::Eq for RefCell<T> {}
    impl<T: ?Sized + crate::cmp::PartialOrd> crate::cmp::PartialOrd for RefCell<T> {
        fn partial_cmp(&self, other: &RefCell<T>) -> crate::option::Option<crate::cmp::Ordering> {
            crate::cmp::PartialOrd::partial_cmp(&*self.borrow(), &*other.borrow())
        }
    }
    impl<T: ?Sized + crate::cmp::Ord> crate::cmp::Ord for RefCell<T> {
        fn cmp(&self, other: &RefCell<T>) -> crate::cmp::Ordering {
            crate::cmp::Ord::cmp(&*self.borrow(), &*other.borrow())
        }
    }
    impl<T: crate::clone::Clone> crate::clone::Clone for RefCell<T> {
        fn clone(&self) -> RefCell<T> {
            RefCell::new(crate::clone::Clone::clone(&*self.borrow()))
        }
    }
    const impl<T> crate::convert::From<T> for RefCell<T> {
        #[inline]
        fn from(t: T) -> RefCell<T> {
            RefCell::new(t)
        }
    }
    const impl<T: crate::default::Default> crate::default::Default for RefCell<T> {
        fn default() -> RefCell<T> {
            RefCell::new(T::default())
        }
    }
    impl<T: ?Sized + crate::fmt::Debug> crate::fmt::Debug for RefCell<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            let mut d = f.debug_struct("RefCell");
            match self.try_borrow() {
                crate::result::Result::Ok(borrow) => d.field("value", &borrow),
                crate::result::Result::Err(_) => d.field("value", &format_args!("<borrowed>")),
            };
            d.finish()
        }
    }

    pub struct OnceCell<T> {
        inner: UnsafeCell<crate::option::Option<T>>,
    }

    impl<T> OnceCell<T> {
        #[inline]
        pub const fn new() -> OnceCell<T> {
            OnceCell {
                inner: UnsafeCell::new(crate::option::Option::None),
            }
        }
        #[inline]
        pub fn get(&self) -> crate::option::Option<&T> {
            unsafe { (*self.inner.get()).as_ref() }
        }
        #[inline]
        pub fn get_mut(&mut self) -> crate::option::Option<&mut T> {
            self.inner.get_mut().as_mut()
        }
        pub fn set(&self, value: T) -> crate::result::Result<(), T> {
            if self.get().is_some() {
                return crate::result::Result::Err(value);
            }
            unsafe { *self.inner.get() = crate::option::Option::Some(value) };
            crate::result::Result::Ok(())
        }
        #[cold]
        #[inline(never)]
        fn try_init<F: FnOnce() -> crate::result::Result<T, E>, E>(
            &self,
            f: F,
        ) -> crate::result::Result<&T, E> {
            let val = f()?;
            if self.set(val).is_err() {
                panic!("reentrant init");
            }
            crate::result::Result::Ok(self.get().unwrap())
        }
        #[inline]
        pub fn get_or_init<F: FnOnce() -> T>(&self, f: F) -> &T {
            if let crate::option::Option::Some(v) = self.get() {
                return v;
            }
            match self.try_init(|| crate::result::Result::Ok::<T, crate::convert::Infallible>(f())) {
                crate::result::Result::Ok(v) => v,
                crate::result::Result::Err(e) => match e {},
            }
        }
        #[inline]
        #[unstable(feature = "once_cell_get_mut")]
        pub fn get_mut_or_init<F: FnOnce() -> T>(&mut self, f: F) -> &mut T {
            self.get_or_init(f);
            self.get_mut().unwrap()
        }
        #[unstable(feature = "once_cell_try")]
        pub fn get_or_try_init<F: FnOnce() -> crate::result::Result<T, E>, E>(
            &self,
            f: F,
        ) -> crate::result::Result<&T, E> {
            match self.get() {
                crate::option::Option::Some(v) => crate::result::Result::Ok(v),
                crate::option::Option::None => self.try_init(f),
            }
        }
        #[inline]
        pub const fn into_inner(self) -> crate::option::Option<T> {
            self.inner.into_inner()
        }
        #[inline]
        pub const fn take(&mut self) -> crate::option::Option<T> {
            self.inner.get_mut().take()
        }
    }

    const impl<T> crate::default::Default for OnceCell<T> {
        fn default() -> OnceCell<T> {
            OnceCell::new()
        }
    }
    const impl<T> crate::convert::From<T> for OnceCell<T> {
        fn from(value: T) -> OnceCell<T> {
            OnceCell {
                inner: UnsafeCell::new(crate::option::Option::Some(value)),
            }
        }
    }
    impl<T: crate::clone::Clone> crate::clone::Clone for OnceCell<T> {
        fn clone(&self) -> OnceCell<T> {
            OnceCell {
                inner: UnsafeCell::new(self.get().cloned()),
            }
        }
    }
    impl<T: crate::cmp::PartialEq> crate::cmp::PartialEq for OnceCell<T> {
        fn eq(&self, other: &OnceCell<T>) -> bool {
            self.get() == other.get()
        }
    }
    impl<T: crate::cmp::Eq> crate::cmp::Eq for OnceCell<T> {}
    impl<T: crate::fmt::Debug> crate::fmt::Debug for OnceCell<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            let mut d = f.debug_tuple("OnceCell");
            match self.get() {
                crate::option::Option::Some(v) => d.field(v),
                crate::option::Option::None => d.field(&format_args!("<uninit>")),
            };
            d.finish()
        }
    }

    enum State<T, F> {
        Uninit(F),
        Init(T),
        Poisoned,
    }

    pub struct LazyCell<T, F = fn() -> T> {
        state: UnsafeCell<State<T, F>>,
    }

    #[cfg(badc_next)]
    impl<T, F> LazyCell<T, F> {
        pub(crate) const fn __from_value(value: T) -> LazyCell<T, F> {
            LazyCell { state: UnsafeCell::new(State::Init(value)) }
        }
    }

    impl<T, F: FnOnce() -> T> LazyCell<T, F> {
        #[inline]
        pub const fn new(f: F) -> LazyCell<T, F> {
            LazyCell {
                state: UnsafeCell::new(State::Uninit(f)),
            }
        }
        #[unstable(feature = "lazy_cell_into_inner")]
        pub fn into_inner(this: LazyCell<T, F>) -> crate::result::Result<T, F> {
            match this.state.into_inner() {
                State::Init(data) => crate::result::Result::Ok(data),
                State::Uninit(f) => crate::result::Result::Err(f),
                State::Poisoned => LazyCell::<T, F>::poisoned(),
            }
        }
        #[inline]
        pub fn force(this: &LazyCell<T, F>) -> &T {
            match unsafe { &*this.state.get() } {
                State::Init(data) => data,
                State::Uninit(_) => unsafe { LazyCell::init(this) },
                State::Poisoned => LazyCell::<T, F>::poisoned(),
            }
        }
        #[inline]
        pub fn force_mut(this: &mut LazyCell<T, F>) -> &mut T {
            LazyCell::force(this);
            match this.state.get_mut() {
                State::Init(data) => data,
                _ => LazyCell::<T, F>::poisoned(),
            }
        }
        /// Runs the initializer. The state is poisoned while it runs, so an initializer that
        /// panics or uses the cell leaves no second call possible.
        #[cold]
        unsafe fn init(this: &LazyCell<T, F>) -> &T {
            let State::Uninit(f) = (unsafe { crate::ptr::replace(this.state.get(), State::Poisoned) })
            else {
                unreachable!()
            };
            let data = f();
            unsafe { crate::ptr::write(this.state.get(), State::Init(data)) };
            match unsafe { &*this.state.get() } {
                State::Init(data) => data,
                _ => unreachable!(),
            }
        }
        #[cold]
        fn poisoned() -> ! {
            panic!("LazyCell instance has previously been poisoned")
        }
    }
    impl<T, F> LazyCell<T, F> {
        #[inline]
        pub fn get(this: &LazyCell<T, F>) -> crate::option::Option<&T> {
            match unsafe { &*this.state.get() } {
                State::Init(data) => crate::option::Option::Some(data),
                _ => crate::option::Option::None,
            }
        }
        #[inline]
        pub fn get_mut(this: &mut LazyCell<T, F>) -> crate::option::Option<&mut T> {
            match this.state.get_mut() {
                State::Init(data) => crate::option::Option::Some(data),
                _ => crate::option::Option::None,
            }
        }
    }

    impl<T, F: FnOnce() -> T> crate::ops::Deref for LazyCell<T, F> {
        type Target = T;
        #[inline]
        fn deref(&self) -> &T {
            LazyCell::force(self)
        }
    }
    impl<T, F: FnOnce() -> T> crate::ops::DerefMut for LazyCell<T, F> {
        #[inline]
        fn deref_mut(&mut self) -> &mut T {
            LazyCell::force_mut(self)
        }
    }
    const impl<T: crate::default::Default> crate::default::Default for LazyCell<T> {
        fn default() -> LazyCell<T> {
            LazyCell::new(T::default)
        }
    }
    impl<T: crate::fmt::Debug, F> crate::fmt::Debug for LazyCell<T, F> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            let mut d = f.debug_tuple("LazyCell");
            match LazyCell::get(self) {
                crate::option::Option::Some(data) => d.field(data),
                crate::option::Option::None => d.field(&format_args!("<uninit>")),
            };
            d.finish()
        }
    }
}

pub mod pin {
    use crate::cmp::{Eq, Ord, Ordering, PartialEq, PartialOrd};
    use crate::ops::{Deref, DerefMut};

    #[derive(Copy, Clone)]
    #[repr(transparent)]
    pub struct Pin<Ptr> {
        pub pointer: Ptr,
    }

    impl<Ptr: crate::ops::CoerceUnsized<U>, U> crate::ops::CoerceUnsized<Pin<U>> for Pin<Ptr> {}

    impl<Ptr: Deref<Target: crate::marker::Unpin>> Pin<Ptr> {
        #[inline]
        pub const fn new(pointer: Ptr) -> Pin<Ptr> {
            Pin { pointer }
        }
        #[inline]
        pub const fn into_inner(pin: Pin<Ptr>) -> Ptr {
            pin.pointer
        }
    }

    impl<Ptr: Deref> Pin<Ptr> {
        #[inline]
        pub const unsafe fn new_unchecked(pointer: Ptr) -> Pin<Ptr> {
            Pin { pointer }
        }
        #[inline]
        pub const unsafe fn into_inner_unchecked(pin: Pin<Ptr>) -> Ptr {
            pin.pointer
        }
        #[inline]
        pub const fn as_ref(&self) -> Pin<&Ptr::Target> {
            Pin { pointer: &*self.pointer }
        }
    }

    impl<Ptr: DerefMut> Pin<Ptr> {
        #[inline]
        pub const fn as_mut(&mut self) -> Pin<&mut Ptr::Target> {
            Pin { pointer: &mut *self.pointer }
        }
        #[inline]
        pub const fn as_deref_mut(self: Pin<&mut Self>) -> Pin<&mut Ptr::Target> {
            unsafe { self.get_unchecked_mut() }.as_mut()
        }
        #[inline]
        pub fn set(&mut self, value: Ptr::Target)
        where
            Ptr::Target: Sized,
        {
            *self.pointer = value;
        }
    }

    impl<'a, T: ?Sized> Pin<&'a T> {
        #[inline]
        pub const fn get_ref(self) -> &'a T {
            self.pointer
        }
        #[inline]
        pub unsafe fn map_unchecked<U: ?Sized, F: FnOnce(&T) -> &U>(self, func: F) -> Pin<&'a U> {
            Pin { pointer: func(self.pointer) }
        }
    }

    impl<'a, T: ?Sized> Pin<&'a mut T> {
        #[inline]
        pub const fn into_ref(self) -> Pin<&'a T> {
            Pin { pointer: self.pointer }
        }
        #[inline]
        pub const fn get_mut(self) -> &'a mut T
        where
            T: crate::marker::Unpin,
        {
            self.pointer
        }
        #[inline]
        pub const unsafe fn get_unchecked_mut(self) -> &'a mut T {
            self.pointer
        }
        #[inline]
        pub unsafe fn map_unchecked_mut<U: ?Sized, F: FnOnce(&mut T) -> &mut U>(
            self,
            func: F,
        ) -> Pin<&'a mut U> {
            Pin { pointer: func(self.pointer) }
        }
    }

    impl<T: ?Sized> Pin<&'static T> {
        #[inline]
        pub const fn static_ref(r: &'static T) -> Pin<&'static T> {
            Pin { pointer: r }
        }
    }

    impl<T: ?Sized> Pin<&'static mut T> {
        #[inline]
        pub const fn static_mut(r: &'static mut T) -> Pin<&'static mut T> {
            Pin { pointer: r }
        }
    }

    unsafe impl<Ptr: crate::ops::DerefPure> crate::ops::DerefPure for Pin<Ptr> {}
    const impl<Ptr: Deref> Deref for Pin<Ptr> {
        type Target = Ptr::Target;
        #[inline]
        fn deref(&self) -> &Ptr::Target {
            &*self.pointer
        }
    }

    const impl<Ptr: DerefMut<Target: crate::marker::Unpin>> DerefMut for Pin<Ptr> {
        #[inline]
        fn deref_mut(&mut self) -> &mut Ptr::Target {
            &mut *self.pointer
        }
    }

    impl<Ptr: Deref, Q: Deref> PartialEq<Pin<Q>> for Pin<Ptr>
    where
        Ptr::Target: PartialEq<Q::Target>,
    {
        fn eq(&self, other: &Pin<Q>) -> bool {
            PartialEq::eq(&*self.pointer, &*other.pointer)
        }
    }

    impl<Ptr: Deref<Target: Eq>> Eq for Pin<Ptr> {}

    impl<Ptr: Deref, Q: Deref> PartialOrd<Pin<Q>> for Pin<Ptr>
    where
        Ptr::Target: PartialOrd<Q::Target>,
    {
        fn partial_cmp(&self, other: &Pin<Q>) -> crate::option::Option<Ordering> {
            PartialOrd::partial_cmp(&*self.pointer, &*other.pointer)
        }
    }

    impl<Ptr: Deref<Target: Ord>> Ord for Pin<Ptr> {
        fn cmp(&self, other: &Self) -> Ordering {
            Ord::cmp(&*self.pointer, &*other.pointer)
        }
    }

    impl<Ptr: Deref<Target: crate::hash::Hash>> crate::hash::Hash for Pin<Ptr> {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            crate::hash::Hash::hash(&*self.pointer, state);
        }
    }
}

pub mod hint {
    pub const fn black_box<T>(dummy: T) -> T {
        dummy
    }
    #[cold]
    #[inline]
    pub const fn cold_path() {}
    #[inline]
    pub const fn likely(b: bool) -> bool { b }
    #[inline]
    pub const fn unlikely(b: bool) -> bool { b }
    #[inline]
    pub const unsafe fn assert_unchecked(_cond: bool) {}
    pub const unsafe fn unreachable_unchecked() -> ! {
        panic!("entered unreachable_unchecked")
    }
    #[rustc_intrinsic]
    pub fn spin_loop() {}
    #[inline]
    pub const fn select_unpredictable<T>(condition: bool, true_val: T, false_val: T) -> T {
        if condition { true_val } else { false_val }
    }
}

pub mod intrinsics {
    /// Whether the primary crate checks the overflow of integers.
    #[cfg(badc_next)]
    #[rustc_intrinsic]
    pub const fn overflow_checks() -> bool;
    #[inline]
    pub const fn likely(b: bool) -> bool { b }
    #[inline]
    pub const fn unlikely(b: bool) -> bool { b }
    #[cold]
    #[inline]
    pub const fn cold_path() {}
    #[inline]
    pub const unsafe fn assume(_b: bool) {}
    #[inline]
    pub const fn black_box<T>(dummy: T) -> T { dummy }
    #[inline]
    pub fn abort() -> ! {
        panic!("intrinsic abort")
    }
    #[inline]
    pub unsafe fn unreachable() -> ! {
        panic!("entered intrinsics::unreachable")
    }
    #[inline]
    pub const fn select_unpredictable<T>(b: bool, true_val: T, false_val: T) -> T {
        if b { true_val } else { false_val }
    }
    #[inline]
    pub unsafe fn copy<T>(src: *const T, dst: *mut T, count: usize) {
        unsafe { crate::ptr::copy(src, dst, count) }
    }
    #[inline]
    pub const unsafe fn copy_nonoverlapping<T>(src: *const T, dst: *mut T, count: usize) {
        unsafe { crate::ptr::copy_nonoverlapping(src, dst, count) }
    }
    #[inline]
    pub unsafe fn write_bytes<T>(dst: *mut T, val: u8, count: usize) {
        unsafe { crate::ptr::write_bytes(dst, val, count) }
    }
    #[inline]
    #[rustc_promotable]
    pub const fn size_of<T>() -> usize {
        crate::mem::size_of::<T>()
    }
    #[inline]
    #[rustc_promotable]
    pub const fn align_of<T>() -> usize {
        crate::mem::align_of::<T>()
    }
    #[inline]
    pub const fn needs_drop<T: ?Sized>() -> bool {
        crate::mem::needs_drop::<T>()
    }
    #[inline]
    pub const fn forget<T>(arg: T) {
        crate::mem::forget(arg)
    }
    #[inline]
    pub unsafe fn transmute<Src, Dst>(src: Src) -> Dst {
        unsafe { crate::mem::transmute::<Src, Dst>(src) }
    }
    #[inline]
    pub unsafe fn transmute_unchecked<Src, Dst>(src: Src) -> Dst {
        unsafe { crate::mem::transmute::<Src, Dst>(src) }
    }
    #[inline]
    pub const fn type_name<T: ?Sized>() -> &'static str {
        crate::any::type_name::<T>()
    }
    #[inline]
    pub const fn type_id<T: ?Sized + 'static>() -> crate::any::TypeId {
        crate::any::TypeId::of::<T>()
    }
    #[inline]
    #[track_caller]
    pub const fn caller_location() -> &'static crate::panic::Location<'static> {
        crate::panic::Location::caller()
    }
    #[inline]
    pub const fn ptr_guaranteed_cmp<T>(ptr: *const T, other: *const T) -> u8 {
        if (ptr as usize) == (other as usize) { 1 } else { 0 }
    }
    #[inline]
    pub const unsafe fn unchecked_add<T: crate::ops::Add<Output = T>>(x: T, y: T) -> T { x + y }
    #[inline]
    pub const unsafe fn unchecked_sub<T: crate::ops::Sub<Output = T>>(x: T, y: T) -> T { x - y }
    #[inline]
    pub const unsafe fn unchecked_mul<T: crate::ops::Mul<Output = T>>(x: T, y: T) -> T { x * y }
    #[inline]
    pub const unsafe fn unchecked_div<T: crate::ops::Div<Output = T>>(x: T, y: T) -> T { x / y }
    #[inline]
    pub const unsafe fn unchecked_rem<T: crate::ops::Rem<Output = T>>(x: T, y: T) -> T { x % y }
    #[inline]
    pub const unsafe fn exact_div<T: crate::ops::Div<Output = T>>(x: T, y: T) -> T { x / y }
    #[inline]
    pub const fn wrapping_add<T: crate::ops::Add<Output = T>>(x: T, y: T) -> T { x + y }
    #[inline]
    pub const fn wrapping_sub<T: crate::ops::Sub<Output = T>>(x: T, y: T) -> T { x - y }
    #[inline]
    pub const fn wrapping_mul<T: crate::ops::Mul<Output = T>>(x: T, y: T) -> T { x * y }
    #[inline]
    #[rustc_intrinsic]
    #[cfg(not(badc_next))]
    pub const fn discriminant_value<T>(_v: &T) -> isize { 0 }
    #[rustc_intrinsic]
    #[cfg(badc_next)]
    pub const fn discriminant_value<T>(
        _v: &T,
    ) -> <T as crate::marker::DiscriminantKind>::Discriminant {
        panic!("discriminant_value intrinsic")
    }
}

