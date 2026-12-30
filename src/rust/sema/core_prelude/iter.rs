/// Iterators.
pub mod iter {
    use crate::__iter_extremes::Extreme;
    use crate::array;
    use crate::cmp::Ordering;
    use crate::num::{NonZero, Saturating, Wrapping};
    use crate::ops::{ControlFlow, FromResidual, Residual, Try};

    pub use crate::__iter_adapters::{
        ArrayChunks, Chain, Cloned, Copied, Cycle, Enumerate, Filter, FilterMap, FlatMap, Flatten,
        Fuse, Inspect, Intersperse, IntersperseWith, Map, MapWhile, MapWindows, Peekable, Rev,
        Scan, Skip, SkipWhile, StepBy, Take, TakeWhile, Zip, chain, zip,
    };
    pub use crate::__iter_sources::{
        __gen, Empty, FromFn, Once, OnceWith, Repeat, RepeatN, RepeatWith, Successors, empty, from_fn,
        once, once_with, repeat, repeat_n, repeat_with, successors,
    };

    /// The type that wraps an output `O` the way `T` wraps its own.
    type Wrap<T, O> = <<T as Try>::Residual as Residual<O>>::TryType;

    /// `Ok` if `n` items are left over, `Err(n)` otherwise.
    pub(crate) fn remaining(n: usize) -> Result<(), NonZero<usize>> {
        match NonZero::new(n) {
            Some(n) => Err(n),
            None => Ok(()),
        }
    }

    #[diagnostic::on_unimplemented(message = "`{Self}` is not an iterator")]
    pub trait Iterator {
        type Item;

        fn next(&mut self) -> Option<Self::Item>;

        #[unstable(feature = "iter_next_chunk")]
        fn next_chunk<const N: usize>(
            &mut self,
        ) -> Result<[Self::Item; N], array::IntoIter<Self::Item, N>>
        where
            Self: Sized,
        {
            array::fill(self)
        }

        fn size_hint(&self) -> (usize, Option<usize>) {
            (0, None)
        }

        fn count(self) -> usize
        where
            Self: Sized,
        {
            self.fold(0, |n, _| n + 1)
        }

        fn last(self) -> Option<Self::Item>
        where
            Self: Sized,
        {
            self.fold(None, |_, x| Some(x))
        }

        #[unstable(feature = "iter_advance_by")]
        fn advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            let mut left = n;
            while left > 0 && self.next().is_some() {
                left -= 1;
            }
            remaining(left)
        }

        fn nth(&mut self, n: usize) -> Option<Self::Item> {
            self.advance_by(n).ok()?;
            self.next()
        }

        fn step_by(self, step: usize) -> StepBy<Self>
        where
            Self: Sized,
        {
            StepBy::new(self, step)
        }

        fn chain<U>(self, other: U) -> Chain<Self, U::IntoIter>
        where
            Self: Sized,
            U: IntoIterator<Item = Self::Item>,
        {
            Chain::new(self, other.into_iter())
        }

        fn zip<U>(self, other: U) -> Zip<Self, U::IntoIter>
        where
            Self: Sized,
            U: IntoIterator,
        {
            Zip::new(self, other.into_iter())
        }

        #[unstable(feature = "iter_intersperse")]
        fn intersperse(self, separator: Self::Item) -> Intersperse<Self>
        where
            Self: Sized,
            Self::Item: Clone,
        {
            Intersperse::new(self, separator)
        }

        #[unstable(feature = "iter_intersperse")]
        fn intersperse_with<G>(self, separator: G) -> IntersperseWith<Self, G>
        where
            Self: Sized,
            G: FnMut() -> Self::Item,
        {
            IntersperseWith::new(self, separator)
        }

        fn map<B, F>(self, f: F) -> Map<Self, F>
        where
            Self: Sized,
            F: FnMut(Self::Item) -> B,
        {
            Map::new(self, f)
        }

        fn for_each<F>(self, mut f: F)
        where
            Self: Sized,
            F: FnMut(Self::Item),
        {
            self.fold((), |(), x| f(x))
        }

        fn filter<P>(self, predicate: P) -> Filter<Self, P>
        where
            Self: Sized,
            P: FnMut(&Self::Item) -> bool,
        {
            Filter::new(self, predicate)
        }

        fn filter_map<B, F>(self, f: F) -> FilterMap<Self, F>
        where
            Self: Sized,
            F: FnMut(Self::Item) -> Option<B>,
        {
            FilterMap::new(self, f)
        }

        fn enumerate(self) -> Enumerate<Self>
        where
            Self: Sized,
        {
            Enumerate::new(self)
        }

        fn peekable(self) -> Peekable<Self>
        where
            Self: Sized,
        {
            Peekable::new(self)
        }

        fn skip_while<P>(self, predicate: P) -> SkipWhile<Self, P>
        where
            Self: Sized,
            P: FnMut(&Self::Item) -> bool,
        {
            SkipWhile::new(self, predicate)
        }

        fn take_while<P>(self, predicate: P) -> TakeWhile<Self, P>
        where
            Self: Sized,
            P: FnMut(&Self::Item) -> bool,
        {
            TakeWhile::new(self, predicate)
        }

        fn map_while<B, P>(self, predicate: P) -> MapWhile<Self, P>
        where
            Self: Sized,
            P: FnMut(Self::Item) -> Option<B>,
        {
            MapWhile::new(self, predicate)
        }

        fn skip(self, n: usize) -> Skip<Self>
        where
            Self: Sized,
        {
            Skip::new(self, n)
        }

        fn take(self, n: usize) -> Take<Self>
        where
            Self: Sized,
        {
            Take::new(self, n)
        }

        fn scan<St, B, F>(self, initial_state: St, f: F) -> Scan<Self, St, F>
        where
            Self: Sized,
            F: FnMut(&mut St, Self::Item) -> Option<B>,
        {
            Scan::new(self, initial_state, f)
        }

        fn flat_map<U, F>(self, f: F) -> FlatMap<Self, U, F>
        where
            Self: Sized,
            U: IntoIterator,
            F: FnMut(Self::Item) -> U,
        {
            FlatMap::new(self, f)
        }

        fn flatten(self) -> Flatten<Self>
        where
            Self: Sized,
            Self::Item: IntoIterator,
        {
            Flatten::new(self)
        }

        #[unstable(feature = "iter_map_windows")]
        fn map_windows<F, R, const N: usize>(self, f: F) -> MapWindows<Self, F, N>
        where
            Self: Sized,
            F: FnMut(&[Self::Item; N]) -> R,
        {
            MapWindows::new(self, f)
        }

        fn fuse(self) -> Fuse<Self>
        where
            Self: Sized,
        {
            Fuse::new(self)
        }

        fn inspect<F>(self, f: F) -> Inspect<Self, F>
        where
            Self: Sized,
            F: FnMut(&Self::Item),
        {
            Inspect::new(self, f)
        }

        fn by_ref(&mut self) -> &mut Self
        where
            Self: Sized,
        {
            self
        }

        fn collect<B: FromIterator<Self::Item>>(self) -> B
        where
            Self: Sized,
        {
            FromIterator::from_iter(self)
        }

        #[unstable(feature = "iterator_try_collect")]
        fn try_collect<B>(&mut self) -> Wrap<Self::Item, B>
        where
            Self: Sized,
            Self::Item: Try<Residual: Residual<B>>,
            B: FromIterator<<Self::Item as Try>::Output>,
        {
            try_process(self, |i| i.collect())
        }

        #[unstable(feature = "iter_collect_into")]
        fn collect_into<E: Extend<Self::Item>>(self, collection: &mut E) -> &mut E
        where
            Self: Sized,
        {
            collection.extend(self);
            collection
        }

        fn partition<B, F>(self, mut f: F) -> (B, B)
        where
            Self: Sized,
            B: Default + Extend<Self::Item>,
            F: FnMut(&Self::Item) -> bool,
        {
            let mut left: B = Default::default();
            let mut right: B = Default::default();
            self.for_each(|x| match f(&x) {
                true => left.extend_one(x),
                false => right.extend_one(x),
            });
            (left, right)
        }

        #[unstable(feature = "iter_partition_in_place")]
        fn partition_in_place<'a, T: 'a, P>(mut self, mut predicate: P) -> usize
        where
            Self: Sized + DoubleEndedIterator<Item = &'a mut T>,
            P: FnMut(&T) -> bool,
        {
            let mut count = 0;
            while let Some(head) = self.next() {
                if !predicate(head) {
                    // The last item that belongs to the front takes the place.
                    loop {
                        let Some(tail) = self.next_back() else {
                            return count;
                        };
                        if predicate(tail) {
                            crate::mem::swap(head, tail);
                            break;
                        }
                    }
                }
                count += 1;
            }
            count
        }

        #[unstable(feature = "iter_is_partitioned")]
        fn is_partitioned<P>(mut self, mut predicate: P) -> bool
        where
            Self: Sized,
            P: FnMut(Self::Item) -> bool,
        {
            self.all(&mut predicate) || !self.any(predicate)
        }

        fn try_fold<B, F, R>(&mut self, init: B, mut f: F) -> R
        where
            Self: Sized,
            F: FnMut(B, Self::Item) -> R,
            R: Try<Output = B>,
        {
            let mut acc = init;
            while let Some(x) = self.next() {
                acc = f(acc, x)?;
            }
            R::from_output(acc)
        }

        fn try_for_each<F, R>(&mut self, mut f: F) -> R
        where
            Self: Sized,
            F: FnMut(Self::Item) -> R,
            R: Try<Output = ()>,
        {
            self.try_fold((), |(), x| f(x))
        }

        fn fold<B, F>(mut self, init: B, mut f: F) -> B
        where
            Self: Sized,
            F: FnMut(B, Self::Item) -> B,
        {
            let mut acc = init;
            while let Some(x) = self.next() {
                acc = f(acc, x);
            }
            acc
        }

        fn reduce<F>(mut self, f: F) -> Option<Self::Item>
        where
            Self: Sized,
            F: FnMut(Self::Item, Self::Item) -> Self::Item,
        {
            let first = self.next()?;
            Some(self.fold(first, f))
        }

        #[unstable(feature = "iterator_try_reduce")]
        fn try_reduce<R>(
            &mut self,
            f: impl FnMut(Self::Item, Self::Item) -> R,
        ) -> Wrap<R, Option<R::Output>>
        where
            Self: Sized,
            R: Try<Output = Self::Item, Residual: Residual<Option<Self::Item>>>,
        {
            let Some(first) = self.next() else {
                return Try::from_output(None);
            };
            match self.try_fold(first, f).branch() {
                ControlFlow::Continue(x) => Try::from_output(Some(x)),
                ControlFlow::Break(r) => FromResidual::from_residual(r),
            }
        }

        fn all<F>(&mut self, mut f: F) -> bool
        where
            Self: Sized,
            F: FnMut(Self::Item) -> bool,
        {
            while let Some(x) = self.next() {
                if !f(x) {
                    return false;
                }
            }
            true
        }

        fn any<F>(&mut self, mut f: F) -> bool
        where
            Self: Sized,
            F: FnMut(Self::Item) -> bool,
        {
            while let Some(x) = self.next() {
                if f(x) {
                    return true;
                }
            }
            false
        }

        fn find<P>(&mut self, mut predicate: P) -> Option<Self::Item>
        where
            Self: Sized,
            P: FnMut(&Self::Item) -> bool,
        {
            while let Some(x) = self.next() {
                if predicate(&x) {
                    return Some(x);
                }
            }
            None
        }

        fn find_map<B, F>(&mut self, mut f: F) -> Option<B>
        where
            Self: Sized,
            F: FnMut(Self::Item) -> Option<B>,
        {
            while let Some(x) = self.next() {
                if let Some(y) = f(x) {
                    return Some(y);
                }
            }
            None
        }

        #[unstable(feature = "try_find")]
        fn try_find<R>(
            &mut self,
            mut f: impl FnMut(&Self::Item) -> R,
        ) -> Wrap<R, Option<Self::Item>>
        where
            Self: Sized,
            R: Try<Output = bool, Residual: Residual<Option<Self::Item>>>,
        {
            while let Some(x) = self.next() {
                match f(&x).branch() {
                    ControlFlow::Continue(false) => {}
                    ControlFlow::Continue(true) => return Try::from_output(Some(x)),
                    ControlFlow::Break(r) => return FromResidual::from_residual(r),
                }
            }
            Try::from_output(None)
        }

        fn position<P>(&mut self, mut predicate: P) -> Option<usize>
        where
            Self: Sized,
            P: FnMut(Self::Item) -> bool,
        {
            let mut i = 0;
            while let Some(x) = self.next() {
                if predicate(x) {
                    return Some(i);
                }
                i += 1;
            }
            None
        }

        fn rposition<P>(&mut self, mut predicate: P) -> Option<usize>
        where
            P: FnMut(Self::Item) -> bool,
            Self: Sized + ExactSizeIterator + DoubleEndedIterator,
        {
            let mut i = self.len();
            while let Some(x) = self.next_back() {
                i -= 1;
                if predicate(x) {
                    return Some(i);
                }
            }
            None
        }

        fn max(self) -> Option<Self::Item>
        where
            Self: Sized,
            Self::Item: Ord,
        {
            Extreme::greatest(self)
        }

        fn min(self) -> Option<Self::Item>
        where
            Self: Sized,
            Self::Item: Ord,
        {
            Extreme::least(self)
        }

        fn max_by_key<B: Ord, F>(self, mut f: F) -> Option<Self::Item>
        where
            Self: Sized,
            F: FnMut(&Self::Item) -> B,
        {
            let (_, x) = self.map(|x| (f(&x), x)).max_by(|a, b| a.0.cmp(&b.0))?;
            Some(x)
        }

        fn max_by<F>(self, mut compare: F) -> Option<Self::Item>
        where
            Self: Sized,
            F: FnMut(&Self::Item, &Self::Item) -> Ordering,
        {
            self.reduce(|x, y| match compare(&x, &y) {
                Ordering::Greater => x,
                _ => y,
            })
        }

        fn min_by_key<B: Ord, F>(self, mut f: F) -> Option<Self::Item>
        where
            Self: Sized,
            F: FnMut(&Self::Item) -> B,
        {
            let (_, x) = self.map(|x| (f(&x), x)).min_by(|a, b| a.0.cmp(&b.0))?;
            Some(x)
        }

        fn min_by<F>(self, mut compare: F) -> Option<Self::Item>
        where
            Self: Sized,
            F: FnMut(&Self::Item, &Self::Item) -> Ordering,
        {
            self.reduce(|x, y| match compare(&x, &y) {
                Ordering::Greater => y,
                _ => x,
            })
        }

        fn rev(self) -> Rev<Self>
        where
            Self: Sized + DoubleEndedIterator,
        {
            Rev::new(self)
        }

        fn unzip<A, B, FromA, FromB>(self) -> (FromA, FromB)
        where
            FromA: Default + Extend<A>,
            FromB: Default + Extend<B>,
            Self: Sized + Iterator<Item = (A, B)>,
        {
            let mut parts: (FromA, FromB) = Default::default();
            parts.extend(self);
            parts
        }

        fn copied<'a, T>(self) -> Copied<Self>
        where
            T: Copy + 'a,
            Self: Sized + Iterator<Item = &'a T>,
        {
            Copied::new(self)
        }

        fn cloned<'a, T>(self) -> Cloned<Self>
        where
            T: Clone + 'a,
            Self: Sized + Iterator<Item = &'a T>,
        {
            Cloned::new(self)
        }

        fn cycle(self) -> Cycle<Self>
        where
            Self: Sized + Clone,
        {
            Cycle::new(self)
        }

        #[track_caller]
        #[unstable(feature = "iter_array_chunks")]
        fn array_chunks<const N: usize>(self) -> ArrayChunks<Self, N>
        where
            Self: Sized,
        {
            ArrayChunks::new(self)
        }

        fn sum<S>(self) -> S
        where
            Self: Sized,
            S: Sum<Self::Item>,
        {
            Sum::sum(self)
        }

        fn product<P>(self) -> P
        where
            Self: Sized,
            P: Product<Self::Item>,
        {
            Product::product(self)
        }

        fn cmp<I>(self, other: I) -> Ordering
        where
            I: IntoIterator<Item = Self::Item>,
            Self::Item: Ord,
            Self: Sized,
        {
            self.cmp_by(other, |x, y| x.cmp(&y))
        }

        #[unstable(feature = "iter_order_by")]
        fn cmp_by<I, F>(self, other: I, mut cmp: F) -> Ordering
        where
            Self: Sized,
            I: IntoIterator,
            F: FnMut(Self::Item, I::Item) -> Ordering,
        {
            let order = compare(self, other.into_iter(), |x, y| match cmp(x, y) {
                Ordering::Equal => ControlFlow::Continue(()),
                order => ControlFlow::Break(order),
            });
            match order {
                ControlFlow::Continue(order) | ControlFlow::Break(order) => order,
            }
        }

        fn partial_cmp<I>(self, other: I) -> Option<Ordering>
        where
            I: IntoIterator,
            Self::Item: PartialOrd<I::Item>,
            Self: Sized,
        {
            self.partial_cmp_by(other, |x, y| x.partial_cmp(&y))
        }

        #[unstable(feature = "iter_order_by")]
        fn partial_cmp_by<I, F>(self, other: I, mut partial_cmp: F) -> Option<Ordering>
        where
            Self: Sized,
            I: IntoIterator,
            F: FnMut(Self::Item, I::Item) -> Option<Ordering>,
        {
            let order = compare(self, other.into_iter(), |x, y| match partial_cmp(x, y) {
                Some(Ordering::Equal) => ControlFlow::Continue(()),
                order => ControlFlow::Break(order),
            });
            match order {
                ControlFlow::Continue(order) => Some(order),
                ControlFlow::Break(order) => order,
            }
        }

        fn eq<I>(self, other: I) -> bool
        where
            I: IntoIterator,
            Self::Item: PartialEq<I::Item>,
            Self: Sized,
        {
            self.eq_by(other, |x, y| x == y)
        }

        #[unstable(feature = "iter_order_by")]
        fn eq_by<I, F>(self, other: I, mut eq: F) -> bool
        where
            Self: Sized,
            I: IntoIterator,
            F: FnMut(Self::Item, I::Item) -> bool,
        {
            let order = compare(self, other.into_iter(), |x, y| match eq(x, y) {
                true => ControlFlow::Continue(()),
                false => ControlFlow::Break(()),
            });
            matches!(order, ControlFlow::Continue(Ordering::Equal))
        }

        fn ne<I>(self, other: I) -> bool
        where
            I: IntoIterator,
            Self::Item: PartialEq<I::Item>,
            Self: Sized,
        {
            !self.eq(other)
        }

        fn lt<I>(self, other: I) -> bool
        where
            I: IntoIterator,
            Self::Item: PartialOrd<I::Item>,
            Self: Sized,
        {
            self.partial_cmp(other) == Some(Ordering::Less)
        }

        fn le<I>(self, other: I) -> bool
        where
            I: IntoIterator,
            Self::Item: PartialOrd<I::Item>,
            Self: Sized,
        {
            matches!(self.partial_cmp(other), Some(Ordering::Less | Ordering::Equal))
        }

        fn gt<I>(self, other: I) -> bool
        where
            I: IntoIterator,
            Self::Item: PartialOrd<I::Item>,
            Self: Sized,
        {
            self.partial_cmp(other) == Some(Ordering::Greater)
        }

        fn ge<I>(self, other: I) -> bool
        where
            I: IntoIterator,
            Self::Item: PartialOrd<I::Item>,
            Self: Sized,
        {
            matches!(self.partial_cmp(other), Some(Ordering::Greater | Ordering::Equal))
        }

        fn is_sorted(self) -> bool
        where
            Self: Sized,
            Self::Item: PartialOrd,
        {
            self.is_sorted_by(|a, b| a <= b)
        }

        fn is_sorted_by<F>(mut self, mut compare: F) -> bool
        where
            Self: Sized,
            F: FnMut(&Self::Item, &Self::Item) -> bool,
        {
            let Some(mut last) = self.next() else {
                return true;
            };
            self.all(|x| {
                let holds = compare(&last, &x);
                if holds {
                    last = x;
                }
                holds
            })
        }

        fn is_sorted_by_key<F, K>(self, f: F) -> bool
        where
            Self: Sized,
            F: FnMut(Self::Item) -> K,
            K: PartialOrd,
        {
            self.map(f).is_sorted()
        }
    }

    /// Compares the items pairwise until `f` breaks. If it does not, the result is the order of
    /// the lengths.
    fn compare<A: Iterator, B: Iterator, T>(
        mut a: A,
        mut b: B,
        mut f: impl FnMut(A::Item, B::Item) -> ControlFlow<T>,
    ) -> ControlFlow<T, Ordering> {
        loop {
            let Some(x) = a.next() else {
                return ControlFlow::Continue(match b.next() {
                    Some(_) => Ordering::Less,
                    None => Ordering::Equal,
                });
            };
            let Some(y) = b.next() else {
                return ControlFlow::Continue(Ordering::Greater);
            };
            f(x, y)?;
        }
    }

    impl<I: Iterator + ?Sized> Iterator for &mut I {
        type Item = I::Item;
        #[inline]
        fn next(&mut self) -> Option<I::Item> {
            (**self).next()
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            (**self).size_hint()
        }
        fn advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            (**self).advance_by(n)
        }
        fn nth(&mut self, n: usize) -> Option<I::Item> {
            (**self).nth(n)
        }
    }

    pub trait DoubleEndedIterator: Iterator {
        fn next_back(&mut self) -> Option<Self::Item>;

        #[unstable(feature = "iter_next_chunk")]
        fn next_chunk_back<const N: usize>(
            &mut self,
        ) -> Result<[Self::Item; N], array::IntoIter<Self::Item, N>>
        where
            Self: Sized,
        {
            array::fill_back(self, N)
        }

        #[unstable(feature = "iter_advance_by")]
        fn advance_back_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            let mut left = n;
            while left > 0 && self.next_back().is_some() {
                left -= 1;
            }
            remaining(left)
        }

        fn nth_back(&mut self, n: usize) -> Option<Self::Item> {
            self.advance_back_by(n).ok()?;
            self.next_back()
        }

        fn try_rfold<B, F, R>(&mut self, init: B, mut f: F) -> R
        where
            Self: Sized,
            F: FnMut(B, Self::Item) -> R,
            R: Try<Output = B>,
        {
            let mut acc = init;
            while let Some(x) = self.next_back() {
                acc = f(acc, x)?;
            }
            R::from_output(acc)
        }

        fn rfold<B, F>(mut self, init: B, mut f: F) -> B
        where
            Self: Sized,
            F: FnMut(B, Self::Item) -> B,
        {
            let mut acc = init;
            while let Some(x) = self.next_back() {
                acc = f(acc, x);
            }
            acc
        }

        fn rfind<P>(&mut self, mut predicate: P) -> Option<Self::Item>
        where
            Self: Sized,
            P: FnMut(&Self::Item) -> bool,
        {
            while let Some(x) = self.next_back() {
                if predicate(&x) {
                    return Some(x);
                }
            }
            None
        }
    }

    impl<I: DoubleEndedIterator + ?Sized> DoubleEndedIterator for &mut I {
        #[inline]
        fn next_back(&mut self) -> Option<I::Item> {
            (**self).next_back()
        }
        fn advance_back_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            (**self).advance_back_by(n)
        }
        fn nth_back(&mut self, n: usize) -> Option<I::Item> {
            (**self).nth_back(n)
        }
    }

    pub trait ExactSizeIterator: Iterator {
        fn len(&self) -> usize {
            let (lower, upper) = self.size_hint();
            assert_eq!(upper, Some(lower));
            lower
        }
        #[unstable(feature = "exact_size_is_empty")]
        fn is_empty(&self) -> bool {
            self.len() == 0
        }
    }

    impl<I: ExactSizeIterator + ?Sized> ExactSizeIterator for &mut I {
        fn len(&self) -> usize {
            (**self).len()
        }
        fn is_empty(&self) -> bool {
            (**self).is_empty()
        }
    }

    pub trait FusedIterator: Iterator {}

    /// An iterator whose `size_hint` is exact. The upper bound is `None` only if there are more
    /// elements than `usize` can count.
    #[unstable(feature = "trusted_len")]
    pub unsafe trait TrustedLen: Iterator {}

    /// An iterator that makes at most one item of each element that a vector has given away. A
    /// vector can take the items in the memory of the elements. One that holds an item, such as
    /// `Peekable`, is none: a clone of it has the item, but no element for it.
    pub(crate) unsafe trait InPlace: Iterator {
        type Element;
        fn source(&mut self) -> &mut crate::vec::IntoIter<Self::Element>;
    }
    unsafe impl<I: InPlace<Item: Try<Residual = R>>, R> InPlace for Shunt<'_, I, R> {
        type Element = I::Element;
        #[inline]
        fn source(&mut self) -> &mut crate::vec::IntoIter<I::Element> {
            self.iter.source()
        }
    }

    impl<I: FusedIterator + ?Sized> FusedIterator for &mut I {}

    #[diagnostic::on_unimplemented(message = "`{Self}` is not an iterator")]
    pub trait IntoIterator {
        type Item;
        type IntoIter: Iterator<Item = Self::Item>;
        fn into_iter(self) -> Self::IntoIter;
    }

    const impl<I: Iterator> IntoIterator for I {
        type Item = I::Item;
        type IntoIter = I;
        #[inline]
        fn into_iter(self) -> I {
            self
        }
    }

    #[diagnostic::on_unimplemented(message = "a value of type `{Self}` cannot be built from an iterator over elements of type `{A}`")]
    pub trait FromIterator<A>: Sized {
        fn from_iter<T: IntoIterator<Item = A>>(iter: T) -> Self;
    }

    pub trait Extend<A> {
        fn extend<T: IntoIterator<Item = A>>(&mut self, iter: T);
        #[unstable(feature = "extend_one")]
        fn extend_one(&mut self, item: A) {
            self.extend(Some(item));
        }
        #[unstable(feature = "extend_one")]
        fn extend_reserve(&mut self, additional: usize) {
            let _ = additional;
        }
        #[unstable(feature = "extend_one_unchecked")]
        unsafe fn extend_one_unchecked(&mut self, item: A)
        where
            Self: Sized,
        {
            self.extend_one(item);
        }
    }

    impl Extend<()> for () {
        fn extend<T: IntoIterator<Item = ()>>(&mut self, iter: T) {
            iter.into_iter().for_each(drop)
        }
        fn extend_one(&mut self, _: ()) {}
    }

    impl FromIterator<()> for () {
        fn from_iter<T: IntoIterator<Item = ()>>(iter: T) {
            iter.into_iter().for_each(drop)
        }
    }

    macro_rules! tuples {
        ($(($($t:ident $e:ident $i:tt)+))+) => { $(
            impl<$($t, $e: Extend<$t>),+> Extend<($($t,)+)> for ($($e,)+) {
                fn extend<T: IntoIterator<Item = ($($t,)+)>>(&mut self, iter: T) {
                    let iter = iter.into_iter();
                    let (lower, _) = iter.size_hint();
                    if lower > 0 {
                        self.extend_reserve(lower);
                    }
                    iter.for_each(|x| self.extend_one(x));
                }
                fn extend_one(&mut self, item: ($($t,)+)) {
                    $(self.$i.extend_one(item.$i);)+
                }
                fn extend_reserve(&mut self, additional: usize) {
                    $(self.$i.extend_reserve(additional);)+
                }
            }
            impl<$($t, $e: Default + Extend<$t>),+> FromIterator<($($t,)+)> for ($($e,)+) {
                fn from_iter<T: IntoIterator<Item = ($($t,)+)>>(iter: T) -> Self {
                    let mut parts = ($($e::default(),)+);
                    parts.extend(iter);
                    parts
                }
            }
        )+ };
    }
    tuples! {
        (A EA 0)
        (A EA 0 B EB 1)
        (A EA 0 B EB 1 C EC 2)
        (A EA 0 B EB 1 C EC 2 D ED 3)
        (A EA 0 B EB 1 C EC 2 D ED 3 E EE 4)
        (A EA 0 B EB 1 C EC 2 D ED 3 E EE 4 F EF 5)
        (A EA 0 B EB 1 C EC 2 D ED 3 E EE 4 F EF 5 G EG 6)
        (A EA 0 B EB 1 C EC 2 D ED 3 E EE 4 F EF 5 G EG 6 H EH 7)
        (A EA 0 B EB 1 C EC 2 D ED 3 E EE 4 F EF 5 G EG 6 H EH 7 I EI 8)
        (A EA 0 B EB 1 C EC 2 D ED 3 E EE 4 F EF 5 G EG 6 H EH 7 I EI 8 J EJ 9)
        (A EA 0 B EB 1 C EC 2 D ED 3 E EE 4 F EF 5 G EG 6 H EH 7 I EI 8 J EJ 9 K EK 10)
        (A EA 0 B EB 1 C EC 2 D ED 3 E EE 4 F EF 5 G EG 6 H EH 7 I EI 8 J EJ 9 K EK 10 L EL 11)
    }

    /// The outputs of an iterator over `Try` types, which ends at the first residual.
    pub(crate) struct Shunt<'a, I, R> {
        iter: I,
        residual: &'a mut Option<R>,
    }

    impl<I: Iterator<Item: Try<Residual = R>>, R> Iterator for Shunt<'_, I, R> {
        type Item = <I::Item as Try>::Output;
        fn next(&mut self) -> Option<Self::Item> {
            match self.iter.next()?.branch() {
                ControlFlow::Continue(x) => Some(x),
                ControlFlow::Break(r) => {
                    *self.residual = Some(r);
                    None
                }
            }
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            match self.residual {
                Some(_) => (0, Some(0)),
                None => (0, self.iter.size_hint().1),
            }
        }
    }

    /// What `f` makes of the outputs, or the first residual.
    pub(crate) fn try_process<I, R, U>(
        iter: I,
        f: impl FnOnce(Shunt<'_, I, R>) -> U,
    ) -> Wrap<I::Item, U>
    where
        I: Iterator<Item: Try<Residual = R>>,
        R: Residual<U>,
    {
        let mut residual = None;
        let value = f(Shunt { iter, residual: &mut residual });
        match residual {
            Some(r) => FromResidual::from_residual(r),
            None => Try::from_output(value),
        }
    }

    impl<A, V: FromIterator<A>> FromIterator<Option<A>> for Option<V> {
        fn from_iter<T: IntoIterator<Item = Option<A>>>(iter: T) -> Option<V> {
            try_process(iter.into_iter(), |i| i.collect())
        }
    }

    impl<A, E, V: FromIterator<A>> FromIterator<Result<A, E>> for Result<V, E> {
        fn from_iter<T: IntoIterator<Item = Result<A, E>>>(iter: T) -> Result<V, E> {
            try_process(iter.into_iter(), |i| i.collect())
        }
    }

    #[diagnostic::on_unimplemented(message = "a value of type `{Self}` cannot be made by summing an iterator over elements of type `{A}`")]
    pub trait Sum<A = Self>: Sized {
        fn sum<I: Iterator<Item = A>>(iter: I) -> Self;
    }

    #[diagnostic::on_unimplemented(message = "a value of type `{Self}` cannot be made by multiplying all elements of type `{A}` from an iterator")]
    pub trait Product<A = Self>: Sized {
        fn product<I: Iterator<Item = A>>(iter: I) -> Self;
    }

    macro_rules! sums {
        ($zero:expr, $one:expr; $($t:ty)*) => { $(
            impl Sum for $t {
                #[rustc_inherit_overflow_checks]
                fn sum<I: Iterator<Item = $t>>(iter: I) -> $t {
                    iter.fold($zero, #[rustc_inherit_overflow_checks] |a, b| a + b)
                }
            }
            impl Product for $t {
                #[rustc_inherit_overflow_checks]
                fn product<I: Iterator<Item = $t>>(iter: I) -> $t {
                    iter.fold($one, #[rustc_inherit_overflow_checks] |a, b| a * b)
                }
            }
            impl<'a> Sum<&'a $t> for $t {
                #[rustc_inherit_overflow_checks]
                fn sum<I: Iterator<Item = &'a $t>>(iter: I) -> $t {
                    iter.fold($zero, #[rustc_inherit_overflow_checks] |a, b| a + *b)
                }
            }
            impl<'a> Product<&'a $t> for $t {
                #[rustc_inherit_overflow_checks]
                fn product<I: Iterator<Item = &'a $t>>(iter: I) -> $t {
                    iter.fold($one, #[rustc_inherit_overflow_checks] |a, b| a * *b)
                }
            }
        )* };
    }
    macro_rules! integer_sums {
        ($($t:ty)*) => {
            sums! { 0, 1; $($t)* }
            sums! { Wrapping(0), Wrapping(1); $(Wrapping<$t>)* }
        };
    }
    integer_sums! { i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize }
    sums! {
        Saturating(0), Saturating(1);
        Saturating<u8> Saturating<u16> Saturating<u32> Saturating<u64> Saturating<u128>
        Saturating<usize>
    }
    // Adding -0.0 changes no number.
    sums! { -0.0, 1.0; f32 f64 }

    macro_rules! try_sums {
        ($trait:ident $method:ident) => {
            impl<T: $trait<U>, U> $trait<Option<U>> for Option<T> {
                fn $method<I: Iterator<Item = Option<U>>>(iter: I) -> Option<T> {
                    try_process(iter, |i| i.$method())
                }
            }
            impl<T: $trait<U>, U, E> $trait<Result<U, E>> for Result<T, E> {
                fn $method<I: Iterator<Item = Result<U, E>>>(iter: I) -> Result<T, E> {
                    try_process(iter, |i| i.$method())
                }
            }
        };
    }
    try_sums! { Sum sum }
    try_sums! { Product product }

    /// The types of which there are ranges to iterate over.
    #[unstable(feature = "step_trait")]
    pub trait Step: Clone + PartialOrd + Sized {
        fn steps_between(start: &Self, end: &Self) -> (usize, Option<usize>);
        fn forward_checked(start: Self, count: usize) -> Option<Self>;
        fn forward_overflowing(start: Self, count: usize) -> (Self, bool);
        fn forward(start: Self, count: usize) -> Self {
            Step::forward_checked(start, count).expect("overflow in `Step::forward`")
        }
        unsafe fn forward_unchecked(start: Self, count: usize) -> Self {
            Step::forward(start, count)
        }
        fn backward_checked(start: Self, count: usize) -> Option<Self>;
        fn backward_overflowing(start: Self, count: usize) -> (Self, bool);
        fn backward(start: Self, count: usize) -> Self {
            Step::backward_checked(start, count).expect("overflow in `Step::backward`")
        }
        unsafe fn backward_unchecked(start: Self, count: usize) -> Self {
            Step::backward(start, count)
        }
    }

    /// The steps from `start` to `end`, of which there are `n`.
    fn steps<T: PartialOrd>(start: &T, end: &T, n: impl TryInto<usize>) -> (usize, Option<usize>) {
        if start > end {
            return (0, None);
        }
        match n.try_into() {
            Ok(n) => (n, Some(n)),
            Err(_) => (usize::MAX, None),
        }
    }

    macro_rules! integer_steps {
        ($add:ident $overflowing_add:ident $sub:ident $overflowing_sub:ident; $($t:ident $u:ident)*) => { $(
            impl Step for $t {
                #[inline]
                fn steps_between(start: &$t, end: &$t) -> (usize, Option<usize>) {
                    steps(start, end, end.wrapping_sub(*start) as $u)
                }
                #[inline]
                fn forward_checked(start: $t, count: usize) -> Option<$t> {
                    start.$add($u::try_from(count).ok()?)
                }
                fn forward_overflowing(start: $t, count: usize) -> ($t, bool) {
                    let (end, overflows) = start.$overflowing_add(count as $u);
                    (end, overflows || $u::try_from(count).is_err())
                }
                #[inline]
                #[rustc_inherit_overflow_checks]
                #[allow(arithmetic_overflow)]
                fn forward(start: $t, count: usize) -> $t {
                    if Self::forward_checked(start, count).is_none() {
                        let _ = $t::MAX + 1;
                    }
                    start.wrapping_add(count as $t)
                }
                #[inline]
                unsafe fn forward_unchecked(start: $t, count: usize) -> $t {
                    start.wrapping_add(count as $t)
                }
                #[inline]
                fn backward_checked(start: $t, count: usize) -> Option<$t> {
                    start.$sub($u::try_from(count).ok()?)
                }
                fn backward_overflowing(start: $t, count: usize) -> ($t, bool) {
                    let (end, overflows) = start.$overflowing_sub(count as $u);
                    (end, overflows || $u::try_from(count).is_err())
                }
                #[inline]
                #[rustc_inherit_overflow_checks]
                #[allow(arithmetic_overflow)]
                fn backward(start: $t, count: usize) -> $t {
                    if Self::backward_checked(start, count).is_none() {
                        let _ = $t::MIN - 1;
                    }
                    start.wrapping_sub(count as $t)
                }
                #[inline]
                unsafe fn backward_unchecked(start: $t, count: usize) -> $t {
                    start.wrapping_sub(count as $t)
                }
            }
        )* };
    }
    integer_steps! {
        checked_add overflowing_add checked_sub overflowing_sub;
        u8 u8 u16 u16 u32 u32 u64 u64 u128 u128 usize usize
    }
    integer_steps! {
        checked_add_unsigned overflowing_add_unsigned checked_sub_unsigned overflowing_sub_unsigned;
        i8 u8 i16 u16 i32 u32 i64 u64 i128 u128 isize usize
    }

    macro_rules! nonzero_steps {
        ($($t:ident)*) => { $(
            impl Step for NonZero<$t> {
                fn steps_between(start: &Self, end: &Self) -> (usize, Option<usize>) {
                    Step::steps_between(&start.get(), &end.get())
                }
                fn forward_checked(start: Self, count: usize) -> Option<Self> {
                    Self::new(Step::forward_checked(start.get(), count)?)
                }
                fn forward_overflowing(start: Self, count: usize) -> (Self, bool) {
                    match Step::forward_checked(start, count) {
                        Some(end) => (end, false),
                        None => (Self::MAX, true),
                    }
                }
                #[rustc_inherit_overflow_checks]
                #[allow(arithmetic_overflow)]
                fn forward(start: Self, count: usize) -> Self {
                    let end = Step::forward_checked(start, count);
                    if end.is_none() {
                        let _ = $t::MAX + 1;
                    }
                    end.unwrap_or(Self::MAX)
                }
                fn backward_checked(start: Self, count: usize) -> Option<Self> {
                    Self::new(Step::backward_checked(start.get(), count)?)
                }
                fn backward_overflowing(start: Self, count: usize) -> (Self, bool) {
                    match Step::backward_checked(start, count) {
                        Some(end) => (end, false),
                        None => (Self::MIN, true),
                    }
                }
                #[rustc_inherit_overflow_checks]
                #[allow(arithmetic_overflow)]
                fn backward(start: Self, count: usize) -> Self {
                    let end = Step::backward_checked(start, count);
                    if end.is_none() {
                        let _ = $t::MIN - 1;
                    }
                    end.unwrap_or(Self::MIN)
                }
            }
        )* };
    }
    nonzero_steps! { u8 u16 u32 u64 u128 usize }

    const impl Step for char {
        fn steps_between(start: &char, end: &char) -> (usize, Option<usize>) {
            let (first, last) = (*start as u32, *end as u32);
            // The surrogates are not characters.
            let gap = if first < 0xD800 && 0xE000 <= last { 0x800 } else { 0 };
            steps(start, end, last.wrapping_sub(first).wrapping_sub(gap))
        }
        fn forward_checked(start: char, count: usize) -> Option<char> {
            let start = start as u32;
            let mut end = u32::forward_checked(start, count)?;
            if start < 0xD800 && 0xD800 <= end {
                end = u32::forward_checked(end, 0x800)?;
            }
            char::from_u32(end)
        }
        fn forward_overflowing(start: char, count: usize) -> (char, bool) {
            match Step::forward_checked(start, count) {
                Some(end) => (end, false),
                None => (char::MAX, true),
            }
        }
        fn backward_checked(start: char, count: usize) -> Option<char> {
            let start = start as u32;
            let mut end = u32::backward_checked(start, count)?;
            if start >= 0xE000 && 0xE000 > end {
                end = u32::backward_checked(end, 0x800)?;
            }
            char::from_u32(end)
        }
        fn backward_overflowing(start: char, count: usize) -> (char, bool) {
            match Step::backward_checked(start, count) {
                Some(end) => (end, false),
                None => (char::MIN, true),
            }
        }
    }
}

/// The types that the methods of `Iterator` return.
/// The greatest and the least of items.
mod __iter_extremes {
    pub trait Extreme: Sized {
        fn greatest(items: impl Iterator<Item = Self>) -> Option<Self>;
        fn least(items: impl Iterator<Item = Self>) -> Option<Self>;
    }
    impl<T: Ord> Extreme for T {
        #[inline]
        default fn greatest(items: impl Iterator<Item = T>) -> Option<T> {
            items.max_by(Ord::cmp)
        }
        #[inline]
        default fn least(items: impl Iterator<Item = T>) -> Option<T> {
            items.min_by(Ord::cmp)
        }
    }

    /// The number that a reference leads to stays beside it, and is not loaded again.
    macro_rules! references {
        ($($t:ty)*) => { $(
            impl Extreme for &$t {
                #[inline]
                fn greatest(items: impl Iterator<Item = Self>) -> Option<Self> {
                    let numbers = items.map(|item| (*item, item));
                    numbers.reduce(|a, b| if a.0 > b.0 { a } else { b }).map(|(_, item)| item)
                }
                #[inline]
                fn least(items: impl Iterator<Item = Self>) -> Option<Self> {
                    let numbers = items.map(|item| (*item, item));
                    numbers.reduce(|a, b| if b.0 < a.0 { b } else { a }).map(|(_, item)| item)
                }
            }
        )* };
    }
    references!(char i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize);
}

mod __iter_adapters {
    use crate::array;
    use crate::fmt;
    use crate::iter::{
        DoubleEndedIterator, Empty, ExactSizeIterator, FusedIterator, InPlace, IntoIterator,
        Iterator, Once, OnceWith, Repeat, RepeatWith, remaining,
    };
    use crate::mem;
    use crate::num::NonZero;
    use crate::option;
    use crate::result;

    type Hint = (usize, Option<usize>);

    fn add(a: Hint, b: Hint) -> Hint {
        let upper = a.1.zip(b.1).and_then(|(a, b)| a.checked_add(b));
        (a.0.saturating_add(b.0), upper)
    }

    /// The hint of an iterator that is dropped at its end.
    fn hint<I: Iterator>(iter: &Option<I>) -> Hint {
        iter.as_ref().map_or((0, Some(0)), |i| i.size_hint())
    }

    /// An item of an iterator that is dropped at its end.
    #[inline]
    fn pull<I, T>(iter: &mut Option<I>, f: impl FnOnce(&mut I) -> Option<T>) -> Option<T> {
        let x = f(iter.as_mut()?);
        if x.is_none() {
            *iter = None;
        }
        x
    }

    macro_rules! forward_len {
        () => {
            fn len(&self) -> usize {
                self.iter.len()
            }
            fn is_empty(&self) -> bool {
                self.iter.is_empty()
            }
        };
    }

    macro_rules! defaults {
        ($($name:ident)*) => { $(
            impl<I: Default> Default for $name<I> {
                fn default() -> Self {
                    $name::new(Default::default())
                }
            }
        )* };
    }
    defaults! { Cloned Copied Enumerate Fuse Rev }

    macro_rules! with_function {
        ($($name:ident)*) => { $(
            #[derive(Clone)]
            pub struct $name<I, F> {
                iter: I,
                f: F,
            }
            impl<I, F> $name<I, F> {
                pub(crate) fn new(iter: I, f: F) -> Self {
                    $name { iter, f }
                }
            }
            impl<I: fmt::Debug, F> fmt::Debug for $name<I, F> {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.debug_struct(stringify!($name)).field("iter", &self.iter).finish()
                }
            }
        )* };
    }
    with_function! { Map Filter FilterMap Inspect MapWhile }

    impl<B, I: Iterator, F: FnMut(I::Item) -> B> Iterator for Map<I, F> {
        type Item = B;
        #[inline]
        fn next(&mut self) -> Option<B> {
            self.iter.next().map(&mut self.f)
        }
        fn size_hint(&self) -> Hint {
            self.iter.size_hint()
        }
        fn fold<A, G: FnMut(A, B) -> A>(mut self, init: A, mut g: G) -> A {
            self.iter.fold(init, |acc, x| g(acc, (self.f)(x)))
        }
    }

    impl<B, I: DoubleEndedIterator, F: FnMut(I::Item) -> B> DoubleEndedIterator for Map<I, F> {
        #[inline]
        fn next_back(&mut self) -> Option<B> {
            self.iter.next_back().map(&mut self.f)
        }
    }

    impl<B, I: ExactSizeIterator, F: FnMut(I::Item) -> B> ExactSizeIterator for Map<I, F> {
        forward_len! {}
    }

    impl<B, I: FusedIterator, F: FnMut(I::Item) -> B> FusedIterator for Map<I, F> {}

    impl<I: Iterator, F: FnMut(&I::Item) -> bool> Iterator for Filter<I, F> {
        type Item = I::Item;
        #[inline]
        fn next(&mut self) -> Option<I::Item> {
            self.iter.find(&mut self.f)
        }
        fn size_hint(&self) -> Hint {
            (0, self.iter.size_hint().1)
        }
        fn fold<A, G: FnMut(A, I::Item) -> A>(mut self, init: A, mut g: G) -> A {
            self.iter.fold(init, |acc, x| if (self.f)(&x) { g(acc, x) } else { acc })
        }
    }

    impl<I: DoubleEndedIterator, F: FnMut(&I::Item) -> bool> DoubleEndedIterator for Filter<I, F> {
        #[inline]
        fn next_back(&mut self) -> Option<I::Item> {
            self.iter.rfind(&mut self.f)
        }
    }

    impl<I: FusedIterator, F: FnMut(&I::Item) -> bool> FusedIterator for Filter<I, F> {}

    impl<B, I: Iterator, F: FnMut(I::Item) -> Option<B>> Iterator for FilterMap<I, F> {
        type Item = B;
        #[inline]
        fn next(&mut self) -> Option<B> {
            self.iter.find_map(&mut self.f)
        }
        fn size_hint(&self) -> Hint {
            (0, self.iter.size_hint().1)
        }
        fn fold<A, G: FnMut(A, B) -> A>(mut self, init: A, mut g: G) -> A {
            self.iter.fold(init, |acc, x| match (self.f)(x) {
                Some(y) => g(acc, y),
                None => acc,
            })
        }
    }

    impl<B, I: DoubleEndedIterator, F: FnMut(I::Item) -> Option<B>> DoubleEndedIterator
        for FilterMap<I, F>
    {
        fn next_back(&mut self) -> Option<B> {
            loop {
                if let y @ Some(_) = (self.f)(self.iter.next_back()?) {
                    return y;
                }
            }
        }
    }

    impl<B, I: FusedIterator, F: FnMut(I::Item) -> Option<B>> FusedIterator for FilterMap<I, F> {}

    impl<I: Iterator, F: FnMut(&I::Item)> Iterator for Inspect<I, F> {
        type Item = I::Item;
        #[inline]
        fn next(&mut self) -> Option<I::Item> {
            self.iter.next().inspect(&mut self.f)
        }
        fn size_hint(&self) -> Hint {
            self.iter.size_hint()
        }
    }

    impl<I: DoubleEndedIterator, F: FnMut(&I::Item)> DoubleEndedIterator for Inspect<I, F> {
        #[inline]
        fn next_back(&mut self) -> Option<I::Item> {
            self.iter.next_back().inspect(&mut self.f)
        }
    }

    impl<I: ExactSizeIterator, F: FnMut(&I::Item)> ExactSizeIterator for Inspect<I, F> {
        forward_len! {}
    }

    impl<I: FusedIterator, F: FnMut(&I::Item)> FusedIterator for Inspect<I, F> {}

    impl<B, I: Iterator, F: FnMut(I::Item) -> Option<B>> Iterator for MapWhile<I, F> {
        type Item = B;
        #[inline]
        fn next(&mut self) -> Option<B> {
            (self.f)(self.iter.next()?)
        }
        fn size_hint(&self) -> Hint {
            (0, self.iter.size_hint().1)
        }
    }

    macro_rules! with_flag {
        ($($name:ident)*) => { $(
            #[derive(Clone)]
            pub struct $name<I, P> {
                iter: I,
                /// Whether an item was found for which the predicate does not hold.
                flag: bool,
                predicate: P,
            }
            impl<I, P> $name<I, P> {
                pub(crate) fn new(iter: I, predicate: P) -> Self {
                    $name { iter, flag: false, predicate }
                }
            }
            impl<I: fmt::Debug, P> fmt::Debug for $name<I, P> {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.debug_struct(stringify!($name))
                        .field("iter", &self.iter)
                        .field("flag", &self.flag)
                        .finish()
                }
            }
            impl<I: FusedIterator, P: FnMut(&I::Item) -> bool> FusedIterator for $name<I, P> {}
        )* };
    }
    with_flag! { SkipWhile TakeWhile }

    impl<I: Iterator, P: FnMut(&I::Item) -> bool> Iterator for SkipWhile<I, P> {
        type Item = I::Item;
        fn next(&mut self) -> Option<I::Item> {
            while !self.flag {
                let x = self.iter.next()?;
                if !(self.predicate)(&x) {
                    self.flag = true;
                    return Some(x);
                }
            }
            self.iter.next()
        }
        fn size_hint(&self) -> Hint {
            (0, self.iter.size_hint().1)
        }
        #[inline]
        fn fold<B, F: FnMut(B, I::Item) -> B>(mut self, init: B, mut f: F) -> B {
            let Some(first) = self.next() else {
                return init;
            };
            let acc = f(init, first);
            self.iter.fold(acc, f)
        }
    }

    impl<I: Iterator, P: FnMut(&I::Item) -> bool> Iterator for TakeWhile<I, P> {
        type Item = I::Item;
        fn next(&mut self) -> Option<I::Item> {
            if self.flag {
                return None;
            }
            let x = self.iter.next()?;
            self.flag = !(self.predicate)(&x);
            if self.flag { None } else { Some(x) }
        }
        fn size_hint(&self) -> Hint {
            if self.flag { (0, Some(0)) } else { (0, self.iter.size_hint().1) }
        }
    }

    #[derive(Clone)]
    pub struct Scan<I, St, F> {
        iter: I,
        f: F,
        state: St,
    }

    impl<I, St, F> Scan<I, St, F> {
        pub(crate) const fn new(iter: I, state: St, f: F) -> Self {
            Scan { iter, f, state }
        }
    }

    impl<I: fmt::Debug, St: fmt::Debug, F> fmt::Debug for Scan<I, St, F> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Scan").field("iter", &self.iter).field("state", &self.state).finish()
        }
    }

    impl<B, I: Iterator, St, F: FnMut(&mut St, I::Item) -> Option<B>> Iterator for Scan<I, St, F> {
        type Item = B;
        fn next(&mut self) -> Option<B> {
            let x = self.iter.next()?;
            (self.f)(&mut self.state, x)
        }
        fn size_hint(&self) -> Hint {
            (0, self.iter.size_hint().1)
        }
    }

    #[derive(Clone)]
    pub struct Cloned<I> {
        iter: I,
    }

    impl<I: fmt::Debug> fmt::Debug for Cloned<I> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Cloned").field("it", &self.iter).finish()
        }
    }

    impl<I> Cloned<I> {
        pub(crate) const fn new(iter: I) -> Self {
            Cloned { iter }
        }
    }

    impl<'a, I: Iterator<Item = &'a T>, T: Clone + 'a> Iterator for Cloned<I> {
        type Item = T;
        #[inline]
        fn next(&mut self) -> Option<T> {
            self.iter.next().cloned()
        }
        fn size_hint(&self) -> Hint {
            self.iter.size_hint()
        }
        fn fold<A, F: FnMut(A, T) -> A>(self, init: A, mut f: F) -> A {
            self.iter.fold(init, |acc, x| f(acc, x.clone()))
        }
    }

    impl<'a, I: DoubleEndedIterator<Item = &'a T>, T: Clone + 'a> DoubleEndedIterator for Cloned<I> {
        #[inline]
        fn next_back(&mut self) -> Option<T> {
            self.iter.next_back().cloned()
        }
    }

    impl<'a, I: ExactSizeIterator<Item = &'a T>, T: Clone + 'a> ExactSizeIterator for Cloned<I> {
        forward_len! {}
    }

    impl<'a, I: FusedIterator<Item = &'a T>, T: Clone + 'a> FusedIterator for Cloned<I> {}

    #[derive(Clone)]
    pub struct Copied<I> {
        iter: I,
    }

    impl<I: fmt::Debug> fmt::Debug for Copied<I> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Copied").field("it", &self.iter).finish()
        }
    }

    impl<I> Copied<I> {
        pub(crate) const fn new(iter: I) -> Self {
            Copied { iter }
        }
    }

    impl<'a, I: Iterator<Item = &'a T>, T: Copy + 'a> Iterator for Copied<I> {
        type Item = T;
        #[inline]
        fn next(&mut self) -> Option<T> {
            self.iter.next().copied()
        }
        fn size_hint(&self) -> Hint {
            self.iter.size_hint()
        }
        fn count(self) -> usize {
            self.iter.count()
        }
        fn last(self) -> Option<T> {
            self.iter.last().copied()
        }
        fn advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            self.iter.advance_by(n)
        }
        fn nth(&mut self, n: usize) -> Option<T> {
            self.iter.nth(n).copied()
        }
        fn fold<A, F: FnMut(A, T) -> A>(self, init: A, mut f: F) -> A {
            self.iter.fold(init, |acc, x| f(acc, *x))
        }
    }

    impl<'a, I: DoubleEndedIterator<Item = &'a T>, T: Copy + 'a> DoubleEndedIterator for Copied<I> {
        #[inline]
        fn next_back(&mut self) -> Option<T> {
            self.iter.next_back().copied()
        }
        fn advance_back_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            self.iter.advance_back_by(n)
        }
    }

    impl<'a, I: ExactSizeIterator<Item = &'a T>, T: Copy + 'a> ExactSizeIterator for Copied<I> {
        forward_len! {}
    }

    impl<'a, I: FusedIterator<Item = &'a T>, T: Copy + 'a> FusedIterator for Copied<I> {}

    #[derive(Clone, Debug)]
    pub struct Rev<I> {
        iter: I,
    }

    impl<I> Rev<I> {
        pub(crate) const fn new(iter: I) -> Self {
            Rev { iter }
        }
        #[unstable(feature = "rev_into_inner")]
        pub fn into_inner(self) -> I {
            self.iter
        }
    }

    impl<I: DoubleEndedIterator> Iterator for Rev<I> {
        type Item = I::Item;
        #[inline]
        fn next(&mut self) -> Option<I::Item> {
            self.iter.next_back()
        }
        fn size_hint(&self) -> Hint {
            self.iter.size_hint()
        }
        fn advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            self.iter.advance_back_by(n)
        }
        fn nth(&mut self, n: usize) -> Option<I::Item> {
            self.iter.nth_back(n)
        }
        fn fold<A, F: FnMut(A, I::Item) -> A>(self, init: A, f: F) -> A {
            self.iter.rfold(init, f)
        }
    }

    impl<I: DoubleEndedIterator> DoubleEndedIterator for Rev<I> {
        #[inline]
        fn next_back(&mut self) -> Option<I::Item> {
            self.iter.next()
        }
        fn advance_back_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            self.iter.advance_by(n)
        }
        fn nth_back(&mut self, n: usize) -> Option<I::Item> {
            self.iter.nth(n)
        }
        fn rfold<A, F: FnMut(A, I::Item) -> A>(self, init: A, f: F) -> A {
            self.iter.fold(init, f)
        }
    }

    impl<I: ExactSizeIterator + DoubleEndedIterator> ExactSizeIterator for Rev<I> {
        forward_len! {}
    }

    impl<I: FusedIterator + DoubleEndedIterator> FusedIterator for Rev<I> {}

    #[derive(Clone, Debug)]
    pub struct Enumerate<I> {
        iter: I,
        count: usize,
    }

    impl<I> Enumerate<I> {
        pub(crate) const fn new(iter: I) -> Self {
            Enumerate { iter, count: 0 }
        }
        #[unstable(feature = "next_index")]
        pub fn next_index(&self) -> usize {
            self.count
        }
    }

    impl<I: Iterator> Iterator for Enumerate<I> {
        type Item = (usize, I::Item);
        #[inline]
        #[rustc_inherit_overflow_checks]
        fn next(&mut self) -> Option<(usize, I::Item)> {
            let x = self.iter.next()?;
            let i = self.count;
            self.count += 1;
            Some((i, x))
        }
        fn size_hint(&self) -> Hint {
            self.iter.size_hint()
        }
        fn count(self) -> usize {
            self.iter.count()
        }
        #[rustc_inherit_overflow_checks]
        fn advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            let done = self.iter.advance_by(n);
            self.count += match done {
                Ok(()) => n,
                Err(left) => n - left.get(),
            };
            done
        }
        #[rustc_inherit_overflow_checks]
        fn nth(&mut self, n: usize) -> Option<(usize, I::Item)> {
            let x = self.iter.nth(n)?;
            let i = self.count + n;
            self.count = i + 1;
            Some((i, x))
        }
    }

    impl<I: ExactSizeIterator + DoubleEndedIterator> DoubleEndedIterator for Enumerate<I> {
        #[inline]
        fn next_back(&mut self) -> Option<(usize, I::Item)> {
            let x = self.iter.next_back()?;
            Some((self.count + self.iter.len(), x))
        }
        fn advance_back_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            self.iter.advance_back_by(n)
        }
        fn nth_back(&mut self, n: usize) -> Option<(usize, I::Item)> {
            let x = self.iter.nth_back(n)?;
            Some((self.count + self.iter.len(), x))
        }
    }

    impl<I: ExactSizeIterator> ExactSizeIterator for Enumerate<I> {
        forward_len! {}
    }

    impl<I: FusedIterator> FusedIterator for Enumerate<I> {}

    /// Whether the iterators of a type give `None` for good once they have ended.
    trait IsFused {
        const IS_FUSED: bool;
    }
    impl<I> IsFused for I {
        default const IS_FUSED: bool = false;
    }
    impl<I: FusedIterator> IsFused for I {
        const IS_FUSED: bool = true;
    }

    #[derive(Clone, Debug)]
    pub struct Fuse<I> {
        iter: Option<I>,
    }

    impl<I> Fuse<I> {
        pub(crate) const fn new(iter: I) -> Self {
            Fuse { iter: Some(iter) }
        }
        #[inline]
        fn pull<T>(&mut self, f: impl FnOnce(&mut I) -> Option<T>) -> Option<T> {
            if I::IS_FUSED { f(self.iter.as_mut()?) } else { pull(&mut self.iter, f) }
        }
    }

    impl<I: Iterator> Iterator for Fuse<I> {
        type Item = I::Item;
        #[inline]
        fn next(&mut self) -> Option<I::Item> {
            self.pull(|i| i.next())
        }
        fn size_hint(&self) -> Hint {
            hint(&self.iter)
        }
        fn count(self) -> usize {
            self.iter.map_or(0, |i| i.count())
        }
        fn last(self) -> Option<I::Item> {
            self.iter?.last()
        }
        fn advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            let Some(iter) = &mut self.iter else {
                return remaining(n);
            };
            let done = iter.advance_by(n);
            if done.is_err() && !I::IS_FUSED {
                self.iter = None;
            }
            done
        }
        fn nth(&mut self, n: usize) -> Option<I::Item> {
            self.pull(|i| i.nth(n))
        }
        fn fold<A, F: FnMut(A, I::Item) -> A>(self, init: A, f: F) -> A {
            match self.iter {
                Some(iter) => iter.fold(init, f),
                None => init,
            }
        }
    }

    impl<I: DoubleEndedIterator> DoubleEndedIterator for Fuse<I> {
        #[inline]
        fn next_back(&mut self) -> Option<I::Item> {
            self.pull(|i| i.next_back())
        }
        fn nth_back(&mut self, n: usize) -> Option<I::Item> {
            self.pull(|i| i.nth_back(n))
        }
        fn rfold<A, F: FnMut(A, I::Item) -> A>(self, init: A, f: F) -> A {
            match self.iter {
                Some(iter) => iter.rfold(init, f),
                None => init,
            }
        }
    }

    impl<I: ExactSizeIterator> ExactSizeIterator for Fuse<I> {
        fn len(&self) -> usize {
            self.iter.as_ref().map_or(0, |i| i.len())
        }
        fn is_empty(&self) -> bool {
            self.iter.as_ref().is_none_or(|i| i.is_empty())
        }
    }

    impl<I: Iterator> FusedIterator for Fuse<I> {}

    #[derive(Clone, Debug)]
    pub struct Chain<A, B> {
        a: Option<A>,
        b: Option<B>,
    }

    impl<A, B> Chain<A, B> {
        pub(crate) const fn new(a: A, b: B) -> Self {
            Chain { a: Some(a), b: Some(b) }
        }
    }

    pub fn chain<A, B>(a: A, b: B) -> Chain<A::IntoIter, B::IntoIter>
    where
        A: IntoIterator,
        B: IntoIterator<Item = A::Item>,
    {
        Chain::new(a.into_iter(), b.into_iter())
    }

    impl<A: Default, B: Default> Default for Chain<A, B> {
        fn default() -> Self {
            Chain::new(Default::default(), Default::default())
        }
    }

    impl<A: Iterator, B: Iterator<Item = A::Item>> Iterator for Chain<A, B> {
        type Item = A::Item;
        #[inline]
        fn next(&mut self) -> Option<A::Item> {
            match pull(&mut self.a, |a| a.next()) {
                None => self.b.as_mut()?.next(),
                x => x,
            }
        }
        fn size_hint(&self) -> Hint {
            add(hint(&self.a), hint(&self.b))
        }
        #[rustc_inherit_overflow_checks]
        fn count(self) -> usize {
            self.a.map_or(0, |a| a.count()) + self.b.map_or(0, |b| b.count())
        }
        fn last(self) -> Option<A::Item> {
            let first = self.a.and_then(|a| a.last());
            self.b.and_then(|b| b.last()).or(first)
        }
        fn advance_by(&mut self, mut n: usize) -> Result<(), NonZero<usize>> {
            if let Some(a) = &mut self.a {
                let Err(left) = a.advance_by(n) else {
                    return Ok(());
                };
                self.a = None;
                n = left.get();
            }
            match &mut self.b {
                Some(b) => b.advance_by(n),
                None => remaining(n),
            }
        }
        fn fold<T, F: FnMut(T, A::Item) -> T>(self, mut acc: T, mut f: F) -> T {
            if let Some(a) = self.a {
                acc = a.fold(acc, &mut f);
            }
            if let Some(b) = self.b {
                acc = b.fold(acc, f);
            }
            acc
        }
    }

    impl<A: DoubleEndedIterator, B: DoubleEndedIterator<Item = A::Item>> DoubleEndedIterator
        for Chain<A, B>
    {
        #[inline]
        fn next_back(&mut self) -> Option<A::Item> {
            match pull(&mut self.b, |b| b.next_back()) {
                None => self.a.as_mut()?.next_back(),
                x => x,
            }
        }
        fn advance_back_by(&mut self, mut n: usize) -> Result<(), NonZero<usize>> {
            if let Some(b) = &mut self.b {
                let Err(left) = b.advance_back_by(n) else {
                    return Ok(());
                };
                self.b = None;
                n = left.get();
            }
            match &mut self.a {
                Some(a) => a.advance_back_by(n),
                None => remaining(n),
            }
        }
        fn rfold<T, F: FnMut(T, A::Item) -> T>(self, mut acc: T, mut f: F) -> T {
            if let Some(b) = self.b {
                acc = b.rfold(acc, &mut f);
            }
            if let Some(a) = self.a {
                acc = a.rfold(acc, f);
            }
            acc
        }
    }

    impl<A: FusedIterator, B: FusedIterator<Item = A::Item>> FusedIterator for Chain<A, B> {}

    #[derive(Clone, Debug)]
    pub struct Cycle<I> {
        orig: I,
        iter: I,
    }

    impl<I: Clone> Cycle<I> {
        pub(crate) fn new(iter: I) -> Self {
            Cycle { orig: iter.clone(), iter }
        }
    }

    impl<I: Clone + Iterator> Iterator for Cycle<I> {
        type Item = I::Item;
        #[inline]
        fn next(&mut self) -> Option<I::Item> {
            match self.iter.next() {
                None => {
                    self.iter = self.orig.clone();
                    self.iter.next()
                }
                x => x,
            }
        }
        fn size_hint(&self) -> Hint {
            match self.orig.size_hint() {
                (0, Some(0)) => (0, Some(0)),
                (0, _) => (0, None),
                _ => (usize::MAX, None),
            }
        }
        fn advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            let Err(mut left) = self.iter.advance_by(n) else {
                return Ok(());
            };
            loop {
                self.iter = self.orig.clone();
                match self.iter.advance_by(left.get()) {
                    Ok(()) => return Ok(()),
                    // There are no items.
                    Err(same) if same == left => return Err(same),
                    Err(fewer) => left = fewer,
                }
            }
        }
    }

    impl<I: Clone + Iterator> FusedIterator for Cycle<I> {}

    #[derive(Clone, Debug)]
    pub struct Peekable<I: Iterator> {
        iter: I,
        /// The item, or the end, that is returned next.
        peeked: Option<Option<I::Item>>,
    }

    impl<I: Iterator> Peekable<I> {
        pub(crate) const fn new(iter: I) -> Self {
            Peekable { iter, peeked: None }
        }
        pub fn peek(&mut self) -> Option<&I::Item> {
            self.peek_mut().map(|x| &*x)
        }
        pub fn peek_mut(&mut self) -> Option<&mut I::Item> {
            let iter = &mut self.iter;
            self.peeked.get_or_insert_with(|| iter.next()).as_mut()
        }
        pub fn next_if(&mut self, f: impl FnOnce(&I::Item) -> bool) -> Option<I::Item> {
            self.next_if_map(|x| if f(&x) { Ok(x) } else { Err(x) })
        }
        pub fn next_if_eq<T: ?Sized>(&mut self, expected: &T) -> Option<I::Item>
        where
            I::Item: PartialEq<T>,
        {
            self.next_if(|x| x == expected)
        }
        pub fn next_if_map<R>(
            &mut self,
            f: impl FnOnce(I::Item) -> Result<R, I::Item>,
        ) -> Option<R> {
            let back = match self.next().map(f) {
                Some(Ok(y)) => return Some(y),
                Some(Err(x)) => Some(x),
                None => None,
            };
            self.peeked = Some(back);
            None
        }
        pub fn next_if_map_mut<R>(
            &mut self,
            f: impl FnOnce(&mut I::Item) -> Option<R>,
        ) -> Option<R> {
            self.next_if_map(|mut x| f(&mut x).ok_or(x))
        }
    }

    impl<I: Iterator> Iterator for Peekable<I> {
        type Item = I::Item;
        #[inline]
        fn next(&mut self) -> Option<I::Item> {
            match self.peeked.take() {
                Some(x) => x,
                None => self.iter.next(),
            }
        }
        fn size_hint(&self) -> Hint {
            match &self.peeked {
                Some(None) => (0, Some(0)),
                Some(Some(_)) => add((1, Some(1)), self.iter.size_hint()),
                None => self.iter.size_hint(),
            }
        }
        #[rustc_inherit_overflow_checks]
        fn count(self) -> usize {
            match self.peeked {
                Some(None) => 0,
                Some(Some(_)) => 1 + self.iter.count(),
                None => self.iter.count(),
            }
        }
        fn last(self) -> Option<I::Item> {
            match self.peeked {
                Some(None) => None,
                Some(peeked) => self.iter.last().or(peeked),
                None => self.iter.last(),
            }
        }
        fn nth(&mut self, n: usize) -> Option<I::Item> {
            match self.peeked.take() {
                Some(None) => None,
                Some(x) if n == 0 => x,
                Some(_) => self.iter.nth(n - 1),
                None => self.iter.nth(n),
            }
        }
    }

    impl<I: DoubleEndedIterator> DoubleEndedIterator for Peekable<I> {
        fn next_back(&mut self) -> Option<I::Item> {
            match &mut self.peeked {
                Some(None) => None,
                Some(peeked) => self.iter.next_back().or_else(|| peeked.take()),
                None => self.iter.next_back(),
            }
        }
    }

    impl<I: ExactSizeIterator> ExactSizeIterator for Peekable<I> {}

    impl<I: FusedIterator> FusedIterator for Peekable<I> {}

    #[derive(Clone, Debug)]
    pub struct Skip<I> {
        iter: I,
        n: usize,
    }

    impl<I> Skip<I> {
        pub(crate) const fn new(iter: I, n: usize) -> Self {
            Skip { iter, n }
        }
    }

    impl<I: Iterator> Skip<I> {
        /// Skips the first items. `None` if there are fewer.
        fn start(&mut self) -> Option<()> {
            match mem::take(&mut self.n) {
                0 => Some(()),
                n => self.iter.nth(n - 1).map(drop),
            }
        }
    }

    impl<I: Iterator> Iterator for Skip<I> {
        type Item = I::Item;
        #[inline]
        fn next(&mut self) -> Option<I::Item> {
            match mem::take(&mut self.n) {
                0 => self.iter.next(),
                n => self.iter.nth(n),
            }
        }
        fn size_hint(&self) -> Hint {
            let (lower, upper) = self.iter.size_hint();
            (lower.saturating_sub(self.n), upper.map(|n| n.saturating_sub(self.n)))
        }
        fn count(mut self) -> usize {
            self.start().map_or(0, |()| self.iter.count())
        }
        fn last(mut self) -> Option<I::Item> {
            self.start()?;
            self.iter.last()
        }
        fn advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            if self.n > 0 {
                if let Err(left) = self.iter.advance_by(self.n) {
                    self.n = left.get();
                    return remaining(n);
                }
                self.n = 0;
            }
            self.iter.advance_by(n)
        }
        fn nth(&mut self, n: usize) -> Option<I::Item> {
            match self.n.checked_add(n) {
                Some(n) => {
                    self.n = 0;
                    self.iter.nth(n)
                }
                None => {
                    self.start()?;
                    self.iter.nth(n)
                }
            }
        }
        fn fold<A, F: FnMut(A, I::Item) -> A>(mut self, init: A, f: F) -> A {
            match self.start() {
                Some(()) => self.iter.fold(init, f),
                None => init,
            }
        }
    }

    impl<I: DoubleEndedIterator + ExactSizeIterator> DoubleEndedIterator for Skip<I> {
        fn next_back(&mut self) -> Option<I::Item> {
            if self.len() > 0 { self.iter.next_back() } else { None }
        }
        fn advance_back_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            let there = n.min(self.len());
            let done = self.iter.advance_back_by(there);
            assert!(done.is_ok(), "ExactSizeIterator contract violation");
            remaining(n - there)
        }
        fn nth_back(&mut self, n: usize) -> Option<I::Item> {
            let len = self.len();
            if n < len {
                return self.iter.nth_back(n);
            }
            if len > 0 {
                self.iter.nth_back(len - 1);
            }
            None
        }
    }

    impl<I: ExactSizeIterator> ExactSizeIterator for Skip<I> {}

    impl<I: FusedIterator> FusedIterator for Skip<I> {}

    #[derive(Clone, Debug)]
    pub struct Take<I> {
        iter: I,
        n: usize,
    }

    impl<I> Take<I> {
        pub(crate) const fn new(iter: I, n: usize) -> Self {
            Take { iter, n }
        }
    }

    impl<I: Iterator> Iterator for Take<I> {
        type Item = I::Item;
        #[inline]
        fn next(&mut self) -> Option<I::Item> {
            if self.n == 0 {
                return None;
            }
            self.n -= 1;
            self.iter.next()
        }
        fn size_hint(&self) -> Hint {
            if self.n == 0 {
                return (0, Some(0));
            }
            let (lower, upper) = self.iter.size_hint();
            (lower.min(self.n), Some(upper.map_or(self.n, |n| n.min(self.n))))
        }
        fn count(mut self) -> usize {
            match self.n {
                0 => 0,
                n => self.iter.advance_by(n).map_or_else(|left| n - left.get(), |()| n),
            }
        }
        fn advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            let wanted = n.min(self.n);
            let left = self.iter.advance_by(wanted).map_or_else(|left| left.get(), |()| 0);
            self.n -= wanted - left;
            remaining(n - (wanted - left))
        }
        fn nth(&mut self, n: usize) -> Option<I::Item> {
            if n < self.n {
                self.n -= n + 1;
                return self.iter.nth(n);
            }
            if self.n > 0 {
                self.iter.nth(self.n - 1);
                self.n = 0;
            }
            None
        }
    }

    impl<I: DoubleEndedIterator + ExactSizeIterator> DoubleEndedIterator for Take<I> {
        fn next_back(&mut self) -> Option<I::Item> {
            if self.n == 0 {
                return None;
            }
            let extra = self.iter.len().saturating_sub(self.n);
            self.n -= 1;
            self.iter.nth_back(extra)
        }
        fn advance_back_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            let extra = self.iter.len().saturating_sub(self.n);
            let wanted = extra.saturating_add(n);
            let left = self.iter.advance_back_by(wanted).map_or_else(|left| left.get(), |()| 0);
            let done = wanted - left - extra;
            self.n -= done;
            remaining(n - done)
        }
        fn nth_back(&mut self, n: usize) -> Option<I::Item> {
            let len = self.iter.len();
            if n < self.n {
                let i = len.saturating_sub(self.n) + n;
                self.n -= n + 1;
                return self.iter.nth_back(i);
            }
            if len > 0 {
                self.iter.nth_back(len - 1);
            }
            None
        }
    }

    impl<T: Clone> DoubleEndedIterator for Take<Repeat<T>> {
        fn next_back(&mut self) -> Option<T> {
            self.next()
        }
        fn advance_back_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            self.advance_by(n)
        }
    }

    impl<I: ExactSizeIterator> ExactSizeIterator for Take<I> {}

    impl<T: Clone> ExactSizeIterator for Take<Repeat<T>> {
        fn len(&self) -> usize {
            self.n
        }
    }

    impl<T, F: FnMut() -> T> ExactSizeIterator for Take<RepeatWith<F>> {
        fn len(&self) -> usize {
            self.n
        }
    }

    impl<I: FusedIterator> FusedIterator for Take<I> {}

    #[derive(Clone, Debug)]
    pub struct StepBy<I> {
        iter: I,
        step_minus_one: usize,
        /// Whether the first item is still to be returned.
        first_take: bool,
    }

    impl<I> StepBy<I> {
        pub(crate) fn new(iter: I, step: usize) -> Self {
            assert!(step != 0);
            StepBy { iter, step_minus_one: step - 1, first_take: true }
        }
        /// The number of items that the inner iterator goes on for.
        fn skipped(&self) -> usize {
            if self.first_take { 0 } else { self.step_minus_one }
        }
    }

    impl<I: ExactSizeIterator> StepBy<I> {
        /// The number of items after the last one that is returned.
        fn after_last(&self) -> usize {
            let step = self.step_minus_one + 1;
            let rest = self.iter.len() % step;
            match self.first_take {
                true if rest == 0 => step - 1,
                true => rest - 1,
                false => rest,
            }
        }
    }

    impl<I: Iterator> Iterator for StepBy<I> {
        type Item = I::Item;
        #[inline]
        fn next(&mut self) -> Option<I::Item> {
            let n = self.skipped();
            self.first_take = false;
            self.iter.nth(n)
        }
        fn size_hint(&self) -> Hint {
            let step = self.step_minus_one + 1;
            let steps = |n: usize| match self.first_take {
                true if n == 0 => 0,
                true => 1 + (n - 1) / step,
                false => n / step,
            };
            let (lower, upper) = self.iter.size_hint();
            (steps(lower), upper.map(steps))
        }
        fn nth(&mut self, n: usize) -> Option<I::Item> {
            let mut skip = n as u128 * (self.step_minus_one as u128 + 1) + self.skipped() as u128;
            self.first_take = false;
            while skip > usize::MAX as u128 {
                self.iter.nth(usize::MAX)?;
                skip -= usize::MAX as u128 + 1;
            }
            self.iter.nth(skip as usize)
        }
    }

    impl<I: DoubleEndedIterator + ExactSizeIterator> DoubleEndedIterator for StepBy<I> {
        fn next_back(&mut self) -> Option<I::Item> {
            self.iter.nth_back(self.after_last())
        }
        fn nth_back(&mut self, n: usize) -> Option<I::Item> {
            let skip = n.saturating_mul(self.step_minus_one + 1).saturating_add(self.after_last());
            self.iter.nth_back(skip)
        }
    }

    impl<I: ExactSizeIterator> ExactSizeIterator for StepBy<I> {}

    #[derive(Clone)]
    pub struct Zip<A, B> {
        a: A,
        b: B,
    }

    impl<A, B> Zip<A, B> {
        pub(crate) fn new(a: A, b: B) -> Self {
            Zip { a, b }
        }
    }

    pub fn zip<A: IntoIterator, B: IntoIterator>(a: A, b: B) -> Zip<A::IntoIter, B::IntoIter> {
        Zip::new(a.into_iter(), b.into_iter())
    }

    impl<A: fmt::Debug, B: fmt::Debug> fmt::Debug for Zip<A, B> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Zip").field("a", &self.a).field("b", &self.b).finish()
        }
    }

    impl<A: Iterator, B: Iterator> Iterator for Zip<A, B> {
        type Item = (A::Item, B::Item);
        #[inline]
        fn next(&mut self) -> Option<(A::Item, B::Item)> {
            let x = self.a.next()?;
            let y = self.b.next()?;
            Some((x, y))
        }
        fn size_hint(&self) -> Hint {
            let (a, b) = (self.a.size_hint(), self.b.size_hint());
            let upper = match (a.1, b.1) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            (a.0.min(b.0), upper)
        }
    }

    impl<A, B> DoubleEndedIterator for Zip<A, B>
    where
        A: DoubleEndedIterator + ExactSizeIterator,
        B: DoubleEndedIterator + ExactSizeIterator,
    {
        fn next_back(&mut self) -> Option<(A::Item, B::Item)> {
            let (a, b) = (self.a.len(), self.b.len());
            let _ = self.a.advance_back_by(a.saturating_sub(b));
            let _ = self.b.advance_back_by(b.saturating_sub(a));
            match (self.a.next_back(), self.b.next_back()) {
                (Some(x), Some(y)) => Some((x, y)),
                (None, None) => None,
                _ => unreachable!(),
            }
        }
    }

    impl<A: ExactSizeIterator, B: ExactSizeIterator> ExactSizeIterator for Zip<A, B> {}

    impl<A: FusedIterator, B: FusedIterator> FusedIterator for Zip<A, B> {}

    /// The items of an iterator and what comes between them.
    #[derive(Clone)]
    struct Gaps<I: Iterator> {
        started: bool,
        next_item: Option<I::Item>,
        iter: I,
    }

    impl<I: Iterator> Gaps<I> {
        fn new(iter: I) -> Self {
            Gaps { started: false, next_item: None, iter }
        }
        fn next(&mut self, separator: impl FnOnce() -> I::Item) -> Option<I::Item> {
            if let x @ Some(_) = self.next_item.take() {
                return x;
            }
            let x = self.iter.next()?;
            if mem::replace(&mut self.started, true) {
                self.next_item = Some(x);
                return Some(separator());
            }
            Some(x)
        }
        fn size_hint(&self) -> Hint {
            let gaps = |n: usize| {
                n.saturating_sub(!self.started as usize)
                    .saturating_add(self.next_item.is_some() as usize)
            };
            let (lower, upper) = self.iter.size_hint();
            (gaps(lower).saturating_add(lower), upper.and_then(|n| gaps(n).checked_add(n)))
        }
    }

    #[derive(Clone)]
    #[unstable(feature = "iter_intersperse")]
    pub struct Intersperse<I: Iterator<Item: Clone>> {
        separator: I::Item,
        gaps: Gaps<I>,
    }

    impl<I: Iterator<Item: Clone>> Intersperse<I> {
        pub(crate) const fn new(iter: I, separator: I::Item) -> Self {
            Intersperse { separator, gaps: Gaps::new(iter) }
        }
    }

    impl<I: Iterator<Item: Clone>> Iterator for Intersperse<I> {
        type Item = I::Item;
        fn next(&mut self) -> Option<I::Item> {
            self.gaps.next(|| self.separator.clone())
        }
        fn size_hint(&self) -> Hint {
            self.gaps.size_hint()
        }
    }

    impl<I: Iterator<Item: Clone + fmt::Debug> + fmt::Debug> fmt::Debug for Intersperse<I> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Intersperse")
                .field("started", &self.gaps.started)
                .field("separator", &self.separator)
                .field("next_item", &self.gaps.next_item)
                .field("iter", &self.gaps.iter)
                .finish()
        }
    }

    #[unstable(feature = "iter_intersperse")]
    pub struct IntersperseWith<I: Iterator, G> {
        separator: G,
        gaps: Gaps<I>,
    }

    impl<I: Iterator<Item: Clone> + Clone, G: Clone> Clone for IntersperseWith<I, G> {
        fn clone(&self) -> Self {
            IntersperseWith { separator: self.separator.clone(), gaps: self.gaps.clone() }
        }
    }

    impl<I: Iterator, G> IntersperseWith<I, G> {
        pub(crate) const fn new(iter: I, separator: G) -> Self {
            IntersperseWith { separator, gaps: Gaps::new(iter) }
        }
    }

    impl<I: Iterator, G: FnMut() -> I::Item> Iterator for IntersperseWith<I, G> {
        type Item = I::Item;
        fn next(&mut self) -> Option<I::Item> {
            self.gaps.next(&mut self.separator)
        }
        fn size_hint(&self) -> Hint {
            self.gaps.size_hint()
        }
    }

    impl<I: Iterator<Item: fmt::Debug> + fmt::Debug, G: fmt::Debug> fmt::Debug
        for IntersperseWith<I, G>
    {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("IntersperseWith")
                .field("started", &self.gaps.started)
                .field("separator", &self.separator)
                .field("iter", &self.gaps.iter)
                .field("next_item", &self.gaps.next_item)
                .finish()
        }
    }

    /// The iterators that have at most one item.
    trait OneShot {}
    impl<T> OneShot for Empty<T> {}
    impl<T> OneShot for Once<T> {}
    impl<F> OneShot for OnceWith<F> {}
    impl<T> OneShot for array::IntoIter<T, 0> {}
    impl<T> OneShot for array::IntoIter<T, 1> {}
    impl<T> OneShot for option::IntoIter<T> {}
    impl<T> OneShot for option::Iter<'_, T> {}
    impl<T> OneShot for option::IterMut<'_, T> {}
    impl<T> OneShot for result::IntoIter<T> {}
    impl<T> OneShot for result::Iter<'_, T> {}
    impl<T> OneShot for result::IterMut<'_, T> {}
    impl<I: OneShot> OneShot for Cloned<I> {}
    impl<I: OneShot> OneShot for Copied<I> {}
    impl<I: OneShot, P> OneShot for Filter<I, P> {}
    impl<I: OneShot, F> OneShot for FilterMap<I, F> {}
    impl<I: OneShot, F> OneShot for Map<I, F> {}
    impl<I: OneShot> OneShot for &mut I {}

    trait IsOneShot {
        const IS_ONE_SHOT: bool;
    }
    impl<I> IsOneShot for I {
        default const IS_ONE_SHOT: bool = false;
    }
    impl<I: OneShot> IsOneShot for I {
        const IS_ONE_SHOT: bool = true;
    }

    /// The number of items of each value of a type.
    trait FixedLen {
        const LEN: Option<usize>;
    }
    impl<T> FixedLen for T {
        default const LEN: Option<usize> = None;
    }
    impl<T, const N: usize> FixedLen for [T; N] {
        const LEN: Option<usize> = Some(N);
    }
    impl<T, const N: usize> FixedLen for &[T; N] {
        const LEN: Option<usize> = Some(N);
    }
    impl<T, const N: usize> FixedLen for &mut [T; N] {
        const LEN: Option<usize> = Some(N);
    }

    #[derive(Clone, Debug)]
    struct FlattenCompat<I, U> {
        iter: Fuse<I>,
        frontiter: Option<U>,
        backiter: Option<U>,
    }

    impl<I, U> FlattenCompat<I, U> {
        fn new(iter: I) -> Self {
            FlattenCompat { iter: Fuse::new(iter), frontiter: None, backiter: None }
        }
    }

    /// An item from the end where `near` is.
    fn pull_flat<U, T>(
        near: &mut Option<U>,
        mut inner: impl FnMut() -> Option<U>,
        far: &mut Option<U>,
        mut item: impl FnMut(&mut U) -> Option<T>,
    ) -> Option<T> {
        loop {
            if let x @ Some(_) = pull(near, &mut item) {
                return x;
            }
            let Some(mut next) = inner() else {
                return pull(far, item);
            };
            if !U::IS_ONE_SHOT {
                *near = Some(next);
            } else if let x @ Some(_) = item(&mut next) {
                return x;
            }
        }
    }

    impl<I: Iterator<Item: IntoIterator<IntoIter = U, Item = U::Item>>, U: Iterator> Iterator
        for FlattenCompat<I, U>
    {
        type Item = U::Item;
        #[inline]
        fn next(&mut self) -> Option<U::Item> {
            let inner = || self.iter.next().map(|x| x.into_iter());
            pull_flat(&mut self.frontiter, inner, &mut self.backiter, |u| u.next())
        }
        fn size_hint(&self) -> Hint {
            let each = match <I::Item as FixedLen>::LEN {
                Some(n) => (n, Some(n)),
                None if U::IS_ONE_SHOT => (0, Some(1)),
                None => (0, None),
            };
            let (lower, upper) = self.iter.size_hint();
            let upper = match upper {
                Some(0) => Some(0),
                n => n.zip(each.1).and_then(|(n, each)| n.checked_mul(each)),
            };
            let ends = add(hint(&self.frontiter), hint(&self.backiter));
            add(ends, (lower.saturating_mul(each.0), upper))
        }
        fn fold<A, F: FnMut(A, U::Item) -> A>(self, mut acc: A, mut f: F) -> A {
            if let Some(u) = self.frontiter {
                acc = u.fold(acc, &mut f);
            }
            acc = self.iter.fold(acc, |acc, x| x.into_iter().fold(acc, &mut f));
            if let Some(u) = self.backiter {
                acc = u.fold(acc, f);
            }
            acc
        }
    }

    impl<I, U> DoubleEndedIterator for FlattenCompat<I, U>
    where
        I: DoubleEndedIterator<Item: IntoIterator<IntoIter = U, Item = U::Item>>,
        U: DoubleEndedIterator,
    {
        #[inline]
        fn next_back(&mut self) -> Option<U::Item> {
            let inner = || self.iter.next_back().map(|x| x.into_iter());
            pull_flat(&mut self.backiter, inner, &mut self.frontiter, |u| u.next_back())
        }
        fn rfold<A, F: FnMut(A, U::Item) -> A>(self, mut acc: A, mut f: F) -> A {
            if let Some(u) = self.backiter {
                acc = u.rfold(acc, &mut f);
            }
            acc = self.iter.rfold(acc, |acc, x| x.into_iter().rfold(acc, &mut f));
            if let Some(u) = self.frontiter {
                acc = u.rfold(acc, f);
            }
            acc
        }
    }

    pub struct FlatMap<I, U: IntoIterator, F> {
        inner: FlattenCompat<Map<I, F>, U::IntoIter>,
    }

    impl<I, U: IntoIterator, F> FlatMap<I, U, F> {
        pub(crate) fn new(iter: I, f: F) -> Self {
            FlatMap { inner: FlattenCompat::new(Map::new(iter, f)) }
        }
    }

    impl<I: Clone, U: Clone + IntoIterator<IntoIter: Clone>, F: Clone> Clone for FlatMap<I, U, F> {
        fn clone(&self) -> Self {
            FlatMap { inner: self.inner.clone() }
        }
    }

    impl<I: fmt::Debug, U: IntoIterator<IntoIter: fmt::Debug>, F> fmt::Debug for FlatMap<I, U, F> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("FlatMap").field("inner", &self.inner).finish()
        }
    }

    pub struct Flatten<I: Iterator<Item: IntoIterator>> {
        inner: FlattenCompat<I, <I::Item as IntoIterator>::IntoIter>,
    }

    impl<I: Iterator<Item: IntoIterator>> Flatten<I> {
        pub(crate) fn new(iter: I) -> Self {
            Flatten { inner: FlattenCompat::new(iter) }
        }
    }

    impl<I: Default + Iterator<Item: IntoIterator>> Default for Flatten<I> {
        fn default() -> Self {
            Flatten::new(Default::default())
        }
    }

    impl<I: Clone + Iterator<Item: IntoIterator<IntoIter: Clone>>> Clone for Flatten<I> {
        fn clone(&self) -> Self {
            Flatten { inner: self.inner.clone() }
        }
    }

    impl<I, U> fmt::Debug for Flatten<I>
    where
        I: fmt::Debug + Iterator<Item: IntoIterator<IntoIter = U, Item = U::Item>>,
        U: fmt::Debug + Iterator,
    {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Flatten").field("inner", &self.inner).finish()
        }
    }

    macro_rules! forward_to_inner {
        ([$($generics:tt)*] $name:ty, $item:ty; $($bounds:tt)*) => {
            impl<$($generics)*> Iterator for $name where I: Iterator $($bounds)* {
                type Item = $item;
                #[inline]
                fn next(&mut self) -> Option<$item> {
                    self.inner.next()
                }
                fn size_hint(&self) -> Hint {
                    self.inner.size_hint()
                }
                fn fold<A, G: FnMut(A, $item) -> A>(self, init: A, g: G) -> A {
                    self.inner.fold(init, g)
                }
            }
            impl<$($generics)*> FusedIterator for $name where I: Iterator $($bounds)* {}
        };
    }
    forward_to_inner! {
        [I, U: IntoIterator, F] FlatMap<I, U, F>, U::Item;
        , F: FnMut(I::Item) -> U
    }
    forward_to_inner! {
        [I, U: Iterator] Flatten<I>, U::Item;
        <Item: IntoIterator<IntoIter = U, Item = U::Item>>
    }

    impl<I, U, F> DoubleEndedIterator for FlatMap<I, U, F>
    where
        I: DoubleEndedIterator,
        U: IntoIterator<IntoIter: DoubleEndedIterator>,
        F: FnMut(I::Item) -> U,
    {
        #[inline]
        fn next_back(&mut self) -> Option<U::Item> {
            self.inner.next_back()
        }
        fn rfold<A, G: FnMut(A, U::Item) -> A>(self, init: A, g: G) -> A {
            self.inner.rfold(init, g)
        }
    }

    impl<I, U> DoubleEndedIterator for Flatten<I>
    where
        I: DoubleEndedIterator<Item: IntoIterator<IntoIter = U, Item = U::Item>>,
        U: DoubleEndedIterator,
    {
        #[inline]
        fn next_back(&mut self) -> Option<U::Item> {
            self.inner.next_back()
        }
        fn rfold<A, G: FnMut(A, U::Item) -> A>(self, init: A, g: G) -> A {
            self.inner.rfold(init, g)
        }
    }

    #[derive(Clone)]
    #[unstable(feature = "iter_map_windows")]
    pub struct MapWindows<I: Iterator, F, const N: usize> {
        f: F,
        iter: I,
        window: Option<[I::Item; N]>,
    }

    impl<I: Iterator, F, const N: usize> MapWindows<I, F, N> {
        pub(crate) const fn new(iter: I, f: F) -> Self {
            assert!(N != 0, "array in `Iterator::map_windows` must contain more than 0 elements");
            MapWindows { f, iter, window: None }
        }
    }

    impl<I: Iterator, F: FnMut(&[I::Item; N]) -> R, R, const N: usize> Iterator
        for MapWindows<I, F, N>
    {
        type Item = R;
        fn next(&mut self) -> Option<R> {
            match &mut self.window {
                None => self.window = self.iter.next_chunk().ok(),
                Some(window) => match self.iter.next() {
                    Some(x) => {
                        window.rotate_left(1);
                        window[N - 1] = x;
                    }
                    None => self.window = None,
                },
            }
            self.window.as_ref().map(&mut self.f)
        }
        fn size_hint(&self) -> Hint {
            let more = if self.window.is_some() { 0 } else { N - 1 };
            let (lower, upper) = self.iter.size_hint();
            (lower.saturating_sub(more), upper.map(|n| n.saturating_sub(more)))
        }
    }

    impl<I: ExactSizeIterator, F: FnMut(&[I::Item; N]) -> R, R, const N: usize> ExactSizeIterator
        for MapWindows<I, F, N>
    {
    }

    impl<I: FusedIterator, F: FnMut(&[I::Item; N]) -> R, R, const N: usize> FusedIterator
        for MapWindows<I, F, N>
    {
    }

    impl<I: Iterator + fmt::Debug, F, const N: usize> fmt::Debug for MapWindows<I, F, N> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("MapWindows").field("iter", &self.iter).finish()
        }
    }

    #[derive(Clone, Debug)]
    #[unstable(feature = "iter_array_chunks")]
    pub struct ArrayChunks<I: Iterator, const N: usize> {
        iter: I,
        remainder: Option<array::IntoIter<I::Item, N>>,
    }

    impl<I: Iterator, const N: usize> ArrayChunks<I, N> {
        #[track_caller]
        pub(crate) const fn new(iter: I) -> Self {
            assert!(N != 0, "chunk size must be non-zero");
            ArrayChunks { iter, remainder: None }
        }
        #[unstable(feature = "iter_array_chunks")]
        pub fn into_remainder(mut self) -> array::IntoIter<I::Item, N> {
            while self.remainder.is_none() {
                self.next();
            }
            self.remainder.unwrap_or_default()
        }
    }

    impl<I: Iterator, const N: usize> Iterator for ArrayChunks<I, N> {
        type Item = [I::Item; N];
        fn next(&mut self) -> Option<[I::Item; N]> {
            match self.iter.next_chunk() {
                Ok(chunk) => Some(chunk),
                Err(rest) => {
                    self.remainder.get_or_insert(rest);
                    None
                }
            }
        }
        fn size_hint(&self) -> Hint {
            let (lower, upper) = self.iter.size_hint();
            (lower / N, upper.map(|n| n / N))
        }
        fn count(self) -> usize {
            self.iter.count() / N
        }
    }

    impl<I: DoubleEndedIterator + ExactSizeIterator, const N: usize> DoubleEndedIterator
        for ArrayChunks<I, N>
    {
        fn next_back(&mut self) -> Option<[I::Item; N]> {
            if self.remainder.is_none() {
                let rest = self.iter.len() % N;
                self.remainder = array::fill_back(&mut self.iter, rest).err();
            }
            array::fill_back(&mut self.iter, N).ok()
        }
    }

    impl<I: ExactSizeIterator, const N: usize> ExactSizeIterator for ArrayChunks<I, N> {
        fn len(&self) -> usize {
            self.iter.len() / N
        }
        fn is_empty(&self) -> bool {
            self.iter.len() < N
        }
    }

    impl<I: FusedIterator, const N: usize> FusedIterator for ArrayChunks<I, N> {}

    macro_rules! in_place {
        ($($name:ident<I $(, $p:ident)*> $(($($b:ident)*))? $(where $f:ident: $bound:path)?;)*) => { $(
            unsafe impl<I: InPlace $(, $p)* $($(, $b)*)?> InPlace for $name<I $(, $p)*>
            $(where $f: $bound)?
            {
                type Element = I::Element;
                #[inline]
                fn source(&mut self) -> &mut crate::vec::IntoIter<I::Element> {
                    self.iter.source()
                }
            }
        )* };
    }
    in_place! {
        Map<I, F> (B) where F: FnMut(I::Item) -> B;
        Filter<I, F> where F: FnMut(&I::Item) -> bool;
        FilterMap<I, F> (B) where F: FnMut(I::Item) -> Option<B>;
        MapWhile<I, F> (B) where F: FnMut(I::Item) -> Option<B>;
        Inspect<I, F> where F: FnMut(&I::Item);
        TakeWhile<I, F> where F: FnMut(&I::Item) -> bool;
        SkipWhile<I, F> where F: FnMut(&I::Item) -> bool;
        Scan<I, St, F> (B) where F: FnMut(&mut St, I::Item) -> Option<B>;
        Enumerate<I>;
        Skip<I>;
        Take<I>;
    }
}

/// Iterators that are not made from others.
mod __iter_sources {
    use crate::fmt;
    use crate::iter::{
        DoubleEndedIterator, ExactSizeIterator, FusedIterator, IntoIterator, Iterator, remaining,
    };
    use crate::marker::PhantomData;
    use crate::num::NonZero;
    use crate::option;

    pub struct Empty<T>(PhantomData<fn() -> T>);

    pub const fn empty<T>() -> Empty<T> {
        Empty(PhantomData)
    }

    impl<T> fmt::Debug for Empty<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Empty").finish()
        }
    }

    impl<T> Clone for Empty<T> {
        fn clone(&self) -> Self {
            empty()
        }
    }

    const impl<T> Default for Empty<T> {
        fn default() -> Self {
            empty()
        }
    }

    impl<T> Iterator for Empty<T> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            None
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            (0, Some(0))
        }
    }

    impl<T> DoubleEndedIterator for Empty<T> {
        fn next_back(&mut self) -> Option<T> {
            None
        }
    }

    impl<T> ExactSizeIterator for Empty<T> {}

    impl<T> FusedIterator for Empty<T> {}

    #[derive(Clone, Debug)]
    pub struct Once<T> {
        inner: option::IntoIter<T>,
    }

    pub fn once<T>(value: T) -> Once<T> {
        Once { inner: Some(value).into_iter() }
    }

    impl<T> Iterator for Once<T> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            self.inner.next()
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.inner.size_hint()
        }
    }

    impl<T> DoubleEndedIterator for Once<T> {
        fn next_back(&mut self) -> Option<T> {
            self.inner.next()
        }
    }

    impl<T> ExactSizeIterator for Once<T> {}

    impl<T> FusedIterator for Once<T> {}

    #[derive(Clone)]
    pub struct OnceWith<F> {
        make: Option<F>,
    }

    pub fn once_with<A, F: FnOnce() -> A>(make: F) -> OnceWith<F> {
        OnceWith { make: Some(make) }
    }

    impl<F> fmt::Debug for OnceWith<F> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(match self.make {
                Some(_) => "OnceWith(Some(_))",
                None => "OnceWith(None)",
            })
        }
    }

    impl<A, F: FnOnce() -> A> Iterator for OnceWith<F> {
        type Item = A;
        fn next(&mut self) -> Option<A> {
            self.make.take().map(|f| f())
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            let n = self.make.is_some() as usize;
            (n, Some(n))
        }
    }

    impl<A, F: FnOnce() -> A> DoubleEndedIterator for OnceWith<F> {
        fn next_back(&mut self) -> Option<A> {
            self.next()
        }
    }

    impl<A, F: FnOnce() -> A> ExactSizeIterator for OnceWith<F> {}

    impl<A, F: FnOnce() -> A> FusedIterator for OnceWith<F> {}

    #[derive(Clone, Debug)]
    pub struct Repeat<A> {
        element: A,
    }

    pub fn repeat<T: Clone>(elt: T) -> Repeat<T> {
        Repeat { element: elt }
    }

    impl<A: Clone> Iterator for Repeat<A> {
        type Item = A;
        #[inline]
        fn next(&mut self) -> Option<A> {
            Some(self.element.clone())
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            (usize::MAX, None)
        }
        fn advance_by(&mut self, _: usize) -> Result<(), NonZero<usize>> {
            Ok(())
        }
        #[track_caller]
        fn last(self) -> Option<A> {
            panic!("iterator is infinite")
        }
        #[track_caller]
        fn count(self) -> usize {
            panic!("iterator is infinite")
        }
    }

    impl<A: Clone> DoubleEndedIterator for Repeat<A> {
        #[inline]
        fn next_back(&mut self) -> Option<A> {
            Some(self.element.clone())
        }
        fn advance_back_by(&mut self, _: usize) -> Result<(), NonZero<usize>> {
            Ok(())
        }
    }

    impl<A: Clone> FusedIterator for Repeat<A> {}

    #[derive(Clone)]
    pub struct RepeatN<A> {
        /// The element until it is returned for the last time, and how often it is returned.
        inner: Option<(NonZero<usize>, A)>,
    }

    pub fn repeat_n<T: Clone>(element: T, count: usize) -> RepeatN<T> {
        RepeatN { inner: NonZero::new(count).map(|n| (n, element)) }
    }

    impl<A> RepeatN<A> {
        fn left(&self) -> usize {
            self.inner.as_ref().map_or(0, |(n, _)| n.get())
        }
    }

    impl<A: fmt::Debug> fmt::Debug for RepeatN<A> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("RepeatN")
                .field("count", &self.left())
                .field("element", &self.inner.as_ref().map(|(_, x)| x))
                .finish()
        }
    }

    impl<A> Default for RepeatN<A> {
        fn default() -> Self {
            RepeatN { inner: None }
        }
    }

    impl<A: Clone> Iterator for RepeatN<A> {
        type Item = A;
        fn next(&mut self) -> Option<A> {
            let (n, x) = self.inner.as_mut()?;
            match NonZero::new(n.get() - 1) {
                Some(fewer) => {
                    *n = fewer;
                    Some(x.clone())
                }
                None => self.inner.take().map(|(_, x)| x),
            }
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            let n = self.left();
            (n, Some(n))
        }
        fn count(self) -> usize {
            self.left()
        }
        fn last(self) -> Option<A> {
            self.inner.map(|(_, x)| x)
        }
        fn advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            let there = self.left();
            match &mut self.inner {
                Some((left, _)) if n < there => *left = NonZero::new(there - n).unwrap(),
                inner => *inner = None,
            }
            remaining(n.saturating_sub(there))
        }
    }

    impl<A: Clone> DoubleEndedIterator for RepeatN<A> {
        fn next_back(&mut self) -> Option<A> {
            self.next()
        }
        fn advance_back_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            self.advance_by(n)
        }
    }

    impl<A: Clone> ExactSizeIterator for RepeatN<A> {}

    impl<A: Clone> FusedIterator for RepeatN<A> {}

    #[derive(Copy, Clone)]
    pub struct RepeatWith<F> {
        repeater: F,
    }

    pub fn repeat_with<A, F: FnMut() -> A>(repeater: F) -> RepeatWith<F> {
        RepeatWith { repeater }
    }

    impl<F> fmt::Debug for RepeatWith<F> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("RepeatWith").finish_non_exhaustive()
        }
    }

    impl<A, F: FnMut() -> A> Iterator for RepeatWith<F> {
        type Item = A;
        #[inline]
        fn next(&mut self) -> Option<A> {
            Some((self.repeater)())
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            (usize::MAX, None)
        }
    }

    impl<A, F: FnMut() -> A> FusedIterator for RepeatWith<F> {}

    #[derive(Clone)]
    pub struct FromFn<F>(F);

    /// The iterators that `gen` blocks give. Such a block is a coroutine that waits at each `yield`
    /// for a future, which hands the value out.
    pub mod __gen {
        use crate::future::Future;
        use crate::iter::{FusedIterator, Iterator};
        use crate::marker::PhantomData;
        use crate::pin::Pin;
        use crate::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

        /// Where a block gives values of the type `T`, and of no subtype.
        pub struct Out<T>(PhantomData<fn(T) -> T>);

        impl<T> Out<T> {
            pub fn new() -> Self {
                Out(PhantomData)
            }

            pub fn item(&self) -> PhantomData<T> {
                PhantomData
            }

            pub fn put(&self, value: T) -> Put<T> {
                Put(Some(value))
            }
        }

        /// Hands the value out, and is ready after that.
        pub struct Put<T>(Option<T>);

        impl<T> Future for Put<T> {
            type Output = ();

            fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
                // Only `Gen::next` polls it, whose waker has the address of the place for the value.
                let place = cx.waker().data().cast_mut().cast::<Option<T>>();
                match unsafe { self.get_unchecked_mut() }.0.take() {
                    Some(value) => {
                        unsafe { *place = Some(value) };
                        Poll::Pending
                    }
                    None => Poll::Ready(()),
                }
            }
        }

        pub struct Gen<T, F> {
            coroutine: F,
            is_done: bool,
            item: PhantomData<T>,
        }

        impl<T, F: Future<Output = ()>> Gen<T, F> {
            pub fn new(item: PhantomData<T>, coroutine: F) -> Self {
                Gen {
                    coroutine,
                    is_done: false,
                    item,
                }
            }
        }

        static NOTHING: RawWakerVTable = {
            const fn clone(_: *const ()) -> RawWaker {
                RawWaker::new(crate::ptr::null(), &NOTHING)
            }
            const fn nothing(_: *const ()) {}
            RawWakerVTable::new(clone, nothing, nothing, nothing)
        };

        impl<T, F: Future<Output = ()>> Iterator for Gen<T, F> {
            type Item = T;

            fn next(&mut self) -> Option<T> {
                if self.is_done {
                    return None;
                }
                let mut place = None::<T>;
                let waker = unsafe { Waker::new((&raw mut place).cast(), &NOTHING) };
                // It stays so if the block panics.
                self.is_done = true;
                // No borrow of what the coroutine owns lasts over a `yield`, so it needs no pin.
                let coroutine = unsafe { Pin::new_unchecked(&mut self.coroutine) };
                let state = coroutine.poll(&mut Context::from_waker(&waker));
                self.is_done = state.is_ready();
                place
            }
        }

        impl<T, F: Future<Output = ()>> FusedIterator for Gen<T, F> {}

        impl<T, F> Unpin for Gen<T, F> {}
    }

    pub fn from_fn<T, F: FnMut() -> Option<T>>(f: F) -> FromFn<F> {
        FromFn(f)
    }

    impl<F> fmt::Debug for FromFn<F> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("FromFn").finish()
        }
    }

    impl<T, F: FnMut() -> Option<T>> Iterator for FromFn<F> {
        type Item = T;
        #[inline]
        fn next(&mut self) -> Option<T> {
            (self.0)()
        }
    }

    #[derive(Clone)]
    pub struct Successors<T, F> {
        next: Option<T>,
        succ: F,
    }

    pub fn successors<T, F: FnMut(&T) -> Option<T>>(
        first: Option<T>,
        succ: F,
    ) -> Successors<T, F> {
        Successors { next: first, succ }
    }

    impl<T: fmt::Debug, F> fmt::Debug for Successors<T, F> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Successors").field("next", &self.next).finish()
        }
    }

    impl<T, F: FnMut(&T) -> Option<T>> Iterator for Successors<T, F> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            let x = self.next.take()?;
            self.next = (self.succ)(&x);
            Some(x)
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            if self.next.is_some() { (1, None) } else { (0, Some(0)) }
        }
    }

    impl<T, F: FnMut(&T) -> Option<T>> FusedIterator for Successors<T, F> {}
}

/// The iterators whose `size_hint` is exact, or has no upper bound if there are more elements
/// than `usize` can count.
mod __trusted_len {
    use crate::iter::*;
    use crate::ops::{Range, RangeFrom, RangeInclusive};
    use crate::{array, option, result, slice};

    macro_rules! ranges {
        ($($t:ty)*) => { $(
            unsafe impl TrustedLen for Range<$t> {}
            unsafe impl TrustedLen for RangeInclusive<$t> {}
            unsafe impl TrustedLen for RangeFrom<$t> {}
        )* };
    }

    ranges! { u8 u16 u32 u64 u128 usize i8 i16 i32 i64 i128 isize char }

    unsafe impl<I: TrustedLen + ?Sized> TrustedLen for &mut I {}
    unsafe impl<A: TrustedLen, B: TrustedLen<Item = A::Item>> TrustedLen for Chain<A, B> {}
    unsafe impl<'a, T: 'a + Clone, I: TrustedLen<Item = &'a T>> TrustedLen for Cloned<I> {}
    unsafe impl<'a, T: 'a + Copy, I: TrustedLen<Item = &'a T>> TrustedLen for Copied<I> {}
    unsafe impl<I: TrustedLen> TrustedLen for Enumerate<I> {}
    unsafe impl<I: TrustedLen> TrustedLen for Fuse<I> {}
    unsafe impl<B, I: TrustedLen, F: FnMut(I::Item) -> B> TrustedLen for Map<I, F> {}
    unsafe impl<I: TrustedLen> TrustedLen for Peekable<I> {}
    unsafe impl<I: TrustedLen + DoubleEndedIterator> TrustedLen for Rev<I> {}
    unsafe impl<I: TrustedLen> TrustedLen for Take<I> {}
    unsafe impl<A: TrustedLen, B: TrustedLen> TrustedLen for Zip<A, B> {}
    unsafe impl<T> TrustedLen for Empty<T> {}
    unsafe impl<T> TrustedLen for Once<T> {}
    unsafe impl<A, F: FnOnce() -> A> TrustedLen for OnceWith<F> {}
    unsafe impl<A: Clone> TrustedLen for Repeat<A> {}
    unsafe impl<A: Clone> TrustedLen for RepeatN<A> {}
    unsafe impl<A, F: FnMut() -> A> TrustedLen for RepeatWith<F> {}
    unsafe impl<T, const N: usize> TrustedLen for array::IntoIter<T, N> {}
    unsafe impl<T> TrustedLen for option::Iter<'_, T> {}
    unsafe impl<T> TrustedLen for option::IterMut<'_, T> {}
    unsafe impl<T> TrustedLen for option::IntoIter<T> {}
    unsafe impl<T> TrustedLen for result::Iter<'_, T> {}
    unsafe impl<T> TrustedLen for result::IterMut<'_, T> {}
    unsafe impl<T> TrustedLen for result::IntoIter<T> {}
    unsafe impl<T> TrustedLen for slice::Iter<'_, T> {}
    unsafe impl<T> TrustedLen for slice::IterMut<'_, T> {}
    unsafe impl<T> TrustedLen for slice::Windows<'_, T> {}
    unsafe impl<T> TrustedLen for slice::Chunks<'_, T> {}
    unsafe impl<T> TrustedLen for slice::ChunksMut<'_, T> {}
    unsafe impl<T> TrustedLen for slice::ChunksExact<'_, T> {}
    unsafe impl<T> TrustedLen for slice::ChunksExactMut<'_, T> {}
    unsafe impl<T> TrustedLen for slice::RChunks<'_, T> {}
    unsafe impl<T> TrustedLen for slice::RChunksMut<'_, T> {}
}
