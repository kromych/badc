
/// The iterators over at most one value, which `$inner` holds.
macro_rules! __iterators_of_one {
    ($inner:ident: $value:ident => $owner:ident $(, $e:ident)?) => {
        #[derive(Debug)]
        pub struct Iter<'a, T: 'a> {
            inner: $inner<&'a T>,
        }
        #[derive(Debug)]
        pub struct IterMut<'a, T: 'a> {
            inner: $inner<&'a mut T>,
        }
        #[derive(Clone, Debug)]
        pub struct IntoIter<T> {
            inner: $inner<T>,
        }

        impl<T> Clone for Iter<'_, T> {
            #[inline]
            fn clone(&self) -> Self {
                Iter { inner: self.inner.clone() }
            }
        }

        __iterators_of_one!(@ Iter<'a>: &'a T);
        __iterators_of_one!(@ IterMut<'a>: &'a mut T);
        __iterators_of_one!(@ IntoIter: T);

        impl<T $(, $e)?> IntoIterator for $owner<T $(, $e)?> {
            type Item = T;
            type IntoIter = IntoIter<T>;
            #[inline]
            fn into_iter(self) -> IntoIter<T> {
                IntoIter { inner: self.$value() }
            }
        }
        impl<'a, T $(, $e)?> IntoIterator for &'a $owner<T $(, $e)?> {
            type Item = &'a T;
            type IntoIter = Iter<'a, T>;
            #[inline]
            fn into_iter(self) -> Iter<'a, T> {
                self.iter()
            }
        }
        impl<'a, T $(, $e)?> IntoIterator for &'a mut $owner<T $(, $e)?> {
            type Item = &'a mut T;
            type IntoIter = IterMut<'a, T>;
            #[inline]
            fn into_iter(self) -> IterMut<'a, T> {
                self.iter_mut()
            }
        }
    };
    (@ $name:ident$(<$a:lifetime>)?: $item:ty) => {
        impl<$($a,)? T> Iterator for $name<$($a,)? T> {
            type Item = $item;
            #[inline]
            fn next(&mut self) -> Option<$item> {
                self.inner.take()
            }
            #[inline]
            fn size_hint(&self) -> (usize, Option<usize>) {
                let n = usize::from(self.inner.is_some());
                (n, Some(n))
            }
        }
        impl<$($a,)? T> DoubleEndedIterator for $name<$($a,)? T> {
            #[inline]
            fn next_back(&mut self) -> Option<$item> {
                self.inner.take()
            }
        }
        impl<$($a,)? T> ExactSizeIterator for $name<$($a,)? T> {}
        impl<$($a,)? T> crate::iter::FusedIterator for $name<$($a,)? T> {}
    };
}

pub mod option {
    use crate::iter::FusedIterator;
    use crate::num::NonZero;
    use crate::ops::{Deref, DerefMut, Residual, Try};
    use crate::pin::Pin;
    use crate::{hint, mem, slice};

    #[derive(Copy, Eq, PartialEq, PartialOrd, Ord, Debug, Hash)]
    pub enum Option<T> {
        None,
        Some(T),
    }

    impl<T> Option<T> {
        #[inline]
        pub const fn is_some(&self) -> bool {
            matches!(*self, Some(_))
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_option_ops")]
        pub const fn is_some_and(self, f: impl FnOnce(T) -> bool) -> bool {
            match self {
                Some(value) => f(value),
                None => false,
            }
        }

        #[inline]
        pub const fn is_none(&self) -> bool {
            !self.is_some()
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_option_ops")]
        pub const fn is_none_or(self, f: impl FnOnce(T) -> bool) -> bool {
            match self {
                Some(value) => f(value),
                None => true,
            }
        }

        #[inline]
        pub const fn as_ref(&self) -> Option<&T> {
            match *self {
                Some(ref value) => Some(value),
                None => None,
            }
        }

        #[inline]
        pub const fn as_mut(&mut self) -> Option<&mut T> {
            match *self {
                Some(ref mut value) => Some(value),
                None => None,
            }
        }

        #[inline]
        pub const fn as_pin_ref(self: Pin<&Self>) -> Option<Pin<&T>> {
            match Pin::get_ref(self).as_ref() {
                // SAFETY: the value is part of the pinned one.
                Some(value) => unsafe { Some(Pin::new_unchecked(value)) },
                None => None,
            }
        }

        #[inline]
        pub const fn as_pin_mut(self: Pin<&mut Self>) -> Option<Pin<&mut T>> {
            // SAFETY: the value is part of the pinned one and is not moved.
            unsafe {
                match Pin::get_unchecked_mut(self).as_mut() {
                    Some(value) => Some(Pin::new_unchecked(value)),
                    None => None,
                }
            }
        }

        #[inline]
        pub const fn as_slice(&self) -> &[T] {
            match self {
                Some(value) => slice::from_ref(value),
                None => &[],
            }
        }

        #[inline]
        pub const fn as_mut_slice(&mut self) -> &mut [T] {
            match self {
                Some(value) => slice::from_mut(value),
                None => &mut [],
            }
        }

        #[inline]
        #[track_caller]
        pub const fn expect(self, msg: &str) -> T {
            match self {
                Some(value) => value,
                None => crate::panicking::panic_display(&msg),
            }
        }

        #[inline(always)]
        #[track_caller]
        pub const fn unwrap(self) -> T {
            match self {
                Some(value) => value,
                None => crate::panicking::panic("called `Option::unwrap()` on a `None` value"),
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_option_ops")]
        pub const fn unwrap_or(self, default: T) -> T {
            match self {
                Some(value) => value,
                None => default,
            }
        }

        #[inline]
        #[track_caller]
        #[rustc_const_unstable(feature = "const_option_ops")]
        pub const fn unwrap_or_else<F: FnOnce() -> T>(self, f: F) -> T {
            match self {
                Some(value) => value,
                None => f(),
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_option_ops")]
        pub const fn unwrap_or_default(self) -> T
        where
            T: Default,
        {
            match self {
                Some(value) => value,
                None => T::default(),
            }
        }

        #[inline]
        #[track_caller]
        pub const unsafe fn unwrap_unchecked(self) -> T {
            match self {
                Some(value) => value,
                None => unsafe { hint::unreachable_unchecked() },
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_option_ops")]
        pub const fn map<U, F: FnOnce(T) -> U>(self, f: F) -> Option<U> {
            match self {
                Some(value) => Some(f(value)),
                None => None,
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_option_ops")]
        pub const fn inspect<F: FnOnce(&T)>(self, f: F) -> Self {
            if let Some(ref value) = self {
                f(value);
            }
            self
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_option_ops")]
        pub const fn map_or<U, F: FnOnce(T) -> U>(self, default: U, f: F) -> U {
            match self {
                Some(value) => f(value),
                None => default,
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_option_ops")]
        pub const fn map_or_else<U, D: FnOnce() -> U, F: FnOnce(T) -> U>(self, default: D, f: F) -> U {
            match self {
                Some(value) => f(value),
                None => default(),
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_option_ops")]
        pub const fn map_or_default<U: Default, F: FnOnce(T) -> U>(self, f: F) -> U {
            match self {
                Some(value) => f(value),
                None => U::default(),
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_option_ops")]
        pub const fn ok_or<E>(self, err: E) -> Result<T, E> {
            match self {
                Some(value) => Ok(value),
                None => Err(err),
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_option_ops")]
        pub const fn ok_or_else<E, F: FnOnce() -> E>(self, err: F) -> Result<T, E> {
            match self {
                Some(value) => Ok(value),
                None => Err(err()),
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_convert")]
        pub const fn as_deref(&self) -> Option<&T::Target>
        where
            T: Deref,
        {
            self.as_ref().map(Deref::deref)
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_convert")]
        pub const fn as_deref_mut(&mut self) -> Option<&mut T::Target>
        where
            T: DerefMut,
        {
            self.as_mut().map(DerefMut::deref_mut)
        }

        #[inline]
        pub fn iter(&self) -> Iter<'_, T> {
            Iter { inner: Item { opt: self.as_ref() } }
        }

        #[inline]
        pub fn iter_mut(&mut self) -> IterMut<'_, T> {
            IterMut { inner: Item { opt: self.as_mut() } }
        }

        #[inline]
        fn into_item(self) -> Item<T> {
            Item { opt: self }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_option_ops")]
        pub const fn and<U>(self, optb: Option<U>) -> Option<U> {
            match self {
                Some(_) => optb,
                None => None,
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_option_ops")]
        pub const fn and_then<U, F: FnOnce(T) -> Option<U>>(self, f: F) -> Option<U> {
            match self {
                Some(value) => f(value),
                None => None,
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_option_ops")]
        pub const fn filter<P: FnOnce(&T) -> bool>(self, predicate: P) -> Self {
            match self {
                Some(value) if predicate(&value) => Some(value),
                _ => None,
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_option_ops")]
        pub const fn or(self, optb: Option<T>) -> Option<T> {
            match self {
                Some(value) => Some(value),
                None => optb,
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_option_ops")]
        pub const fn or_else<F: FnOnce() -> Option<T>>(self, f: F) -> Option<T> {
            match self {
                Some(value) => Some(value),
                None => f(),
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_option_ops")]
        pub const fn xor(self, optb: Option<T>) -> Option<T> {
            match (self, optb) {
                (Some(value), None) | (None, Some(value)) => Some(value),
                _ => None,
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_option_ops")]
        pub const fn insert(&mut self, value: T) -> &mut T {
            *self = Some(value);
            self.filled()
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_option_ops")]
        pub const fn get_or_insert(&mut self, value: T) -> &mut T {
            self.get_or_insert_with(|| value)
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_option_ops")]
        pub const fn get_or_insert_default(&mut self) -> &mut T
        where
            T: Default,
        {
            self.get_or_insert_with(T::default)
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_option_ops")]
        pub const fn get_or_insert_with<F: FnOnce() -> T>(&mut self, f: F) -> &mut T {
            if self.is_none() {
                *self = Some(f());
            }
            self.filled()
        }

        #[inline]
        #[unstable(feature = "option_get_or_try_insert_with")]
        pub fn get_or_try_insert_with<'a, R, F>(
            &'a mut self,
            f: F,
        ) -> <R::Residual as Residual<&'a mut T>>::TryType
        where
            F: FnOnce() -> R,
            R: Try<Output = T, Residual: Residual<&'a mut T>>,
        {
            if self.is_none() {
                *self = Some(f()?);
            }
            Try::from_output(self.filled())
        }

        /// The value of an option that holds one.
        #[inline]
        fn filled(&mut self) -> &mut T {
            unsafe { self.as_mut().unwrap_unchecked() }
        }

        #[inline]
        pub const fn take(&mut self) -> Option<T> {
            mem::replace(self, None)
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_option_ops")]
        pub const fn take_if<P: FnOnce(&mut T) -> bool>(&mut self, predicate: P) -> Option<T> {
            if self.as_mut().is_some_and(predicate) { self.take() } else { None }
        }

        #[inline]
        pub const fn replace(&mut self, value: T) -> Option<T> {
            mem::replace(self, Some(value))
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_option_ops")]
        pub const fn zip<U>(self, other: Option<U>) -> Option<(T, U)> {
            self.zip_with(other, |a, b| (a, b))
        }

        #[inline]
        #[unstable(feature = "option_zip")]
        pub const fn zip_with<U, F: FnOnce(T, U) -> R, R>(self, other: Option<U>, f: F) -> Option<R> {
            match (self, other) {
                (Some(a), Some(b)) => Some(f(a, b)),
                _ => None,
            }
        }

        #[inline]
        #[unstable(feature = "option_reduce")]
        pub fn reduce<U, R, F>(self, other: Option<U>, f: F) -> Option<R>
        where
            T: Into<R>,
            U: Into<R>,
            F: FnOnce(T, U) -> R,
        {
            match (self, other) {
                (Some(a), Some(b)) => Some(f(a, b)),
                (Some(a), None) => Some(a.into()),
                (None, Some(b)) => Some(b.into()),
                (None, None) => None,
            }
        }
    }

    impl<T: IntoIterator> Option<T> {
        #[inline]
        #[unstable(feature = "option_into_flat_iter")]
        pub fn into_flat_iter(self) -> OptionFlatten<T::IntoIter> {
            OptionFlatten { iter: self.map(IntoIterator::into_iter) }
        }
    }

    impl<T, U> Option<(T, U)> {
        #[inline]
        pub fn unzip(self) -> (Option<T>, Option<U>) {
            match self {
                Some((a, b)) => (Some(a), Some(b)),
                None => (None, None),
            }
        }
    }

    macro_rules! copies {
        ($($reference:ty),*) => { $(
            impl<T> Option<$reference> {
                #[inline]
                pub const fn copied(self) -> Option<T>
                where
                    T: Copy,
                {
                    match self {
                        Some(value) => Some(*value),
                        None => None,
                    }
                }
                #[inline]
                pub fn cloned(self) -> Option<T>
                where
                    T: Clone,
                {
                    match self {
                        Some(value) => Some(value.clone()),
                        None => None,
                    }
                }
            }
        )* };
    }
    copies!(&T, &mut T);

    impl<T, E> Option<Result<T, E>> {
        #[inline]
        pub const fn transpose(self) -> Result<Option<T>, E> {
            match self {
                Some(Ok(value)) => Ok(Some(value)),
                Some(Err(e)) => Err(e),
                None => Ok(None),
            }
        }
    }

    impl<T> Option<Option<T>> {
        #[inline]
        pub const fn flatten(self) -> Option<T> {
            match self {
                Some(inner) => inner,
                None => None,
            }
        }
    }

    impl<'a, T> Option<&'a Option<T>> {
        #[inline]
        #[unstable(feature = "option_reference_flattening")]
        pub const fn flatten_ref(self) -> Option<&'a T> {
            match self {
                Some(inner) => inner.as_ref(),
                None => None,
            }
        }
    }

    impl<'a, T> Option<&'a mut Option<T>> {
        #[inline]
        #[unstable(feature = "option_reference_flattening")]
        pub const fn flatten_ref(self) -> Option<&'a T> {
            match self {
                Some(inner) => inner.as_ref(),
                None => None,
            }
        }
        #[inline]
        #[unstable(feature = "option_reference_flattening")]
        pub const fn flatten_mut(self) -> Option<&'a mut T> {
            match self {
                Some(inner) => inner.as_mut(),
                None => None,
            }
        }
    }

    unsafe impl<T: crate::clone::TrivialClone> crate::clone::TrivialClone for Option<T> {}
    const impl<T: Clone> Clone for Option<T> {
        #[inline]
        fn clone(&self) -> Self {
            match self {
                Some(value) => Some(value.clone()),
                None => None,
            }
        }
        #[inline]
        fn clone_from(&mut self, source: &Self) {
            match (self, source) {
                (Some(to), Some(from)) => to.clone_from(from),
                (to, from) => *to = from.clone(),
            }
        }
    }

    const impl<T> From<T> for Option<T> {
        #[inline]
        fn from(value: T) -> Option<T> {
            Some(value)
        }
    }
    const impl<'a, T> From<&'a Option<T>> for Option<&'a T> {
        #[inline]
        fn from(o: &'a Option<T>) -> Option<&'a T> {
            o.as_ref()
        }
    }
    const impl<'a, T> From<&'a mut Option<T>> for Option<&'a mut T> {
        #[inline]
        fn from(o: &'a mut Option<T>) -> Option<&'a mut T> {
            o.as_mut()
        }
    }

    #[derive(Clone, Debug)]
    struct Item<A> {
        opt: Option<A>,
    }
    impl<A> Item<A> {
        #[inline]
        fn take(&mut self) -> Option<A> {
            self.opt.take()
        }
        #[inline]
        fn is_some(&self) -> bool {
            self.opt.is_some()
        }
    }

    __iterators_of_one!(Item: into_item => Option);

    #[derive(Clone, Debug)]
    #[unstable(feature = "option_into_flat_iter")]
    pub struct OptionFlatten<A> {
        iter: Option<A>,
    }

    impl<A: Iterator> Iterator for OptionFlatten<A> {
        type Item = A::Item;
        #[inline]
        fn next(&mut self) -> Option<A::Item> {
            self.iter.as_mut()?.next()
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.iter.as_ref().map_or((0, Some(0)), A::size_hint)
        }
        #[inline]
        fn advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            match &mut self.iter {
                Some(iter) => iter.advance_by(n),
                None => crate::iter::remaining(n),
            }
        }
        #[inline]
        fn nth(&mut self, n: usize) -> Option<A::Item> {
            self.iter.as_mut()?.nth(n)
        }
        #[inline]
        fn fold<B, F: FnMut(B, A::Item) -> B>(self, init: B, f: F) -> B {
            match self.iter {
                Some(iter) => iter.fold(init, f),
                None => init,
            }
        }
        #[inline]
        fn try_fold<B, F, R>(&mut self, init: B, f: F) -> R
        where
            F: FnMut(B, A::Item) -> R,
            R: Try<Output = B>,
        {
            match &mut self.iter {
                Some(iter) => iter.try_fold(init, f),
                None => R::from_output(init),
            }
        }
        #[inline]
        fn count(self) -> usize {
            self.iter.map_or(0, A::count)
        }
        #[inline]
        fn last(self) -> Option<A::Item> {
            self.iter?.last()
        }
    }

    impl<A: DoubleEndedIterator> DoubleEndedIterator for OptionFlatten<A> {
        #[inline]
        fn next_back(&mut self) -> Option<A::Item> {
            self.iter.as_mut()?.next_back()
        }
        #[inline]
        fn advance_back_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            match &mut self.iter {
                Some(iter) => iter.advance_back_by(n),
                None => crate::iter::remaining(n),
            }
        }
        #[inline]
        fn nth_back(&mut self, n: usize) -> Option<A::Item> {
            self.iter.as_mut()?.nth_back(n)
        }
        #[inline]
        fn rfold<B, F: FnMut(B, A::Item) -> B>(self, init: B, f: F) -> B {
            match self.iter {
                Some(iter) => iter.rfold(init, f),
                None => init,
            }
        }
        #[inline]
        fn try_rfold<B, F, R>(&mut self, init: B, f: F) -> R
        where
            F: FnMut(B, A::Item) -> R,
            R: Try<Output = B>,
        {
            match &mut self.iter {
                Some(iter) => iter.try_rfold(init, f),
                None => R::from_output(init),
            }
        }
    }

    impl<A: ExactSizeIterator> ExactSizeIterator for OptionFlatten<A> {}
    impl<A: FusedIterator> FusedIterator for OptionFlatten<A> {}
}

pub mod result {
    use crate::fmt;
    use crate::hint;
    use crate::ops::{Deref, DerefMut};

    #[derive(Copy, PartialEq, PartialOrd, Eq, Ord, Debug, Hash)]
    pub enum Result<T, E> {
        Ok(T),
        Err(E),
    }

    #[inline(never)]
    #[cold]
    #[track_caller]
    fn unwrap_failed(msg: &str, error: &dyn fmt::Debug) -> ! {
        panic!("{msg}: {error:?}")
    }

    impl<T, E> Result<T, E> {
        #[inline]
        pub const fn is_ok(&self) -> bool {
            matches!(*self, Ok(_))
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_result_trait_fn")]
        pub const fn is_ok_and<F: FnOnce(T) -> bool>(self, f: F) -> bool {
            match self {
                Ok(value) => f(value),
                Err(_) => false,
            }
        }

        #[inline]
        pub const fn is_err(&self) -> bool {
            !self.is_ok()
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_result_trait_fn")]
        pub const fn is_err_and<F: FnOnce(E) -> bool>(self, f: F) -> bool {
            match self {
                Ok(_) => false,
                Err(e) => f(e),
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_result_trait_fn")]
        pub const fn ok(self) -> Option<T> {
            match self {
                Ok(value) => Some(value),
                Err(_) => None,
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_result_trait_fn")]
        pub const fn err(self) -> Option<E> {
            match self {
                Ok(_) => None,
                Err(e) => Some(e),
            }
        }

        #[inline]
        pub const fn as_ref(&self) -> Result<&T, &E> {
            match *self {
                Ok(ref value) => Ok(value),
                Err(ref e) => Err(e),
            }
        }

        #[inline]
        pub const fn as_mut(&mut self) -> Result<&mut T, &mut E> {
            match *self {
                Ok(ref mut value) => Ok(value),
                Err(ref mut e) => Err(e),
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_result_trait_fn")]
        pub const fn map<U, F: FnOnce(T) -> U>(self, op: F) -> Result<U, E> {
            match self {
                Ok(value) => Ok(op(value)),
                Err(e) => Err(e),
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_result_trait_fn")]
        pub const fn map_or<U, F: FnOnce(T) -> U>(self, default: U, f: F) -> U {
            match self {
                Ok(value) => f(value),
                Err(_) => default,
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_result_trait_fn")]
        pub const fn map_or_else<U, D: FnOnce(E) -> U, F: FnOnce(T) -> U>(self, default: D, f: F) -> U {
            match self {
                Ok(value) => f(value),
                Err(e) => default(e),
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_result_trait_fn")]
        pub const fn map_or_default<U: Default, F: FnOnce(T) -> U>(self, f: F) -> U {
            match self {
                Ok(value) => f(value),
                Err(_) => U::default(),
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_result_trait_fn")]
        pub const fn map_err<F, O: FnOnce(E) -> F>(self, op: O) -> Result<T, F> {
            match self {
                Ok(value) => Ok(value),
                Err(e) => Err(op(e)),
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_result_trait_fn")]
        pub const fn inspect<F: FnOnce(&T)>(self, f: F) -> Self {
            if let Ok(ref value) = self {
                f(value);
            }
            self
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_result_trait_fn")]
        pub const fn inspect_err<F: FnOnce(&E)>(self, f: F) -> Self {
            if let Err(ref e) = self {
                f(e);
            }
            self
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_convert")]
        pub const fn as_deref(&self) -> Result<&T::Target, &E>
        where
            T: Deref,
        {
            self.as_ref().map(Deref::deref)
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_convert")]
        pub const fn as_deref_mut(&mut self) -> Result<&mut T::Target, &mut E>
        where
            T: DerefMut,
        {
            self.as_mut().map(DerefMut::deref_mut)
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_result_trait_fn")]
        pub const fn iter(&self) -> Iter<'_, T> {
            Iter { inner: self.as_ref().ok() }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_result_trait_fn")]
        pub const fn iter_mut(&mut self) -> IterMut<'_, T> {
            IterMut { inner: self.as_mut().ok() }
        }

        #[inline]
        #[track_caller]
        pub fn expect(self, msg: &str) -> T
        where
            E: fmt::Debug,
        {
            match self {
                Ok(value) => value,
                Err(e) => unwrap_failed(msg, &e),
            }
        }

        #[inline(always)]
        #[track_caller]
        pub fn unwrap(self) -> T
        where
            E: fmt::Debug,
        {
            match self {
                Ok(value) => value,
                Err(e) => unwrap_failed("called `Result::unwrap()` on an `Err` value", &e),
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_result_trait_fn")]
        pub const fn unwrap_or_default(self) -> T
        where
            T: Default,
        {
            match self {
                Ok(value) => value,
                Err(_) => T::default(),
            }
        }

        #[inline]
        #[track_caller]
        pub fn expect_err(self, msg: &str) -> E
        where
            T: fmt::Debug,
        {
            match self {
                Ok(value) => unwrap_failed(msg, &value),
                Err(e) => e,
            }
        }

        #[inline]
        #[track_caller]
        pub fn unwrap_err(self) -> E
        where
            T: fmt::Debug,
        {
            match self {
                Ok(value) => unwrap_failed("called `Result::unwrap_err()` on an `Ok` value", &value),
                Err(e) => e,
            }
        }

        #[inline]
        #[unstable(feature = "unwrap_infallible")]
        pub const fn into_ok(self) -> T
        where
            E: Into<!>,
        {
            match self {
                Ok(value) => value,
                Err(e) => e.into(),
            }
        }

        #[inline]
        #[unstable(feature = "unwrap_infallible")]
        pub const fn into_err(self) -> E
        where
            T: Into<!>,
        {
            match self {
                Ok(value) => value.into(),
                Err(e) => e,
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_result_trait_fn")]
        pub const fn and<U>(self, res: Result<U, E>) -> Result<U, E> {
            match self {
                Ok(_) => res,
                Err(e) => Err(e),
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_result_trait_fn")]
        pub const fn and_then<U, F: FnOnce(T) -> Result<U, E>>(self, op: F) -> Result<U, E> {
            match self {
                Ok(value) => op(value),
                Err(e) => Err(e),
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_result_trait_fn")]
        pub const fn or<F>(self, res: Result<T, F>) -> Result<T, F> {
            match self {
                Ok(value) => Ok(value),
                Err(_) => res,
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_result_trait_fn")]
        pub const fn or_else<F, O: FnOnce(E) -> Result<T, F>>(self, op: O) -> Result<T, F> {
            match self {
                Ok(value) => Ok(value),
                Err(e) => op(e),
            }
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_result_trait_fn")]
        pub const fn unwrap_or(self, default: T) -> T {
            match self {
                Ok(value) => value,
                Err(_) => default,
            }
        }

        #[inline]
        #[track_caller]
        #[rustc_const_unstable(feature = "const_result_trait_fn")]
        pub const fn unwrap_or_else<F: FnOnce(E) -> T>(self, op: F) -> T {
            match self {
                Ok(value) => value,
                Err(e) => op(e),
            }
        }

        #[inline]
        #[track_caller]
        #[rustc_const_unstable(feature = "const_result_unwrap_unchecked")]
        pub const unsafe fn unwrap_unchecked(self) -> T {
            match self {
                Ok(value) => value,
                Err(_) => unsafe { hint::unreachable_unchecked() },
            }
        }

        #[inline]
        #[track_caller]
        #[rustc_const_unstable(feature = "const_result_unwrap_unchecked")]
        pub const unsafe fn unwrap_err_unchecked(self) -> E {
            match self {
                Ok(_) => unsafe { hint::unreachable_unchecked() },
                Err(e) => e,
            }
        }
    }

    macro_rules! copies {
        ($($reference:ty),*) => { $(
            impl<T, E> Result<$reference, E> {
                #[inline]
                pub const fn copied(self) -> Result<T, E>
                where
                    T: Copy,
                {
                    self.map(|value| *value)
                }
                #[inline]
                pub fn cloned(self) -> Result<T, E>
                where
                    T: Clone,
                {
                    self.map(|value| value.clone())
                }
            }
        )* };
    }
    copies!(&T, &mut T);

    impl<T, E> Result<Option<T>, E> {
        #[inline]
        pub const fn transpose(self) -> Option<Result<T, E>> {
            match self {
                Ok(Some(value)) => Some(Ok(value)),
                Ok(None) => None,
                Err(e) => Some(Err(e)),
            }
        }
    }

    impl<T, E> Result<Result<T, E>, E> {
        #[inline]
        pub const fn flatten(self) -> Result<T, E> {
            match self {
                Ok(inner) => inner,
                Err(e) => Err(e),
            }
        }
    }

    unsafe impl<T, E> crate::clone::TrivialClone for Result<T, E>
    where
        T: crate::clone::TrivialClone,
        E: crate::clone::TrivialClone,
    {
    }
    impl<T: Clone, E: Clone> Clone for Result<T, E> {
        #[inline]
        fn clone(&self) -> Self {
            match self {
                Ok(value) => Ok(value.clone()),
                Err(e) => Err(e.clone()),
            }
        }
        #[inline]
        fn clone_from(&mut self, source: &Self) {
            match (self, source) {
                (Ok(to), Ok(from)) => to.clone_from(from),
                (Err(to), Err(from)) => to.clone_from(from),
                (to, from) => *to = from.clone(),
            }
        }
    }

    __iterators_of_one!(Option: ok => Result, E);
}
