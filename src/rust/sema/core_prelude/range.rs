// The range types of `core::ops` and `core::range`, the traits for their bounds, and iteration.

/// The bounds, the text, and `contains` of range types. A row has the bound at each end with its
/// field, and the operator between the ends.
macro_rules! __ranges {
    ($($name:ident: $lo:ident $(($start:ident))?, $op:literal, $hi:ident $(($end:ident))?;)*) => { $(
        impl<T> RangeBounds<T> for $name<T> {
            #[inline]
            fn start_bound(&self) -> Bound<&T> {
                $lo $((&self.$start))?
            }
            #[inline]
            fn end_bound(&self) -> Bound<&T> {
                $hi $((&self.$end))?
            }
        }

        impl<T> RangeBounds<T> for $name<&T> {
            #[inline]
            fn start_bound(&self) -> Bound<&T> {
                $lo $((self.$start))?
            }
            #[inline]
            fn end_bound(&self) -> Bound<&T> {
                $hi $((self.$end))?
            }
        }

        impl<T> IntoBounds<T> for $name<T> {
            #[inline]
            fn into_bounds(self) -> (Bound<T>, Bound<T>) {
                ($lo $((self.$start))?, $hi $((self.$end))?)
            }
        }

        impl<Idx: fmt::Debug> fmt::Debug for $name<Idx> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                $(self.$start.fmt(f)?;)?
                f.write_str($op)?;
                $(self.$end.fmt(f)?;)?
                Ok(())
            }
        }

        impl<Idx: PartialOrd<Idx>> $name<Idx> {
            #[inline]
            pub fn contains<U>(&self, item: &U) -> bool
            where
                Idx: PartialOrd<U>,
                U: ?Sized + PartialOrd<Idx>,
            {
                <Self as RangeBounds<Idx>>::contains(self, item)
            }
        }
    )* };
}

/// Implements `ExactSizeIterator` for the ranges whose length a `usize` holds on every target.
macro_rules! __sized_ranges {
    ($($name:ident: $($t:ty)*;)*) => { $($(
        impl crate::iter::ExactSizeIterator for $name<$t> {}
    )*)* };
}

mod __range {
    use self::Bound::{Excluded, Included, Unbounded};
    use crate::fmt;
    use crate::iter::{FusedIterator, Step, remaining};
    use crate::mem;
    use crate::num::NonZero;
    use crate::ops::Try;

    #[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
    pub enum Bound<T> {
        Included(T),
        Excluded(T),
        Unbounded,
    }

    impl<T> Bound<T> {
        #[inline]
        #[rustc_const_unstable(feature = "const_range")]
        pub const fn as_ref(&self) -> Bound<&T> {
            match self {
                Included(x) => Included(x),
                Excluded(x) => Excluded(x),
                Unbounded => Unbounded,
            }
        }

        #[inline]
        #[unstable(feature = "bound_as_ref")]
        pub const fn as_mut(&mut self) -> Bound<&mut T> {
            match self {
                Included(x) => Included(x),
                Excluded(x) => Excluded(x),
                Unbounded => Unbounded,
            }
        }

        #[inline]
        pub fn map<U, F: FnOnce(T) -> U>(self, f: F) -> Bound<U> {
            match self {
                Included(x) => Included(f(x)),
                Excluded(x) => Excluded(f(x)),
                Unbounded => Unbounded,
            }
        }
    }

    impl<T: Copy> Bound<&T> {
        #[unstable(feature = "bound_copied")]
        pub const fn copied(self) -> Bound<T> {
            match self {
                Included(x) => Included(*x),
                Excluded(x) => Excluded(*x),
                Unbounded => Unbounded,
            }
        }
    }

    impl<T: Clone> Bound<&T> {
        #[rustc_const_unstable(feature = "const_range")]
        pub const fn cloned(self) -> Bound<T> {
            self.map(T::clone)
        }
    }

    pub trait RangeBounds<T: ?Sized> {
        fn start_bound(&self) -> Bound<&T>;
        fn end_bound(&self) -> Bound<&T>;

        #[inline]
        fn contains<U>(&self, item: &U) -> bool
        where
            T: PartialOrd<U>,
            U: ?Sized + PartialOrd<T>,
        {
            (match self.start_bound() {
                Included(start) => start <= item,
                Excluded(start) => start < item,
                Unbounded => true,
            }) && (match self.end_bound() {
                Included(end) => item <= end,
                Excluded(end) => item < end,
                Unbounded => true,
            })
        }

        #[unstable(feature = "range_bounds_is_empty")]
        fn is_empty(&self) -> bool
        where
            T: PartialOrd,
        {
            !match (self.start_bound(), self.end_bound()) {
                (Unbounded, _) | (_, Unbounded) => true,
                (Included(start), Excluded(end))
                | (Excluded(start), Included(end))
                | (Excluded(start), Excluded(end)) => start < end,
                (Included(start), Included(end)) => start <= end,
            }
        }
    }

    #[unstable(feature = "range_into_bounds")]
    pub trait IntoBounds<T>: RangeBounds<T> {
        fn into_bounds(self) -> (Bound<T>, Bound<T>);

        fn intersect<R>(self, other: R) -> (Bound<T>, Bound<T>)
        where
            Self: Sized,
            T: Ord,
            R: Sized + IntoBounds<T>,
        {
            let (start, end) = self.into_bounds();
            let (other_start, other_end) = other.into_bounds();
            let start = match (start, other_start) {
                (Included(a), Included(b)) => Included(Ord::max(a, b)),
                (Excluded(a), Excluded(b)) => Excluded(Ord::max(a, b)),
                (x, Unbounded) | (Unbounded, x) => x,
                (Included(i), Excluded(e)) | (Excluded(e), Included(i)) => match i > e {
                    true => Included(i),
                    false => Excluded(e),
                },
            };
            let end = match (end, other_end) {
                (Included(a), Included(b)) => Included(Ord::min(a, b)),
                (Excluded(a), Excluded(b)) => Excluded(Ord::min(a, b)),
                (x, Unbounded) | (Unbounded, x) => x,
                (Included(i), Excluded(e)) | (Excluded(e), Included(i)) => match i < e {
                    true => Included(i),
                    false => Excluded(e),
                },
            };
            (start, end)
        }
    }

    /// The end that a `OneSidedRange` has.
    #[unstable(feature = "one_sided_range")]
    pub enum OneSidedRangeBound {
        StartInclusive,
        End,
        EndInclusive,
    }

    #[unstable(feature = "one_sided_range")]
    pub trait OneSidedRange<T>: RangeBounds<T> {
        fn bound(self) -> (OneSidedRangeBound, T);
    }

    #[derive(Clone, Copy, Default, Hash, PartialEq, Eq)]
    pub struct RangeFull;

    #[derive(Clone, Default, Hash, PartialEq, Eq)]
    pub struct Range<Idx> {
        pub start: Idx,
        pub end: Idx,
    }

    #[derive(Clone, Hash, PartialEq, Eq)]
    pub struct RangeFrom<Idx> {
        pub start: Idx,
    }

    #[derive(Clone, Copy, Hash, PartialEq, Eq)]
    pub struct RangeTo<Idx> {
        pub end: Idx,
    }

    #[derive(Clone, Hash, PartialEq, Eq)]
    pub struct RangeInclusive<Idx> {
        pub(crate) start: Idx,
        pub(crate) end: Idx,
        /// An iterator over the range has given the last value of the type.
        pub(crate) exhausted: bool,
    }

    #[derive(Clone, Copy, Hash, PartialEq, Eq)]
    pub struct RangeToInclusive<Idx> {
        pub end: Idx,
    }

    __ranges! {
        Range: Included(start), "..", Excluded(end);
        RangeFrom: Included(start), "..", Unbounded;
        RangeTo: Unbounded, "..", Excluded(end);
        RangeToInclusive: Unbounded, "..=", Included(end);
    }

    impl fmt::Debug for RangeFull {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("..")
        }
    }

    const impl<T: ?Sized> RangeBounds<T> for RangeFull {
        fn start_bound(&self) -> Bound<&T> {
            Unbounded
        }
        fn end_bound(&self) -> Bound<&T> {
            Unbounded
        }
    }

    const impl<T> IntoBounds<T> for RangeFull {
        fn into_bounds(self) -> (Bound<T>, Bound<T>) {
            (Unbounded, Unbounded)
        }
    }

    impl<Idx: PartialOrd<Idx>> Range<Idx> {
        #[inline]
        #[rustc_const_unstable(feature = "const_range")]
        pub const fn is_empty(&self) -> bool {
            !(self.start < self.end)
        }
    }

    impl<Idx> RangeInclusive<Idx> {
        #[inline]
        #[rustc_promotable]
        pub const fn new(start: Idx, end: Idx) -> Self {
            Self {
                start,
                end,
                exhausted: false,
            }
        }

        #[inline]
        pub const fn start(&self) -> &Idx {
            &self.start
        }

        #[inline]
        pub const fn end(&self) -> &Idx {
            &self.end
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_range_bounds")]
        pub const fn into_inner(self) -> (Idx, Idx) {
            (self.start, self.end)
        }
    }

    impl<Idx: PartialOrd<Idx>> RangeInclusive<Idx> {
        #[inline]
        #[rustc_const_unstable(feature = "const_range")]
        pub const fn contains<U>(&self, item: &U) -> bool
        where
            Idx: PartialOrd<U>,
            U: ?Sized + PartialOrd<Idx>,
        {
            <Self as RangeBounds<Idx>>::contains(self, item)
        }

        #[inline]
        #[rustc_const_unstable(feature = "const_range")]
        pub const fn is_empty(&self) -> bool {
            self.exhausted || !(self.start <= self.end)
        }
    }

    impl<Idx: fmt::Debug> fmt::Debug for RangeInclusive<Idx> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            self.start.fmt(f)?;
            f.write_str("..=")?;
            self.end.fmt(f)?;
            if self.exhausted {
                f.write_str(" (exhausted)")?;
            }
            Ok(())
        }
    }

    const impl<T> RangeBounds<T> for RangeInclusive<T> {
        fn start_bound(&self) -> Bound<&T> {
            Included(&self.start)
        }
        fn end_bound(&self) -> Bound<&T> {
            match self.exhausted {
                // The ends of an exhausted range can have wrapped around.
                true => Excluded(&self.start),
                false => Included(&self.end),
            }
        }
    }

    const impl<T> RangeBounds<T> for RangeInclusive<&T> {
        fn start_bound(&self) -> Bound<&T> {
            Included(self.start)
        }
        fn end_bound(&self) -> Bound<&T> {
            Included(self.end)
        }
    }

    const impl<T> IntoBounds<T> for RangeInclusive<T> {
        fn into_bounds(self) -> (Bound<T>, Bound<T>) {
            assert!(
                !self.exhausted,
                "attempted to convert from an exhausted `RangeInclusive` (unspecified behavior)"
            );
            (Included(self.start), Included(self.end))
        }
    }

    const impl<T> RangeBounds<T> for (Bound<T>, Bound<T>) {
        fn start_bound(&self) -> Bound<&T> {
            self.0.as_ref()
        }
        fn end_bound(&self) -> Bound<&T> {
            self.1.as_ref()
        }
    }

    const impl<T> IntoBounds<T> for (Bound<T>, Bound<T>) {
        fn into_bounds(self) -> (Bound<T>, Bound<T>) {
            self
        }
    }

    const impl<'a, T: ?Sized + 'a> RangeBounds<T> for (Bound<&'a T>, Bound<&'a T>) {
        fn start_bound(&self) -> Bound<&T> {
            self.0
        }
        fn end_bound(&self) -> Bound<&T> {
            self.1
        }
    }

    const impl<T> OneSidedRange<T> for RangeTo<T>
    where
        Self: RangeBounds<T>,
    {
        fn bound(self) -> (OneSidedRangeBound, T) {
            (OneSidedRangeBound::End, self.end)
        }
    }

    const impl<T> OneSidedRange<T> for RangeFrom<T>
    where
        Self: RangeBounds<T>,
    {
        fn bound(self) -> (OneSidedRangeBound, T) {
            (OneSidedRangeBound::StartInclusive, self.start)
        }
    }

    const impl<T> OneSidedRange<T> for RangeToInclusive<T>
    where
        Self: RangeBounds<T>,
    {
        fn bound(self) -> (OneSidedRangeBound, T) {
            (OneSidedRangeBound::EndInclusive, self.end)
        }
    }

    const BROKEN_STEP: &str = "`Step` invariants not upheld";

    impl<A: Step> Range<A> {
        /// How many of `n` steps the range has.
        fn available(&self, n: usize) -> usize {
            let (lower, upper) = Step::steps_between(&self.start, &self.end);
            upper.unwrap_or(lower).min(n)
        }
    }

    impl<A: Step> Iterator for Range<A> {
        type Item = A;

        #[inline]
        fn next(&mut self) -> Option<A> {
            if self.start < self.end {
                // SAFETY: a value before another one has a successor.
                let next = unsafe { Step::forward_unchecked(self.start.clone(), 1) };
                Some(mem::replace(&mut self.start, next))
            } else {
                None
            }
        }

        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            if self.start < self.end {
                Step::steps_between(&self.start, &self.end)
            } else {
                (0, Some(0))
            }
        }

        #[inline]
        fn count(self) -> usize {
            self.size_hint().1.expect("count overflowed usize")
        }

        #[inline]
        fn nth(&mut self, n: usize) -> Option<A> {
            if let Some(nth) = Step::forward_checked(self.start.clone(), n)
                && nth < self.end
            {
                self.start = Step::forward_checked(nth.clone(), 1).expect(BROKEN_STEP);
                return Some(nth);
            }
            self.start = self.end.clone();
            None
        }

        #[inline]
        fn last(mut self) -> Option<A> {
            self.next_back()
        }

        #[inline]
        fn min(mut self) -> Option<A>
        where
            A: Ord,
        {
            self.next()
        }

        #[inline]
        fn max(mut self) -> Option<A>
        where
            A: Ord,
        {
            self.next_back()
        }

        #[inline]
        fn is_sorted(self) -> bool {
            true
        }

        #[inline]
        fn advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            let taken = self.available(n);
            self.start = Step::forward_checked(self.start.clone(), taken).expect(BROKEN_STEP);
            remaining(n - taken)
        }
    }

    impl<A: Step> DoubleEndedIterator for Range<A> {
        #[inline]
        fn next_back(&mut self) -> Option<A> {
            if self.start < self.end {
                // SAFETY: a value after another one has a predecessor.
                self.end = unsafe { Step::backward_unchecked(self.end.clone(), 1) };
                Some(self.end.clone())
            } else {
                None
            }
        }

        #[inline]
        fn nth_back(&mut self, n: usize) -> Option<A> {
            if let Some(nth) = Step::backward_checked(self.end.clone(), n)
                && nth > self.start
            {
                self.end = Step::backward_checked(nth, 1).expect(BROKEN_STEP);
                return Some(self.end.clone());
            }
            self.end = self.start.clone();
            None
        }

        #[inline]
        fn advance_back_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
            let taken = self.available(n);
            self.end = Step::backward_checked(self.end.clone(), taken).expect(BROKEN_STEP);
            remaining(n - taken)
        }
    }

    impl<A: Step> FusedIterator for Range<A> {}

    impl<A: Step> Iterator for RangeFrom<A> {
        type Item = A;

        #[inline]
        fn next(&mut self) -> Option<A> {
            let next = Step::forward(self.start.clone(), 1);
            Some(mem::replace(&mut self.start, next))
        }

        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            (usize::MAX, None)
        }

        #[inline]
        fn nth(&mut self, n: usize) -> Option<A> {
            let nth = Step::forward(self.start.clone(), n);
            self.start = Step::forward(nth.clone(), 1);
            Some(nth)
        }
    }

    impl<A: Step> FusedIterator for RangeFrom<A> {}

    impl<A: Step> Iterator for RangeInclusive<A> {
        type Item = A;

        #[inline]
        fn next(&mut self) -> Option<A> {
            if self.is_empty() {
                return None;
            }
            let (next, overflows) = Step::forward_overflowing(self.start.clone(), 1);
            self.exhausted = overflows;
            Some(mem::replace(&mut self.start, next))
        }

        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            if self.is_empty() {
                return (0, Some(0));
            }
            let (lower, upper) = Step::steps_between(&self.start, &self.end);
            let upper = upper.and_then(|n| n.checked_add(1));
            (lower.saturating_add(1), upper)
        }

        #[inline]
        fn count(self) -> usize {
            self.size_hint().1.expect("count overflowed usize")
        }

        #[inline]
        fn nth(&mut self, n: usize) -> Option<A> {
            if self.is_empty() {
                return None;
            }
            let (nth, is_past) = Step::forward_overflowing(self.start.clone(), n);
            let (next, overflows) = Step::forward_overflowing(nth.clone(), 1);
            self.start = next;
            self.exhausted = is_past || overflows;
            (!is_past && nth <= self.end).then_some(nth)
        }

        #[inline]
        fn try_fold<B, F, R>(&mut self, init: B, mut f: F) -> R
        where
            Self: Sized,
            F: FnMut(B, A) -> R,
            R: Try<Output = B>,
        {
            if self.is_empty() {
                return R::from_output(init);
            }
            let mut acc = init;
            while self.start < self.end {
                // SAFETY: a value before another one has a successor.
                let next = unsafe { Step::forward_unchecked(self.start.clone(), 1) };
                acc = f(acc, mem::replace(&mut self.start, next))?;
            }
            self.exhausted = true;
            if self.start == self.end {
                acc = f(acc, self.start.clone())?;
            }
            R::from_output(acc)
        }

        #[inline]
        fn fold<B, F>(mut self, init: B, mut f: F) -> B
        where
            F: FnMut(B, A) -> B,
        {
            let Ok(acc) = self.try_fold(init, |acc, x| Ok::<B, !>(f(acc, x)));
            acc
        }

        #[inline]
        fn last(mut self) -> Option<A> {
            self.next_back()
        }

        #[inline]
        fn min(mut self) -> Option<A>
        where
            A: Ord,
        {
            self.next()
        }

        #[inline]
        fn max(mut self) -> Option<A>
        where
            A: Ord,
        {
            self.next_back()
        }

        #[inline]
        fn is_sorted(self) -> bool {
            true
        }
    }

    impl<A: Step> DoubleEndedIterator for RangeInclusive<A> {
        #[inline]
        fn next_back(&mut self) -> Option<A> {
            if self.is_empty() {
                return None;
            }
            let (next, overflows) = Step::backward_overflowing(self.end.clone(), 1);
            self.exhausted = overflows;
            Some(mem::replace(&mut self.end, next))
        }

        #[inline]
        fn nth_back(&mut self, n: usize) -> Option<A> {
            if self.is_empty() {
                return None;
            }
            let (nth, is_past) = Step::backward_overflowing(self.end.clone(), n);
            let (next, overflows) = Step::backward_overflowing(nth.clone(), 1);
            self.end = next;
            self.exhausted = is_past || overflows;
            (!is_past && nth >= self.start).then_some(nth)
        }

        #[inline]
        fn try_rfold<B, F, R>(&mut self, init: B, mut f: F) -> R
        where
            Self: Sized,
            F: FnMut(B, A) -> R,
            R: Try<Output = B>,
        {
            if self.is_empty() {
                return R::from_output(init);
            }
            let mut acc = init;
            while self.start < self.end {
                // SAFETY: a value after another one has a predecessor.
                let next = unsafe { Step::backward_unchecked(self.end.clone(), 1) };
                acc = f(acc, mem::replace(&mut self.end, next))?;
            }
            self.exhausted = true;
            if self.start == self.end {
                acc = f(acc, self.start.clone())?;
            }
            R::from_output(acc)
        }

        #[inline]
        fn rfold<B, F>(mut self, init: B, mut f: F) -> B
        where
            F: FnMut(B, A) -> B,
        {
            let Ok(acc) = self.try_rfold(init, |acc, x| Ok::<B, !>(f(acc, x)));
            acc
        }
    }

    impl<A: Step> FusedIterator for RangeInclusive<A> {}

    __sized_ranges! {
        Range: usize u8 u16 u32 isize i8 i16 i32 NonZero<usize> NonZero<u8> NonZero<u16>;
        RangeInclusive: u8 i8 u16 i16 NonZero<u8> NonZero<u16> NonZero<usize>;
    }
}

pub mod range {
    use crate::fmt;
    use crate::iter::{FusedIterator, Step};
    use crate::mem;
    use crate::num::NonZero;
    use crate::ops::Bound::{self, Excluded, Included, Unbounded};
    use crate::ops::{IntoBounds, OneSidedRange, OneSidedRangeBound, RangeBounds};
    pub use crate::ops::{RangeFull, RangeTo};

    pub mod legacy {
        pub use crate::ops::{Range, RangeFrom, RangeInclusive, RangeToInclusive};
    }

    #[derive(Clone, Copy, Default, Hash, PartialEq, Eq)]
    pub struct Range<Idx> {
        pub start: Idx,
        pub end: Idx,
    }

    #[derive(Clone, Copy, Hash, PartialEq, Eq)]
    pub struct RangeInclusive<Idx> {
        pub start: Idx,
        pub last: Idx,
    }

    #[derive(Clone, Copy, Hash, PartialEq, Eq)]
    pub struct RangeFrom<Idx> {
        pub start: Idx,
    }

    #[derive(Clone, Copy, Hash, PartialEq, Eq)]
    pub struct RangeToInclusive<Idx> {
        pub last: Idx,
    }

    __ranges! {
        Range: Included(start), "..", Excluded(end);
        RangeInclusive: Included(start), "..=", Included(last);
        RangeFrom: Included(start), "..", Unbounded;
        RangeToInclusive: Unbounded, "..=", Included(last);
    }

    /// Converts between the types of this module and those of `core::ops`.
    macro_rules! conversions {
        ($($name:ident { $($new:ident: $old:ident),* };)*) => { $(
            impl<T> From<legacy::$name<T>> for $name<T> {
                #[inline]
                fn from(r: legacy::$name<T>) -> Self {
                    Self { $($new: r.$old),* }
                }
            }

            impl<T> From<$name<T>> for legacy::$name<T> {
                #[inline]
                fn from(r: $name<T>) -> Self {
                    Self { $($old: r.$new),* }
                }
            }
        )* };
    }

    conversions! {
        Range { start: start, end: end };
        RangeFrom { start: start };
        RangeToInclusive { last: end };
    }

    const impl<T> From<legacy::RangeInclusive<T>> for RangeInclusive<T> {
        #[inline]
        fn from(r: legacy::RangeInclusive<T>) -> Self {
            assert!(
                !r.exhausted,
                "attempted to convert from an exhausted `legacy::RangeInclusive`"
            );
            let (start, last) = r.into_inner();
            Self { start, last }
        }
    }

    const impl<T> From<RangeInclusive<T>> for legacy::RangeInclusive<T> {
        #[inline]
        fn from(r: RangeInclusive<T>) -> Self {
            Self::new(r.start, r.last)
        }
    }

    impl<Idx: PartialOrd<Idx>> Range<Idx> {
        #[inline]
        #[rustc_const_unstable(feature = "const_range")]
        pub const fn is_empty(&self) -> bool {
            !(self.start < self.end)
        }
    }

    impl<Idx: PartialOrd<Idx>> RangeInclusive<Idx> {
        #[inline]
        #[rustc_const_unstable(feature = "const_range")]
        pub const fn is_empty(&self) -> bool {
            !(self.start <= self.last)
        }
    }

    const impl<T> OneSidedRange<T> for RangeFrom<T>
    where
        Self: RangeBounds<T>,
    {
        fn bound(self) -> (OneSidedRangeBound, T) {
            (OneSidedRangeBound::StartInclusive, self.start)
        }
    }

    const impl<T> OneSidedRange<T> for RangeToInclusive<T>
    where
        Self: RangeBounds<T>,
    {
        fn bound(self) -> (OneSidedRangeBound, T) {
            (OneSidedRangeBound::EndInclusive, self.last)
        }
    }

    /// The iterators that are those of `core::ops` ranges under another name.
    macro_rules! iterators {
        ($($name:ident for $range:ident;)*) => { $(
            #[derive(Debug, Clone)]
            pub struct $name<A>(legacy::$range<A>);

            impl<Idx: Step> $range<Idx> {
                #[inline]
                pub fn iter(&self) -> $name<Idx> {
                    self.clone().into_iter()
                }
            }

            impl<A: Step> IntoIterator for $range<A> {
                type Item = A;
                type IntoIter = $name<A>;

                #[inline]
                fn into_iter(self) -> $name<A> {
                    $name(self.into())
                }
            }

            impl<A: Step> Iterator for $name<A> {
                type Item = A;

                #[inline]
                fn next(&mut self) -> Option<A> {
                    self.0.next()
                }
                #[inline]
                fn size_hint(&self) -> (usize, Option<usize>) {
                    self.0.size_hint()
                }
                #[inline]
                fn count(self) -> usize {
                    self.0.count()
                }
                #[inline]
                fn nth(&mut self, n: usize) -> Option<A> {
                    self.0.nth(n)
                }
                #[inline]
                fn last(self) -> Option<A> {
                    self.0.last()
                }
                #[inline]
                fn min(self) -> Option<A>
                where
                    A: Ord,
                {
                    self.0.min()
                }
                #[inline]
                fn max(self) -> Option<A>
                where
                    A: Ord,
                {
                    self.0.max()
                }
                #[inline]
                fn is_sorted(self) -> bool {
                    true
                }
                #[inline]
                fn advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
                    self.0.advance_by(n)
                }
            }

            impl<A: Step> DoubleEndedIterator for $name<A> {
                #[inline]
                fn next_back(&mut self) -> Option<A> {
                    self.0.next_back()
                }
                #[inline]
                fn nth_back(&mut self, n: usize) -> Option<A> {
                    self.0.nth_back(n)
                }
                #[inline]
                fn advance_back_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
                    self.0.advance_back_by(n)
                }
            }

            impl<A: Step> FusedIterator for $name<A> {}
        )* };
    }

    iterators! {
        RangeIter for Range;
        RangeInclusiveIter for RangeInclusive;
    }

    impl<A> RangeIter<A> {
        #[unstable(feature = "new_range_remainder")]
        pub fn remainder(self) -> Range<A> {
            self.0.into()
        }
    }

    impl<A: Step> RangeInclusiveIter<A> {
        #[unstable(feature = "new_range_remainder")]
        pub fn remainder(self) -> Option<RangeInclusive<A>> {
            (!self.0.is_empty()).then(|| self.0.into())
        }
    }

    __sized_ranges! {
        RangeIter: usize u8 u16 isize i8 i16;
        RangeInclusiveIter: u8 i8;
    }

    #[derive(Debug, Clone)]
    pub struct RangeFromIter<A> {
        start: A,
        /// `start` was given already, and its successor overflows.
        exhausted: bool,
    }

    impl<Idx: Step> RangeFrom<Idx> {
        #[inline]
        pub fn iter(&self) -> RangeFromIter<Idx> {
            self.clone().into_iter()
        }
    }

    impl<A: Step> IntoIterator for RangeFrom<A> {
        type Item = A;
        type IntoIter = RangeFromIter<A>;

        #[inline]
        fn into_iter(self) -> RangeFromIter<A> {
            RangeFromIter {
                start: self.start,
                exhausted: false,
            }
        }
    }

    impl<A: Step> RangeFromIter<A> {
        #[unstable(feature = "new_range_remainder")]
        pub fn remainder(self) -> RangeFrom<A> {
            let steps = usize::from(self.exhausted);
            RangeFrom {
                start: Step::forward(self.start, steps),
            }
        }

        /// Gives the value `n` steps ahead. Its successor may overflow, which is an error only
        /// when that one is needed.
        #[inline]
        fn step(&mut self, n: usize) -> A {
            if self.exhausted {
                self.start = Step::forward(self.start.clone(), 1);
                self.exhausted = false;
            }
            let value = Step::forward(self.start.clone(), n);
            self.start = match Step::forward_checked(value.clone(), 1) {
                Some(next) => next,
                None if crate::intrinsics::overflow_checks() => {
                    self.exhausted = true;
                    value.clone()
                }
                None => Step::forward(value.clone(), 1),
            };
            value
        }
    }

    impl<A: Step> Iterator for RangeFromIter<A> {
        type Item = A;

        #[inline]
        fn next(&mut self) -> Option<A> {
            Some(self.step(0))
        }

        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            (usize::MAX, None)
        }

        #[inline]
        fn nth(&mut self, n: usize) -> Option<A> {
            Some(self.step(n))
        }
    }

    impl<A: Step> FusedIterator for RangeFromIter<A> {}
}
