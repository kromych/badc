pub mod marker {
    pub trait PointeeSized {}
    impl<T: ?Sized> PointeeSized for T {}
    pub trait MetaSized: PointeeSized {}
    impl<T: ?Sized> MetaSized for T {}
    pub trait Sized: MetaSized {}
    pub trait Copy {}
    pub trait Send {}
    pub trait Sync {}
    pub trait Unpin {}
    pub struct PhantomData<T: ?Sized>;
    impl<T: ?Sized> crate::marker::Copy for PhantomData<T> {}
    impl<T: ?Sized> crate::clone::Clone for PhantomData<T> {
        fn clone(&self) -> PhantomData<T> { PhantomData }
    }
    impl<T: ?Sized> crate::default::Default for PhantomData<T> {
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
            f.write_str("PhantomData")
        }
    }
    impl<T: ?Sized> crate::hash::Hash for PhantomData<T> {
        fn hash<H: crate::hash::Hasher>(&self, _state: &mut H) {}
    }
    #[derive(Copy, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
    pub struct PhantomPinned;
}

pub mod cmp {
    use crate::option::Option;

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
        pub fn then_with<F: FnOnce() -> Ordering>(self, f: F) -> Ordering {
            match self {
                Ordering::Equal => f(),
                _ => self,
            }
        }
    }

    pub trait PartialEq<Rhs = Self> {
        fn eq(&self, other: &Rhs) -> bool;
        fn ne(&self, other: &Rhs) -> bool {
            !<Self as PartialEq<Rhs>>::eq(self, other)
        }
    }

    pub trait Eq: PartialEq<Self> {}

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
        fn max(self, other: Self) -> Self {
            if Ord::cmp(&self, &other).is_ge() { self } else { other }
        }
        fn min(self, other: Self) -> Self {
            if Ord::cmp(&self, &other).is_le() { self } else { other }
        }
        fn clamp(self, min: Self, max: Self) -> Self {
            if Ord::cmp(&self, &min).is_lt() {
                min
            } else if Ord::cmp(&self, &max).is_gt() {
                max
            } else {
                self
            }
        }
    }

    macro_rules! impl_prim_ord {
        ($($t:ty),*) => {
            $(
                impl PartialEq for $t {
                    #[inline]
                    fn eq(&self, other: &$t) -> bool { *self == *other }
                }
                impl Eq for $t {}
                impl PartialOrd for $t {
                    #[inline]
                    fn partial_cmp(&self, other: &$t) -> Option<Ordering> {
                        Option::Some(Ord::cmp(self, other))
                    }
                }
                impl Ord for $t {
                    #[inline]
                    fn cmp(&self, other: &$t) -> Ordering {
                        if *self < *other {
                            Ordering::Less
                        } else if *self > *other {
                            Ordering::Greater
                        } else {
                            Ordering::Equal
                        }
                    }
                }
            )*
        };
    }

    impl_prim_ord!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, bool, char);

    impl PartialEq for () { fn eq(&self, _other: &()) -> bool { true } }
    impl Eq for () {}
    impl PartialOrd for () { fn partial_cmp(&self, _other: &()) -> Option<Ordering> { Option::Some(Ordering::Equal) } }
    impl Ord for () { fn cmp(&self, _other: &()) -> Ordering { Ordering::Equal } }

    impl PartialEq for ! { fn eq(&self, _other: &!) -> bool { match *self {} } }
    impl Eq for ! {}
    impl PartialOrd for ! { fn partial_cmp(&self, _other: &!) -> Option<Ordering> { match *self {} } }
    impl Ord for ! { fn cmp(&self, _other: &!) -> Ordering { match *self {} } }

    impl PartialEq for f32 { fn eq(&self, other: &f32) -> bool { *self == *other } }
    impl PartialOrd for f32 {
        fn partial_cmp(&self, other: &f32) -> Option<Ordering> {
            if *self < *other { Option::Some(Ordering::Less) }
            else if *self > *other { Option::Some(Ordering::Greater) }
            else if *self == *other { Option::Some(Ordering::Equal) }
            else { Option::None }
        }
    }
    impl PartialEq for f64 { fn eq(&self, other: &f64) -> bool { *self == *other } }
    impl PartialOrd for f64 {
        fn partial_cmp(&self, other: &f64) -> Option<Ordering> {
            if *self < *other { Option::Some(Ordering::Less) }
            else if *self > *other { Option::Some(Ordering::Greater) }
            else if *self == *other { Option::Some(Ordering::Equal) }
            else { Option::None }
        }
    }
    impl PartialEq for &str {
        fn eq(&self, other: &&str) -> bool { *self == *other }
    }
    impl Eq for &str {}
    impl PartialOrd for &str {
        fn partial_cmp(&self, other: &&str) -> Option<Ordering> {
            Option::Some(Ord::cmp(self, other))
        }
    }
    impl Ord for &str {
        fn cmp(&self, other: &&str) -> Ordering {
            let a = self.as_bytes();
            let b = other.as_bytes();
            let n = if a.len() < b.len() { a.len() } else { b.len() };
            let mut i: usize = 0;
            while i < n {
                if a[i] < b[i] { return Ordering::Less; }
                if a[i] > b[i] { return Ordering::Greater; }
                i += 1;
            }
            Ord::cmp(&a.len(), &b.len())
        }
    }
    impl<T: PartialEq + ?Sized> PartialEq for &T {
        #[inline]
        fn eq(&self, other: &&T) -> bool { <T as PartialEq>::eq(*self, *other) }
    }
    impl<A: PartialEq<B> + ?Sized, B: ?Sized> PartialEq<&B> for &A {
        #[inline]
        fn eq(&self, other: &&B) -> bool { <A as PartialEq<B>>::eq(*self, *other) }
    }
    impl<T: Eq + ?Sized> Eq for &T {}
    impl<T: PartialOrd + ?Sized> PartialOrd for &T {
        #[inline]
        fn partial_cmp(&self, other: &&T) -> Option<Ordering> { PartialOrd::partial_cmp(*self, *other) }
    }
    impl<T: Ord + ?Sized> Ord for &T {
        #[inline]
        fn cmp(&self, other: &&T) -> Ordering { Ord::cmp(*self, *other) }
    }
    impl<T: PartialEq + ?Sized> PartialEq for &mut T {
        #[inline]
        fn eq(&self, other: &&mut T) -> bool { <T as PartialEq>::eq(&**self, &**other) }
    }
    impl<T: Eq + ?Sized> Eq for &mut T {}
    impl<T: PartialOrd + ?Sized> PartialOrd for &mut T {
        #[inline]
        fn partial_cmp(&self, other: &&mut T) -> Option<Ordering> { <T as PartialOrd>::partial_cmp(&**self, &**other) }
    }
    impl<T: Ord> Ord for &mut T {
        #[inline]
        fn cmp(&self, other: &&mut T) -> Ordering { <T as Ord>::cmp(&**self, &**other) }
    }
    impl<A: PartialEq, B: PartialEq> PartialEq for (A, B) {
        #[inline]
        fn eq(&self, other: &(A, B)) -> bool {
            PartialEq::eq(&self.0, &other.0) && PartialEq::eq(&self.1, &other.1)
        }
    }
    impl<A: Eq, B: Eq> Eq for (A, B) {}
    impl<A: PartialOrd, B: PartialOrd> PartialOrd for (A, B) {
        #[inline]
        fn partial_cmp(&self, other: &(A, B)) -> Option<Ordering> {
            match PartialOrd::partial_cmp(&self.0, &other.0) {
                Option::Some(Ordering::Equal) => PartialOrd::partial_cmp(&self.1, &other.1),
                other => other,
            }
        }
    }
    impl<A: Ord, B: Ord> Ord for (A, B) {
        #[inline]
        fn cmp(&self, other: &(A, B)) -> Ordering {
            match Ord::cmp(&self.0, &other.0) {
                Ordering::Equal => Ord::cmp(&self.1, &other.1),
                other => other,
            }
        }
    }
    impl<A: PartialEq, B: PartialEq, C: PartialEq> PartialEq for (A, B, C) {
        fn eq(&self, other: &(A, B, C)) -> bool {
            PartialEq::eq(&self.0, &other.0)
                && PartialEq::eq(&self.1, &other.1)
                && PartialEq::eq(&self.2, &other.2)
        }
    }
    impl<A: Eq, B: Eq, C: Eq> Eq for (A, B, C) {}
    impl<A: PartialOrd, B: PartialOrd, C: PartialOrd> PartialOrd for (A, B, C) {
        fn partial_cmp(&self, other: &(A, B, C)) -> Option<Ordering> {
            match PartialOrd::partial_cmp(&self.0, &other.0) {
                Option::Some(Ordering::Equal) => match PartialOrd::partial_cmp(&self.1, &other.1) {
                    Option::Some(Ordering::Equal) => PartialOrd::partial_cmp(&self.2, &other.2),
                    other => other,
                },
                other => other,
            }
        }
    }
    impl<A: Ord, B: Ord, C: Ord> Ord for (A, B, C) {
        fn cmp(&self, other: &(A, B, C)) -> Ordering {
            match Ord::cmp(&self.0, &other.0) {
                Ordering::Equal => match Ord::cmp(&self.1, &other.1) {
                    Ordering::Equal => Ord::cmp(&self.2, &other.2),
                    other => other,
                },
                other => other,
            }
        }
    }
    impl<A: PartialEq, B: PartialEq, C: PartialEq, D: PartialEq> PartialEq for (A, B, C, D) {
        fn eq(&self, other: &(A, B, C, D)) -> bool {
            PartialEq::eq(&self.0, &other.0)
                && PartialEq::eq(&self.1, &other.1)
                && PartialEq::eq(&self.2, &other.2)
                && PartialEq::eq(&self.3, &other.3)
        }
    }
    impl<A: Eq, B: Eq, C: Eq, D: Eq> Eq for (A, B, C, D) {}
    impl<A: PartialOrd, B: PartialOrd, C: PartialOrd, D: PartialOrd> PartialOrd for (A, B, C, D) {
        fn partial_cmp(&self, other: &(A, B, C, D)) -> Option<Ordering> {
            match PartialOrd::partial_cmp(&self.0, &other.0) {
                Option::Some(Ordering::Equal) => match PartialOrd::partial_cmp(&self.1, &other.1) {
                    Option::Some(Ordering::Equal) => match PartialOrd::partial_cmp(&self.2, &other.2) {
                        Option::Some(Ordering::Equal) => PartialOrd::partial_cmp(&self.3, &other.3),
                        other => other,
                    },
                    other => other,
                },
                other => other,
            }
        }
    }
    impl<A: Ord, B: Ord, C: Ord, D: Ord> Ord for (A, B, C, D) {
        fn cmp(&self, other: &(A, B, C, D)) -> Ordering {
            match Ord::cmp(&self.0, &other.0) {
                Ordering::Equal => match Ord::cmp(&self.1, &other.1) {
                    Ordering::Equal => match Ord::cmp(&self.2, &other.2) {
                        Ordering::Equal => Ord::cmp(&self.3, &other.3),
                        other => other,
                    },
                    other => other,
                },
                other => other,
            }
        }
    }
    impl<A: PartialEq, B: PartialEq, C: PartialEq, D: PartialEq, E: PartialEq> PartialEq for (A, B, C, D, E) {
        fn eq(&self, other: &(A, B, C, D, E)) -> bool {
            PartialEq::eq(&self.0, &other.0)
                && PartialEq::eq(&self.1, &other.1)
                && PartialEq::eq(&self.2, &other.2)
                && PartialEq::eq(&self.3, &other.3)
                && PartialEq::eq(&self.4, &other.4)
        }
    }
    impl<A: Eq, B: Eq, C: Eq, D: Eq, E: Eq> Eq for (A, B, C, D, E) {}
    impl<A: PartialOrd, B: PartialOrd, C: PartialOrd, D: PartialOrd, E: PartialOrd> PartialOrd for (A, B, C, D, E) {
        fn partial_cmp(&self, other: &(A, B, C, D, E)) -> Option<Ordering> {
            match PartialOrd::partial_cmp(&self.0, &other.0) {
                Option::Some(Ordering::Equal) => match PartialOrd::partial_cmp(&self.1, &other.1) {
                    Option::Some(Ordering::Equal) => match PartialOrd::partial_cmp(&self.2, &other.2) {
                        Option::Some(Ordering::Equal) => match PartialOrd::partial_cmp(&self.3, &other.3) {
                            Option::Some(Ordering::Equal) => PartialOrd::partial_cmp(&self.4, &other.4),
                            other => other,
                        },
                        other => other,
                    },
                    other => other,
                },
                other => other,
            }
        }
    }
    impl<A: Ord, B: Ord, C: Ord, D: Ord, E: Ord> Ord for (A, B, C, D, E) {
        fn cmp(&self, other: &(A, B, C, D, E)) -> Ordering {
            match Ord::cmp(&self.0, &other.0) {
                Ordering::Equal => match Ord::cmp(&self.1, &other.1) {
                    Ordering::Equal => match Ord::cmp(&self.2, &other.2) {
                        Ordering::Equal => match Ord::cmp(&self.3, &other.3) {
                            Ordering::Equal => Ord::cmp(&self.4, &other.4),
                            other => other,
                        },
                        other => other,
                    },
                    other => other,
                },
                other => other,
            }
        }
    }
    macro_rules! __impl_tuple_cmp {
        ($($T:ident $idx:tt),+) => {
            impl<$($T: PartialEq),+> PartialEq for ($($T,)+) {
                fn eq(&self, other: &($($T,)+)) -> bool {
                    $(if !PartialEq::eq(&self.$idx, &other.$idx) { return false; })+
                    true
                }
            }
            impl<$($T: Eq),+> Eq for ($($T,)+) {}
            impl<$($T: PartialOrd),+> PartialOrd for ($($T,)+) {
                fn partial_cmp(&self, other: &($($T,)+)) -> Option<Ordering> {
                    $(
                        match PartialOrd::partial_cmp(&self.$idx, &other.$idx) {
                            Option::Some(Ordering::Equal) => {}
                            ord => return ord,
                        }
                    )+
                    Option::Some(Ordering::Equal)
                }
            }
            impl<$($T: Ord),+> Ord for ($($T,)+) {
                fn cmp(&self, other: &($($T,)+)) -> Ordering {
                    $(
                        match Ord::cmp(&self.$idx, &other.$idx) {
                            Ordering::Equal => {}
                            ord => return ord,
                        }
                    )+
                    Ordering::Equal
                }
            }
        };
    }
    __impl_tuple_cmp!(A 0, B 1, C 2, D 3, E 4, F 5);
    __impl_tuple_cmp!(A 0, B 1, C 2, D 3, E 4, F 5, G 6);
    __impl_tuple_cmp!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7);
    __impl_tuple_cmp!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8);
    __impl_tuple_cmp!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9);
    __impl_tuple_cmp!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10);
    __impl_tuple_cmp!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10, L 11);
    impl<T: PartialEq> PartialEq for Option<T> {
        fn eq(&self, other: &Option<T>) -> bool {
            match (self, other) {
                (Option::Some(a), Option::Some(b)) => PartialEq::eq(a, b),
                (Option::None, Option::None) => true,
                _ => false,
            }
        }
    }
    impl<T: Eq> Eq for Option<T> {}
    impl<T: PartialOrd> PartialOrd for Option<T> {
        fn partial_cmp(&self, other: &Option<T>) -> Option<Ordering> {
            match (self, other) {
                (Option::Some(a), Option::Some(b)) => PartialOrd::partial_cmp(a, b),
                (Option::Some(_), Option::None) => Option::Some(Ordering::Greater),
                (Option::None, Option::Some(_)) => Option::Some(Ordering::Less),
                (Option::None, Option::None) => Option::Some(Ordering::Equal),
            }
        }
    }
    impl<T: Ord> Ord for Option<T> {
        fn cmp(&self, other: &Option<T>) -> Ordering {
            match (self, other) {
                (Option::Some(a), Option::Some(b)) => Ord::cmp(a, b),
                (Option::Some(_), Option::None) => Ordering::Greater,
                (Option::None, Option::Some(_)) => Ordering::Less,
                (Option::None, Option::None) => Ordering::Equal,
            }
        }
    }
    impl<T: PartialEq + ?Sized> PartialEq for crate::boxed::Box<T> {
        fn eq(&self, other: &crate::boxed::Box<T>) -> bool { <T as PartialEq>::eq(&**self, &**other) }
    }
    impl<T: Eq + ?Sized> Eq for crate::boxed::Box<T> {}
    impl<T: PartialOrd + ?Sized> PartialOrd for crate::boxed::Box<T> {
        fn partial_cmp(&self, other: &crate::boxed::Box<T>) -> Option<Ordering> { <T as PartialOrd>::partial_cmp(&**self, &**other) }
    }
    impl<T: Ord + ?Sized> Ord for crate::boxed::Box<T> {
        fn cmp(&self, other: &crate::boxed::Box<T>) -> Ordering { <T as Ord>::cmp(&**self, &**other) }
    }
    impl<T: PartialEq + ?Sized> PartialEq for crate::rc::Rc<T> {
        fn eq(&self, other: &crate::rc::Rc<T>) -> bool { <T as PartialEq>::eq(&**self, &**other) }
    }
    impl<T: Eq + ?Sized> Eq for crate::rc::Rc<T> {}
    impl<T: PartialOrd + ?Sized> PartialOrd for crate::rc::Rc<T> {
        fn partial_cmp(&self, other: &crate::rc::Rc<T>) -> Option<Ordering> { <T as PartialOrd>::partial_cmp(&**self, &**other) }
    }
    impl<T: Ord + ?Sized> Ord for crate::rc::Rc<T> {
        fn cmp(&self, other: &crate::rc::Rc<T>) -> Ordering { <T as Ord>::cmp(&**self, &**other) }
    }
    impl<T: PartialEq + ?Sized> PartialEq for crate::sync::Arc<T> {
        fn eq(&self, other: &crate::sync::Arc<T>) -> bool { <T as PartialEq>::eq(&**self, &**other) }
    }
    impl<T: Eq + ?Sized> Eq for crate::sync::Arc<T> {}
    impl<T: PartialOrd + ?Sized> PartialOrd for crate::sync::Arc<T> {
        fn partial_cmp(&self, other: &crate::sync::Arc<T>) -> Option<Ordering> { <T as PartialOrd>::partial_cmp(&**self, &**other) }
    }
    impl<T: Ord + ?Sized> Ord for crate::sync::Arc<T> {
        fn cmp(&self, other: &crate::sync::Arc<T>) -> Ordering { <T as Ord>::cmp(&**self, &**other) }
    }
    impl<T: PartialEq, E: PartialEq> PartialEq for crate::result::Result<T, E> {
        fn eq(&self, other: &crate::result::Result<T, E>) -> bool {
            match (self, other) {
                (crate::result::Result::Ok(a), crate::result::Result::Ok(b)) => <T as PartialEq>::eq(a, b),
                (crate::result::Result::Err(a), crate::result::Result::Err(b)) => <E as PartialEq>::eq(a, b),
                _ => false,
            }
        }
    }
    impl<T: Eq, E: Eq> Eq for crate::result::Result<T, E> {}
    impl<T: PartialEq> PartialEq for (T,) {
        fn eq(&self, other: &(T,)) -> bool { <T as PartialEq>::eq(&self.0, &other.0) }
    }
    impl<T: Eq> Eq for (T,) {}
    macro_rules! impl_peq_tuple {
        ($($t:ident : $i:tt),+) => {
            impl<$($t: PartialEq),+> PartialEq for ($($t,)+) {
                fn eq(&self, other: &($($t,)+)) -> bool {
                    true $(&& <$t as PartialEq>::eq(&self.$i, &other.$i))+
                }
            }
            impl<$($t: Eq),+> Eq for ($($t,)+) {}
        };
    }
    impl_peq_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5);
    impl_peq_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6);
    impl_peq_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7);
    impl_peq_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8);
    impl_peq_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8, J: 9);
    impl_peq_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8, J: 9, K: 10);
    impl_peq_tuple!(A: 0, B: 1, C: 2, D: 3, E: 4, F: 5, G: 6, H: 7, I: 8, J: 9, K: 10, L: 11);
    impl<T: PartialEq<U>, U> PartialEq<crate::vec::Vec<U>> for crate::vec::Vec<T> {
        fn eq(&self, other: &crate::vec::Vec<U>) -> bool {
            let a = self.as_slice();
            let b = other.as_slice();
            if a.len() != b.len() { return false; }
            let mut i: usize = 0;
            while i < a.len() {
                if !PartialEq::eq(&a[i], &b[i]) { return false; }
                i += 1;
            }
            true
        }
    }
    impl<T: PartialEq<U>, U> PartialEq<&[U]> for crate::vec::Vec<T> {
        fn eq(&self, other: &&[U]) -> bool {
            let a = self.as_slice();
            let b = *other;
            if a.len() != b.len() { return false; }
            let mut i: usize = 0;
            while i < a.len() {
                if !PartialEq::eq(&a[i], &b[i]) { return false; }
                i += 1;
            }
            true
        }
    }
    impl<T: PartialEq<U>, U> PartialEq<[U]> for crate::vec::Vec<T> {
        fn eq(&self, other: &[U]) -> bool {
            let a = self.as_slice();
            if a.len() != other.len() { return false; }
            let mut i: usize = 0;
            while i < a.len() {
                if !PartialEq::eq(&a[i], &other[i]) { return false; }
                i += 1;
            }
            true
        }
    }
    impl<T: PartialEq<U>, U, const N: usize> PartialEq<[U; N]> for crate::vec::Vec<T> {
        fn eq(&self, other: &[U; N]) -> bool {
            let a = self.as_slice();
            if a.len() != N { return false; }
            let mut i: usize = 0;
            while i < N {
                if !PartialEq::eq(&a[i], &other[i]) { return false; }
                i += 1;
            }
            true
        }
    }
    impl<T: PartialEq<U>, U, const N: usize> PartialEq<&[U; N]> for crate::vec::Vec<T> {
        fn eq(&self, other: &&[U; N]) -> bool {
            let a = self.as_slice();
            let b = *other;
            if a.len() != N { return false; }
            let mut i: usize = 0;
            while i < N {
                if !PartialEq::eq(&a[i], &b[i]) { return false; }
                i += 1;
            }
            true
        }
    }
    impl<T: PartialEq<U>, U> PartialEq<crate::vec::Vec<U>> for [T] {
        fn eq(&self, other: &crate::vec::Vec<U>) -> bool {
            let b = other.as_slice();
            if self.len() != b.len() { return false; }
            let mut i: usize = 0;
            while i < self.len() {
                if !PartialEq::eq(&self[i], &b[i]) { return false; }
                i += 1;
            }
            true
        }
    }
    impl<T: PartialEq<U>, U> PartialEq<crate::vec::Vec<U>> for &[T] {
        fn eq(&self, other: &crate::vec::Vec<U>) -> bool {
            let a = *self;
            let b = other.as_slice();
            if a.len() != b.len() { return false; }
            let mut i: usize = 0;
            while i < a.len() {
                if !PartialEq::eq(&a[i], &b[i]) { return false; }
                i += 1;
            }
            true
        }
    }
    impl<T: PartialEq<U>, U> PartialEq<crate::vec::Vec<U>> for &mut [T] {
        fn eq(&self, other: &crate::vec::Vec<U>) -> bool {
            let a: &[T] = *self;
            let b = other.as_slice();
            if a.len() != b.len() { return false; }
            let mut i: usize = 0;
            while i < a.len() {
                if !PartialEq::eq(&a[i], &b[i]) { return false; }
                i += 1;
            }
            true
        }
    }
    impl<T: Eq> Eq for crate::vec::Vec<T> {}
    impl<T: PartialOrd> PartialOrd for crate::vec::Vec<T> {
        fn partial_cmp(&self, other: &crate::vec::Vec<T>) -> Option<Ordering> {
            let a = self.as_slice();
            let b = other.as_slice();
            let n = if a.len() < b.len() { a.len() } else { b.len() };
            let mut i: usize = 0;
            while i < n {
                match PartialOrd::partial_cmp(&a[i], &b[i]) {
                    Option::Some(Ordering::Equal) => {}
                    ord => return ord,
                }
                i += 1;
            }
            PartialOrd::partial_cmp(&a.len(), &b.len())
        }
    }
    impl<T: Ord> Ord for crate::vec::Vec<T> {
        fn cmp(&self, other: &crate::vec::Vec<T>) -> Ordering {
            let a = self.as_slice();
            let b = other.as_slice();
            let n = if a.len() < b.len() { a.len() } else { b.len() };
            let mut i: usize = 0;
            while i < n {
                let c = Ord::cmp(&a[i], &b[i]);
                if !c.is_eq() { return c; }
                i += 1;
            }
            Ord::cmp(&a.len(), &b.len())
        }
    }

    impl PartialEq for str {
        fn eq(&self, other: &str) -> bool {
            let a = self.as_bytes();
            let b = other.as_bytes();
            if a.len() != b.len() { return false; }
            let mut i: usize = 0;
            while i < a.len() {
                if a[i] != b[i] { return false; }
                i += 1;
            }
            true
        }
    }
    impl Eq for str {}
    impl PartialOrd for str {
        fn partial_cmp(&self, other: &str) -> Option<Ordering> {
            Option::Some(Ord::cmp(self, other))
        }
    }
    impl Ord for str {
        fn cmp(&self, other: &str) -> Ordering {
            let a = self.as_bytes();
            let b = other.as_bytes();
            let n = if a.len() < b.len() { a.len() } else { b.len() };
            let mut i: usize = 0;
            while i < n {
                if a[i] < b[i] { return Ordering::Less; }
                if a[i] > b[i] { return Ordering::Greater; }
                i += 1;
            }
            Ord::cmp(&a.len(), &b.len())
        }
    }
    impl<T: PartialEq<U>, U> PartialEq<[U]> for [T] {
        fn eq(&self, other: &[U]) -> bool {
            if self.len() != other.len() { return false; }
            let mut i: usize = 0;
            while i < self.len() {
                if !PartialEq::eq(&self[i], &other[i]) { return false; }
                i += 1;
            }
            true
        }
    }
    impl<T: PartialEq<U>, U, const N: usize> PartialEq<[U; N]> for [T] {
        fn eq(&self, other: &[U; N]) -> bool {
            if self.len() != N { return false; }
            let mut i: usize = 0;
            while i < N {
                if !PartialEq::eq(&self[i], &other[i]) { return false; }
                i += 1;
            }
            true
        }
    }
    impl<T: PartialEq<U>, U, const N: usize> PartialEq<[U]> for [T; N] {
        fn eq(&self, other: &[U]) -> bool {
            if N != other.len() { return false; }
            let mut i: usize = 0;
            while i < N {
                if !PartialEq::eq(&self[i], &other[i]) { return false; }
                i += 1;
            }
            true
        }
    }
    impl<T: PartialEq<U>, U, const N: usize> PartialEq<[U; N]> for [T; N] {
        fn eq(&self, other: &[U; N]) -> bool {
            let mut i: usize = 0;
            while i < N {
                if !PartialEq::eq(&self[i], &other[i]) { return false; }
                i += 1;
            }
            true
        }
    }
    impl<T: Eq, const N: usize> Eq for [T; N] {}
    impl<T: PartialOrd, const N: usize> PartialOrd for [T; N] {
        fn partial_cmp(&self, other: &[T; N]) -> Option<Ordering> {
            let mut i: usize = 0;
            while i < N {
                match <T as PartialOrd>::partial_cmp(&self[i], &other[i]) {
                    Option::Some(Ordering::Equal) => {}
                    ord => return ord,
                }
                i += 1;
            }
            Option::Some(Ordering::Equal)
        }
    }
    impl<T: Ord, const N: usize> Ord for [T; N] {
        fn cmp(&self, other: &[T; N]) -> Ordering {
            let mut i: usize = 0;
            while i < N {
                let c = <T as Ord>::cmp(&self[i], &other[i]);
                if !c.is_eq() { return c; }
                i += 1;
            }
            Ordering::Equal
        }
    }
    impl<T: Eq> Eq for [T] {}
    impl<T: PartialOrd> PartialOrd for [T] {
        fn partial_cmp(&self, other: &[T]) -> Option<Ordering> {
            let n = if self.len() < other.len() { self.len() } else { other.len() };
            let mut i: usize = 0;
            while i < n {
                match PartialOrd::partial_cmp(&self[i], &other[i]) {
                    Option::Some(Ordering::Equal) => {}
                    ord => return ord,
                }
                i += 1;
            }
            PartialOrd::partial_cmp(&self.len(), &other.len())
        }
    }
    impl<T: Ord> Ord for [T] {
        fn cmp(&self, other: &[T]) -> Ordering {
            let n = if self.len() < other.len() { self.len() } else { other.len() };
            let mut i: usize = 0;
            while i < n {
                let c = Ord::cmp(&self[i], &other[i]);
                if !c.is_eq() { return c; }
                i += 1;
            }
            Ord::cmp(&self.len(), &other.len())
        }
    }

    #[inline]
    pub fn min<T: Ord>(v1: T, v2: T) -> T {
        if Ord::cmp(&v1, &v2).is_le() { v1 } else { v2 }
    }

    #[inline]
    pub fn max<T: Ord>(v1: T, v2: T) -> T {
        if Ord::cmp(&v1, &v2).is_ge() { v1 } else { v2 }
    }

    #[inline]
    pub fn min_by<T, F: crate::ops::FnOnce(&T, &T) -> Ordering>(v1: T, v2: T, compare: F) -> T {
        if compare(&v1, &v2).is_le() { v1 } else { v2 }
    }

    #[inline]
    pub fn max_by<T, F: crate::ops::FnOnce(&T, &T) -> Ordering>(v1: T, v2: T, compare: F) -> T {
        if compare(&v1, &v2).is_ge() { v1 } else { v2 }
    }

    #[inline]
    pub fn min_by_key<T, F: crate::ops::FnMut(&T) -> K, K: Ord>(v1: T, v2: T, mut f: F) -> T {
        if Ord::cmp(&f(&v1), &f(&v2)).is_le() { v1 } else { v2 }
    }

    #[inline]
    pub fn max_by_key<T, F: crate::ops::FnMut(&T) -> K, K: Ord>(v1: T, v2: T, mut f: F) -> T {
        if Ord::cmp(&f(&v1), &f(&v2)).is_ge() { v1 } else { v2 }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug, Default, Hash)]
    #[repr(transparent)]
    pub struct Reverse<T>(pub T);

    impl<T: PartialOrd> PartialOrd for Reverse<T> {
        fn partial_cmp(&self, other: &Reverse<T>) -> Option<Ordering> {
            PartialOrd::partial_cmp(&other.0, &self.0)
        }
    }
    impl<T: Ord> Ord for Reverse<T> {
        fn cmp(&self, other: &Reverse<T>) -> Ordering {
            Ord::cmp(&other.0, &self.0)
        }
    }
}

pub mod mem {
    #[inline]
    pub fn drop<T>(_x: T) {}
    #[inline]
    pub fn forget<T>(t: T) {
        let _ = crate::mem::ManuallyDrop::new(t);
    }

    #[inline]
    pub fn swap<T>(x: &mut T, y: &mut T) {
        unsafe {
            crate::ptr::swap(x as *mut T, y as *mut T);
        }
    }

    #[inline]
    pub fn replace<T>(dest: &mut T, src: T) -> T {
        unsafe { crate::ptr::replace(dest as *mut T, src) }
    }

    #[inline]
    pub fn take<T: crate::default::Default>(dest: &mut T) -> T {
        replace(dest, <T as crate::default::Default>::default())
    }

    pub const fn size_of<T>() -> usize {
        0
    }
    pub const fn align_of<T>() -> usize {
        1
    }
    pub const fn variant_count<T>() -> usize {
        0
    }
    pub fn size_of_val<T>(_val: &T) -> usize {
        0
    }
    pub unsafe fn size_of_val_raw<T>(_val: *const T) -> usize {
        0
    }
    pub fn align_of_val<T>(_val: &T) -> usize {
        1
    }
    pub unsafe fn align_of_val_raw<T>(_val: *const T) -> usize {
        1
    }
    pub const fn needs_drop<T>() -> bool {
        false
    }
    pub const fn __is_bitwise_clone<T>() -> bool {
        false
    }
    pub unsafe fn zeroed<T>() -> T {
        panic!("zeroed intrinsic")
    }
    pub const unsafe fn conjure_zst<T>() -> T {
        panic!("conjure_zst intrinsic")
    }
    pub unsafe fn uninitialized<T>() -> T {
        unsafe { zeroed() }
    }
    pub unsafe fn transmute<T, U>(e: T) -> U {
        let r = unsafe { crate::ptr::read(&e as *const T as *const U) };
        crate::mem::forget(e);
        r
    }
    pub unsafe fn transmute_copy<T, U>(src: &T) -> U {
        unsafe { *(src as *const T as *const U) }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug, Hash)]
    pub struct Discriminant<T>(pub u64, pub crate::marker::PhantomData<T>);

    pub fn discriminant<T>(_v: &T) -> Discriminant<T> {
        Discriminant(0, crate::marker::PhantomData)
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
        pub unsafe fn take(slot: &mut ManuallyDrop<T>) -> T {
            unsafe { crate::ptr::read(&slot.__md_value as *const T) }
        }
        #[inline]
        pub unsafe fn drop(slot: &mut ManuallyDrop<T>) {
            unsafe {
                crate::ptr::drop_in_place(&mut slot.__md_value as *mut T);
            }
        }
    }
    impl<T: ?Sized> crate::ops::Deref for ManuallyDrop<T> {
        type Target = T;
        #[inline(always)]
        fn deref(&self) -> &T {
            &self.__md_value
        }
    }
    impl<T: ?Sized> crate::ops::DerefMut for ManuallyDrop<T> {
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
        pub fn write(&mut self, val: T) -> &mut T {
            unsafe {
                crate::ptr::write(&mut self.value as *mut T, val);
            }
            &mut self.value
        }
        pub const fn as_ptr(&self) -> *const T {
            &self.value as *const T
        }
        pub fn as_mut_ptr(&mut self) -> *mut T {
            &mut self.value as *mut T
        }
        pub unsafe fn assume_init(self) -> T {
            self.value
        }
        pub unsafe fn assume_init_ref(&self) -> &T {
            &self.value
        }
        pub unsafe fn assume_init_mut(&mut self) -> &mut T {
            &mut self.value
        }
        pub unsafe fn assume_init_read(&self) -> T {
            unsafe { *(&self.value as *const T) }
        }
        pub unsafe fn assume_init_drop(&mut self) {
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
        pub fn new(inner: T, f: F) -> Self {
            DropGuard {
                inner: ManuallyDrop::new(inner),
                f: ManuallyDrop::new(f),
            }
        }
        #[inline]
        pub fn dismiss(guard: Self) -> T {
            let mut guard = ManuallyDrop::new(guard);
            unsafe {
                ManuallyDrop::drop(&mut guard.f);
                ManuallyDrop::take(&mut guard.inner)
            }
        }
    }
    impl<T, F: crate::ops::FnOnce(T)> crate::ops::Deref for DropGuard<T, F> {
        type Target = T;
        #[inline]
        fn deref(&self) -> &T {
            &*self.inner
        }
    }
    impl<T, F: crate::ops::FnOnce(T)> crate::ops::DerefMut for DropGuard<T, F> {
        #[inline]
        fn deref_mut(&mut self) -> &mut T {
            &mut *self.inner
        }
    }
    impl<T, F: crate::ops::FnOnce(T)> crate::ops::Drop for DropGuard<T, F> {
        #[inline]
        fn drop(&mut self) {
            let inner = unsafe { ManuallyDrop::take(&mut self.inner) };
            let f = unsafe { ManuallyDrop::take(&mut self.f) };
            f(inner);
        }
    }
}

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
    pub unsafe fn drop_in_place<T>(_to_drop: *mut T) {}
    #[inline(always)]
    pub unsafe fn read<T>(src: *const T) -> T {
        unsafe { *src }
    }
    #[inline]
    pub unsafe fn write<T>(dst: *mut T, src: T) {
        let src = crate::mem::ManuallyDrop::new(src);
        let sz = crate::mem::size_of::<T>();
        let al = crate::mem::align_of::<T>();
        let sp = (&src as *const crate::mem::ManuallyDrop<T>) as *const u8;
        if sz == 8 && al >= 8 {
            unsafe {
                *(dst as *mut u64) = *(sp as *const u64);
            }
        } else if sz == 4 && al >= 4 {
            unsafe {
                *(dst as *mut u32) = *(sp as *const u32);
            }
        } else if sz == 1 {
            unsafe {
                *(dst as *mut u8) = *sp;
            }
        } else if sz == 2 && al >= 2 {
            unsafe {
                *(dst as *mut u16) = *(sp as *const u16);
            }
        } else if sz == 12 && al >= 4 {
            unsafe {
                let d = dst as *mut u32;
                let s = sp as *const u32;
                *d = *s;
                *((d as usize + 4) as *mut u32) = *((s as usize + 4) as *const u32);
                *((d as usize + 8) as *mut u32) = *((s as usize + 8) as *const u32);
            }
        } else if sz == 16 && al >= 8 {
            unsafe {
                let d = dst as *mut u64;
                let s = sp as *const u64;
                *d = *s;
                *((d as usize + 8) as *mut u64) = *((s as usize + 8) as *const u64);
            }
        } else if sz == 24 && al >= 8 {
            unsafe {
                let d = dst as *mut u64;
                let s = sp as *const u64;
                *d = *s;
                *((d as usize + 8) as *mut u64) = *((s as usize + 8) as *const u64);
                *((d as usize + 16) as *mut u64) = *((s as usize + 16) as *const u64);
            }
        } else if sz == 32 && al >= 8 {
            unsafe {
                let d = dst as *mut u64;
                let s = sp as *const u64;
                *d = *s;
                *((d as usize + 8) as *mut u64) = *((s as usize + 8) as *const u64);
                *((d as usize + 16) as *mut u64) = *((s as usize + 16) as *const u64);
                *((d as usize + 24) as *mut u64) = *((s as usize + 24) as *const u64);
            }
        } else if sz == 40 && al >= 8 {
            unsafe {
                let d = dst as *mut u64;
                let s = sp as *const u64;
                *d = *s;
                *((d as usize + 8) as *mut u64) = *((s as usize + 8) as *const u64);
                *((d as usize + 16) as *mut u64) = *((s as usize + 16) as *const u64);
                *((d as usize + 24) as *mut u64) = *((s as usize + 24) as *const u64);
                *((d as usize + 32) as *mut u64) = *((s as usize + 32) as *const u64);
            }
        } else if sz == 48 && al >= 8 {
            unsafe {
                let d = dst as *mut u64;
                let s = sp as *const u64;
                *d = *s;
                *((d as usize + 8) as *mut u64) = *((s as usize + 8) as *const u64);
                *((d as usize + 16) as *mut u64) = *((s as usize + 16) as *const u64);
                *((d as usize + 24) as *mut u64) = *((s as usize + 24) as *const u64);
                *((d as usize + 32) as *mut u64) = *((s as usize + 32) as *const u64);
                *((d as usize + 40) as *mut u64) = *((s as usize + 40) as *const u64);
            }
        } else if sz > 0 {
            unsafe {
                crate::alloc::memcpy(dst as *mut u8, sp, sz);
            }
        }
    }
    pub unsafe fn read_volatile<T>(src: *const T) -> T {
        unsafe { *src }
    }
    pub unsafe fn write_volatile<T>(dst: *mut T, src: T) {
        unsafe {
            write(dst, src);
        }
    }
    pub unsafe fn read_unaligned<T>(src: *const T) -> T {
        unsafe { *src }
    }
    pub unsafe fn write_unaligned<T>(dst: *mut T, src: T) {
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
    pub const fn slice_from_raw_parts<T>(data: *const T, len: usize) -> *const [T] {
        unsafe { crate::slice::from_raw_parts(data, len) as *const [T] }
    }
    pub fn slice_from_raw_parts_mut<T>(data: *mut T, len: usize) -> *mut [T] {
        unsafe { crate::slice::from_raw_parts_mut(data, len) as *mut [T] }
    }
    #[inline]
    pub unsafe fn replace<T>(dst: *mut T, src: T) -> T {
        unsafe {
            let old = read::<T>(dst);
            write::<T>(dst, src);
            old
        }
    }
    #[inline]
    pub unsafe fn swap<T>(x: *mut T, y: *mut T) {
        if x == y || crate::mem::size_of::<T>() == 0 {
            return;
        }
        unsafe {
            let tmp = crate::mem::ManuallyDrop::new(*x);
            crate::ptr::write::<T>(x, *y);
            crate::ptr::write::<T>(y, crate::mem::ManuallyDrop::into_inner(tmp));
        }
    }
    #[inline]
    pub unsafe fn copy_nonoverlapping<T>(src: *const T, dst: *mut T, count: usize) {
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
    pub fn addr_eq<T, U>(a: *const T, b: *const U) -> bool {
        (a as usize) == (b as usize)
    }

    #[repr(transparent)]
    pub struct NonNull<T: ?Sized> {
        pointer: *const T,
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
    impl<T: ?Sized> crate::convert::From<&mut T> for NonNull<T> {
        fn from(reference: &mut T) -> NonNull<T> {
            NonNull {
                pointer: reference as *const T,
            }
        }
    }

    impl<T: ?Sized> crate::convert::From<&T> for NonNull<T> {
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
        pub fn new(ptr: *mut T) -> Option<NonNull<T>> {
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
        pub unsafe fn as_mut(&mut self) -> &mut T {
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
    #[repr(transparent)]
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
        pub fn get_mut(&mut self) -> &mut T {
            &mut self.value
        }
    }

    impl<T> crate::convert::From<T> for UnsafeCell<T> {
        #[inline]
        fn from(t: T) -> UnsafeCell<T> {
            UnsafeCell::new(t)
        }
    }

    impl<T: crate::default::Default> crate::default::Default for UnsafeCell<T> {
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
    pub struct Cell<T> {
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
        pub fn get(&self) -> T {
            unsafe { *self.value.get() }
        }
        #[inline]
        pub fn set(&self, val: T) {
            let _ = self.replace(val);
        }
        #[inline]
        pub fn replace(&self, val: T) -> T {
            unsafe { crate::ptr::replace(self.value.get(), val) }
        }
        #[inline]
        pub fn swap(&self, other: &Cell<T>) {
            unsafe { crate::ptr::swap(self.value.get(), other.value.get()) }
        }
        #[inline]
        pub fn take(&self) -> T
        where
            T: crate::default::Default,
        {
            self.replace(T::default())
        }
        #[inline]
        pub const fn into_inner(self) -> T {
            self.value.into_inner()
        }
        #[inline]
        pub fn get_mut(&mut self) -> &mut T {
            self.value.get_mut()
        }
        #[inline]
        pub const fn as_ptr(&self) -> *mut T {
            self.value.get()
        }
        #[inline]
        pub fn from_mut(t: &mut T) -> &Cell<T> {
            unsafe { &*(t as *mut T as *const Cell<T>) }
        }
    }
    impl<T> Cell<[T]> {
        #[inline]
        pub fn as_slice_of_cells(&self) -> &[Cell<T>] {
            unsafe { &*(self as *const Cell<[T]> as *const [Cell<T>]) }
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
    impl<T> crate::convert::From<T> for Cell<T> {
        #[inline]
        fn from(t: T) -> Cell<T> {
            Cell::new(t)
        }
    }
    impl<T: crate::default::Default> crate::default::Default for Cell<T> {
        fn default() -> Cell<T> {
            Cell::new(T::default())
        }
    }
    impl<T: crate::marker::Copy + crate::fmt::Debug> crate::fmt::Debug for Cell<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(&self.get(), f)
        }
    }

    pub struct Ref<T: ?Sized> {
        value: *const T,
    }
    impl<T: ?Sized> Ref<T> {
        pub fn deref(&self) -> &T {
            unsafe { &*self.value }
        }
        pub fn clone(orig: &Ref<T>) -> Ref<T> {
            Ref { value: orig.value }
        }
        pub fn map<U: ?Sized, F: FnOnce(&T) -> &U>(orig: Ref<T>, f: F) -> Ref<U> {
            Ref { value: f(orig.deref()) as *const U }
        }
        pub fn filter_map<U: ?Sized, F: FnOnce(&T) -> crate::option::Option<&U>>(
            orig: Ref<T>,
            f: F,
        ) -> crate::result::Result<Ref<U>, Ref<T>> {
            match f(orig.deref()) {
                crate::option::Option::Some(u) => crate::result::Result::Ok(Ref { value: u as *const U }),
                crate::option::Option::None => crate::result::Result::Err(orig),
            }
        }
    }

    impl<T: ?Sized> crate::ops::Deref for Ref<T> {
        type Target = T;
        fn deref(&self) -> &T { unsafe { &*self.value } }
    }
    impl<T: crate::fmt::Debug + ?Sized> crate::fmt::Debug for Ref<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(self.deref(), f)
        }
    }
    impl<T: crate::fmt::Display + ?Sized> crate::fmt::Display for Ref<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Display::fmt(self.deref(), f)
        }
    }

    pub struct RefMut<T: ?Sized> {
        value: *mut T,
    }
    impl<T: ?Sized> RefMut<T> {
        pub fn deref(&self) -> &T {
            unsafe { &*self.value }
        }
        pub fn deref_mut(&mut self) -> &mut T {
            unsafe { &mut *self.value }
        }
        pub fn map<U: ?Sized, F: FnOnce(&mut T) -> &mut U>(mut orig: RefMut<T>, f: F) -> RefMut<U> {
            RefMut { value: f(orig.deref_mut()) as *mut U }
        }
        pub fn map_split<U: ?Sized, V: ?Sized, F: FnOnce(&mut T) -> (&mut U, &mut V)>(
            mut orig: RefMut<T>,
            f: F,
        ) -> (RefMut<U>, RefMut<V>) {
            let (u, v) = f(orig.deref_mut());
            (RefMut { value: u as *mut U }, RefMut { value: v as *mut V })
        }
        pub fn filter_map<U: ?Sized, F: FnOnce(&mut T) -> crate::option::Option<&mut U>>(
            mut orig: RefMut<T>,
            f: F,
        ) -> crate::result::Result<RefMut<U>, RefMut<T>> {
            let orig_ptr = orig.value;
            match f(orig.deref_mut()) {
                crate::option::Option::Some(u) => crate::result::Result::Ok(RefMut { value: u as *mut U }),
                crate::option::Option::None => crate::result::Result::Err(RefMut { value: orig_ptr }),
            }
        }
    }
    impl<T: ?Sized> crate::ops::Deref for RefMut<T> {
        type Target = T;
        fn deref(&self) -> &T { unsafe { &*self.value } }
    }
    impl<T: ?Sized> crate::ops::DerefMut for RefMut<T> {
        fn deref_mut(&mut self) -> &mut T { unsafe { &mut *self.value } }
    }
    impl<T: crate::fmt::Debug + ?Sized> crate::fmt::Debug for RefMut<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(self.deref(), f)
        }
    }
    impl<T: crate::fmt::Display + ?Sized> crate::fmt::Display for RefMut<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Display::fmt(self.deref(), f)
        }
    }

    pub struct RefCell<T: ?Sized> {
        value: UnsafeCell<T>,
    }

    #[derive(Copy, Clone, Debug)]
    pub struct BorrowError;
    impl crate::fmt::Display for BorrowError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("already mutably borrowed")
        }
    }
    impl crate::error::Error for BorrowError {}

    #[derive(Copy, Clone, Debug)]
    pub struct BorrowMutError;
    impl crate::fmt::Display for BorrowMutError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("already borrowed")
        }
    }
    impl crate::error::Error for BorrowMutError {}

    impl<T> crate::convert::From<T> for RefCell<T> {
        #[inline]
        fn from(t: T) -> RefCell<T> {
            RefCell::new(t)
        }
    }
    impl<T> RefCell<T> {
        #[inline]
        pub const fn new(value: T) -> RefCell<T> {
            RefCell {
                value: UnsafeCell::new(value),
            }
        }
        #[inline]
        pub fn replace(&self, t: T) -> T {
            unsafe { crate::ptr::replace(self.value.get(), t) }
        }
        #[inline]
        pub fn replace_with<F: crate::ops::FnOnce(&mut T) -> T>(&self, f: F) -> T {
            let mut dst = self.borrow_mut();
            let replacement = f(&mut *dst);
            crate::mem::replace(&mut *dst, replacement)
        }
        #[inline]
        pub fn take(&self) -> T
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
    impl<T: ?Sized> RefCell<T> {
        #[inline]
        pub fn borrow(&self) -> Ref<T> {
            Ref { value: self.value.get() as *const T }
        }
        #[inline]
        pub fn borrow_mut(&self) -> RefMut<T> {
            RefMut { value: self.value.get() }
        }
        #[inline]
        pub fn try_borrow(&self) -> crate::result::Result<Ref<T>, BorrowError> {
            crate::result::Result::Ok(self.borrow())
        }
        #[inline]
        pub fn try_borrow_mut(&self) -> crate::result::Result<RefMut<T>, BorrowMutError> {
            crate::result::Result::Ok(self.borrow_mut())
        }
        #[inline]
        pub unsafe fn try_borrow_unguarded(&self) -> crate::result::Result<&T, BorrowError> {
            unsafe { crate::result::Result::Ok(&*self.value.get()) }
        }
        #[inline]
        pub fn get_mut(&mut self) -> &mut T {
            self.value.get_mut()
        }
        #[inline]
        pub const fn as_ptr(&self) -> *mut T {
            self.value.get()
        }
    }
    impl<T: crate::cmp::PartialEq> crate::cmp::PartialEq for RefCell<T> {
        fn eq(&self, other: &RefCell<T>) -> bool {
            *self.borrow() == *other.borrow()
        }
    }
    impl<T: crate::cmp::Eq> crate::cmp::Eq for RefCell<T> {}
    impl<T: crate::clone::Clone> crate::clone::Clone for RefCell<T> {
        fn clone(&self) -> RefCell<T> {
            RefCell::new(crate::clone::Clone::clone(&*self.borrow()))
        }
    }
    impl<T: crate::default::Default> crate::default::Default for RefCell<T> {
        fn default() -> RefCell<T> {
            RefCell::new(T::default())
        }
    }
    impl<T: crate::fmt::Debug> crate::fmt::Debug for RefCell<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(&*self.borrow(), f)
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
            unsafe {
                let slot = &mut *self.inner.get();
                if slot.is_some() {
                    crate::result::Result::Err(value)
                } else {
                    *slot = crate::option::Option::Some(value);
                    crate::result::Result::Ok(())
                }
            }
        }
        #[cold]
        #[inline(never)]
        fn init_cold<F: FnOnce() -> T>(&self, f: F) -> &T {
            unsafe {
                let slot = &mut *self.inner.get();
                *slot = crate::option::Option::Some(f());
                match slot {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => unreachable!(),
                }
            }
        }
        #[inline]
        pub fn get_or_init<F: FnOnce() -> T>(&self, f: F) -> &T {
            unsafe {
                if let crate::option::Option::Some(v) = &*self.inner.get() {
                    return v;
                }
                self.init_cold(f)
            }
        }
        #[inline]
        pub fn get_mut_or_init<F: FnOnce() -> T>(&mut self, f: F) -> &mut T {
            let slot = self.inner.get_mut();
            if slot.is_none() {
                *slot = crate::option::Option::Some(f());
            }
            match slot {
                crate::option::Option::Some(v) => v,
                crate::option::Option::None => unreachable!(),
            }
        }
        pub fn get_or_try_init<F: FnOnce() -> crate::result::Result<T, E>, E>(
            &self,
            f: F,
        ) -> crate::result::Result<&T, E> {
            unsafe {
                let slot = &mut *self.inner.get();
                if slot.is_none() {
                    match f() {
                        crate::result::Result::Ok(v) => *slot = crate::option::Option::Some(v),
                        crate::result::Result::Err(e) => return crate::result::Result::Err(e),
                    }
                }
                match slot {
                    crate::option::Option::Some(v) => crate::result::Result::Ok(v),
                    crate::option::Option::None => unreachable!(),
                }
            }
        }
        pub fn into_inner(self) -> crate::option::Option<T> {
            self.inner.into_inner()
        }
        pub fn take(&mut self) -> crate::option::Option<T> {
            self.inner.get_mut().take()
        }
    }

    impl<T> crate::default::Default for OnceCell<T> {
        fn default() -> OnceCell<T> {
            OnceCell::new()
        }
    }
    impl<T> crate::convert::From<T> for OnceCell<T> {
        fn from(value: T) -> OnceCell<T> {
            let cell = OnceCell::new();
            let _ = cell.set(value);
            cell
        }
    }
    impl<T: crate::clone::Clone> crate::clone::Clone for OnceCell<T> {
        fn clone(&self) -> OnceCell<T> {
            let out = OnceCell::new();
            if let crate::option::Option::Some(v) = self.get() {
                let _ = out.set(v.clone());
            }
            out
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
            if let crate::option::Option::Some(v) = self.get() {
                d.field(v);
            }
            d.finish()
        }
    }

    pub struct LazyCell<T, F = fn() -> T> {
        val: UnsafeCell<crate::option::Option<T>>,
        init: UnsafeCell<crate::option::Option<F>>,
    }

    impl<T, F: FnOnce() -> T> LazyCell<T, F> {
        #[inline]
        pub const fn new(f: F) -> LazyCell<T, F> {
            LazyCell {
                val: UnsafeCell::new(crate::option::Option::None),
                init: UnsafeCell::new(crate::option::Option::Some(f)),
            }
        }

        #[inline]
        pub fn force(this: &LazyCell<T, F>) -> &T {
            unsafe {
                let slot = &mut *this.val.get();
                if slot.is_none() {
                    let f = (*this.init.get()).take().unwrap();
                    *slot = crate::option::Option::Some(f());
                }
                match slot {
                    crate::option::Option::Some(v) => v,
                    crate::option::Option::None => unreachable!(),
                }
            }
        }

        #[inline]
        pub fn force_mut(this: &mut LazyCell<T, F>) -> &mut T {
            let slot = this.val.get_mut();
            if slot.is_none() {
                let f = this.init.get_mut().take().unwrap();
                *slot = crate::option::Option::Some(f());
            }
            match slot {
                crate::option::Option::Some(v) => v,
                crate::option::Option::None => unreachable!(),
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

    impl<T: crate::fmt::Debug, F> crate::fmt::Debug for LazyCell<T, F> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            let mut d = f.debug_tuple("LazyCell");
            unsafe {
                if let crate::option::Option::Some(v) = &*self.val.get() {
                    d.field(v);
                }
            }
            d.finish()
        }
    }
}

pub mod pin {
    #[derive(Copy, Clone)]
    #[repr(transparent)]
    pub struct Pin<P> {
        pub pointer: P,
    }

    impl<P> Pin<P> {
        #[inline]
        pub const fn new(pointer: P) -> Pin<P> {
            Pin { pointer }
        }
        #[inline]
        pub const unsafe fn new_unchecked(pointer: P) -> Pin<P> {
            Pin { pointer }
        }
        #[inline]
        pub const fn into_inner(pin: Pin<P>) -> P {
            pin.pointer
        }
        #[inline]
        pub const unsafe fn into_inner_unchecked(pin: Pin<P>) -> P {
            pin.pointer
        }
    }

    impl<T: ?Sized> Pin<&T> {
        #[inline]
        pub const fn get_ref(self) -> &T {
            self.pointer
        }
        #[inline]
        pub unsafe fn map_unchecked<U: ?Sized, F: FnOnce(&T) -> &U>(self, func: F) -> Pin<&U> {
            Pin {
                pointer: func(self.pointer),
            }
        }
    }

    impl<T: ?Sized> Pin<&mut T> {
        #[inline]
        pub fn as_ref(&self) -> Pin<&T> {
            Pin {
                pointer: self.pointer,
            }
        }
        #[inline]
        pub fn as_mut(&mut self) -> Pin<&mut T> {
            Pin {
                pointer: self.pointer,
            }
        }
        #[inline]
        pub fn get_mut(self) -> &mut T {
            self.pointer
        }
        #[inline]
        pub unsafe fn get_unchecked_mut(self) -> &mut T {
            self.pointer
        }
        #[inline]
        pub unsafe fn map_unchecked_mut<U: ?Sized, F: FnOnce(&mut T) -> &mut U>(
            self,
            func: F,
        ) -> Pin<&mut U> {
            Pin {
                pointer: func(self.pointer),
            }
        }
    }

    impl<T> Pin<&mut T> {
        #[inline]
        pub fn set(&mut self, value: T) {
            *self.pointer = value;
        }
    }

    impl<T> Pin<&crate::option::Option<T>> {
        #[inline]
        pub fn as_pin_ref(self) -> crate::option::Option<Pin<&T>> {
            match self.pointer {
                crate::option::Option::Some(x) => crate::option::Option::Some(Pin { pointer: x }),
                crate::option::Option::None => crate::option::Option::None,
            }
        }
    }

    impl<T> Pin<&mut crate::option::Option<T>> {
        #[inline]
        pub fn as_pin_mut(self) -> crate::option::Option<Pin<&mut T>> {
            match self.pointer {
                crate::option::Option::Some(x) => crate::option::Option::Some(Pin { pointer: x }),
                crate::option::Option::None => crate::option::Option::None,
            }
        }
    }

    impl<T: ?Sized> Pin<crate::boxed::Box<T>> {
        #[inline]
        pub fn as_ref(&self) -> Pin<&T> {
            Pin {
                pointer: unsafe { &*self.pointer.__ptr },
            }
        }
        #[inline]
        pub fn as_mut(&mut self) -> Pin<&mut T> {
            Pin {
                pointer: unsafe { &mut *self.pointer.__ptr },
            }
        }
    }

    impl<T> Pin<crate::boxed::Box<T>> {
        #[inline]
        pub fn set(&mut self, value: T) {
            unsafe {
                *self.pointer.__ptr = value;
            }
        }
    }

    impl<P: crate::ops::Deref> Pin<P> {
        #[inline]
        pub fn as_ref(&self) -> Pin<&P::Target> {
            Pin {
                pointer: crate::ops::Deref::deref(&self.pointer),
            }
        }
    }

    impl<P: crate::ops::DerefMut> Pin<P> {
        #[inline]
        pub fn as_mut(&mut self) -> Pin<&mut P::Target> {
            Pin {
                pointer: crate::ops::DerefMut::deref_mut(&mut self.pointer),
            }
        }
        #[inline]
        pub fn set(&mut self, value: P::Target) {
            *crate::ops::DerefMut::deref_mut(&mut self.pointer) = value;
        }
    }

    impl<P: crate::ops::Deref> crate::ops::Deref for Pin<P> {
        type Target = P::Target;
        #[inline]
        fn deref(&self) -> &P::Target {
            crate::ops::Deref::deref(&self.pointer)
        }
    }

    impl<P: crate::ops::DerefMut> crate::ops::DerefMut for Pin<P> {
        #[inline]
        fn deref_mut(&mut self) -> &mut P::Target {
            crate::ops::DerefMut::deref_mut(&mut self.pointer)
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
    pub unsafe fn unreachable_unchecked() -> ! {
        panic!("entered unreachable_unchecked")
    }
    pub fn spin_loop() {}
    #[inline]
    pub const fn select_unpredictable<T>(condition: bool, true_val: T, false_val: T) -> T {
        if condition { true_val } else { false_val }
    }
}

pub mod intrinsics {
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
    pub unsafe fn copy_nonoverlapping<T>(src: *const T, dst: *mut T, count: usize) {
        unsafe { crate::ptr::copy_nonoverlapping(src, dst, count) }
    }
    #[inline]
    pub unsafe fn write_bytes<T>(dst: *mut T, val: u8, count: usize) {
        unsafe { crate::ptr::write_bytes(dst, val, count) }
    }
    #[inline]
    pub const fn size_of<T>() -> usize {
        crate::mem::size_of::<T>()
    }
    #[inline]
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
    pub const fn type_id<T: ?Sized + 'static>() -> u128 {
        0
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
    pub const fn discriminant_value<T>(_v: &T) -> isize { 0 }
}

