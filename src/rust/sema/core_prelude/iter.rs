#[cfg(not(badc_next))]
pub mod iter {
    use crate::option::Option;

    #[diagnostic::on_unimplemented(message = "`{Self}` is not an iterator")]
    pub trait Iterator {
        type Item;
        fn next(&mut self) -> Option<Self::Item>;

        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            (0, Option::None)
        }

        #[inline]
        fn map<B, F: FnMut(Self::Item) -> B>(self, f: F) -> Map<Self, F> {
            Map { iter: self, f }
        }

        #[inline]
        fn inspect<F: FnMut(&Self::Item)>(self, f: F) -> Inspect<Self, F> {
            Inspect { iter: self, f }
        }

        #[inline]
        fn filter<P: FnMut(&Self::Item) -> bool>(self, predicate: P) -> Filter<Self, P> {
            Filter { iter: self, predicate }
        }

        #[inline]
        fn filter_map<B, F: FnMut(Self::Item) -> Option<B>>(self, f: F) -> FilterMap<Self, F> {
            FilterMap { iter: self, f }
        }

        fn flatten(self) -> Flatten<Self, <Self::Item as IntoIterator>::IntoIter>
        where
            Self::Item: IntoIterator,
        {
            Flatten { iter: self, frontiter: Option::None, backiter: Option::None }
        }

        fn flat_map<U: IntoIterator, F: FnMut(Self::Item) -> U>(self, f: F) -> Flatten<Map<Self, F>, U::IntoIter> {
            Flatten { iter: self.map(f), frontiter: Option::None, backiter: Option::None }
        }

        fn scan<St, B, F: FnMut(&mut St, Self::Item) -> Option<B>>(self, initial_state: St, f: F) -> Scan<Self, St, F> {
            Scan { iter: self, state: initial_state, f }
        }

        fn map_while<B, P: FnMut(Self::Item) -> Option<B>>(self, predicate: P) -> MapWhile<Self, P> {
            MapWhile { iter: self, predicate }
        }

        fn partition<B: crate::default::Default + Extend<Self::Item>, F: FnMut(&Self::Item) -> bool>(mut self, mut f: F) -> (B, B) {
            let mut left = B::default();
            let mut right = B::default();
            while let Option::Some(x) = self.next() {
                if f(&x) {
                    left.extend(once(x));
                } else {
                    right.extend(once(x));
                }
            }
            (left, right)
        }

        fn unzip<A, B, FromA: crate::default::Default + Extend<A>, FromB: crate::default::Default + Extend<B>>(mut self) -> (FromA, FromB)
        where
            Self: Iterator<Item = (A, B)>,
        {
            let mut a = FromA::default();
            let mut b = FromB::default();
            while let Option::Some((x, y)) = self.next() {
                a.extend(once(x));
                b.extend(once(y));
            }
            (a, b)
        }

        #[inline]
        fn enumerate(self) -> Enumerate<Self> {
            Enumerate { iter: self, count: 0 }
        }

        fn eq_by<I, F>(mut self, other: I, mut eq: F) -> bool
        where
            Self: Sized,
            I: IntoIterator,
            F: FnMut(Self::Item, I::Item) -> bool,
        {
            let mut other = other.into_iter();
            loop {
                match (self.next(), other.next()) {
                    (Option::Some(a), Option::Some(b)) => {
                        if !eq(a, b) {
                            return false;
                        }
                    }
                    (Option::None, Option::None) => return true,
                    _ => return false,
                }
            }
        }

        #[inline]
        fn zip<U: IntoIterator>(self, other: U) -> Zip<Self, U::IntoIter> {
            Zip { a: self, b: other.into_iter() }
        }

        #[inline]
        fn take(self, n: usize) -> Take<Self> {
            Take { iter: self, n }
        }

        #[inline]
        fn take_while<P: FnMut(&Self::Item) -> bool>(self, predicate: P) -> TakeWhile<Self, P> {
            TakeWhile { iter: self, flag: false, predicate }
        }

        #[inline]
        fn skip(self, n: usize) -> Skip<Self> {
            Skip { iter: self, n }
        }

        #[inline]
        fn skip_while<P: FnMut(&Self::Item) -> bool>(self, predicate: P) -> SkipWhile<Self, P> {
            SkipWhile { iter: self, flag: false, predicate }
        }

        #[inline]
        fn chain<U: IntoIterator<Item = Self::Item>>(self, other: U) -> Chain<Self, U::IntoIter> {
            Chain { a: self, b: other.into_iter(), a_done: false, b_done: false }
        }

        #[inline]
        fn rev(self) -> Rev<Self> {
            Rev { iter: self }
        }

        #[inline]
        fn fuse(self) -> Fuse<Self> {
            Fuse { iter: self, done: false }
        }

        #[inline]
        fn step_by(self, step: usize) -> StepBy<Self> {
            assert!(step != 0);
            StepBy { iter: self, step, first_take: true }
        }

        #[inline]
        fn fold<B, F: FnMut(B, Self::Item) -> B>(mut self, mut init: B, mut f: F) -> B {
            while let Option::Some(x) = self.next() {
                init = f(init, x);
            }
            init
        }

        fn try_fold<B, F, R>(&mut self, mut init: B, mut f: F) -> R
        where
            F: FnMut(B, Self::Item) -> R,
            R: crate::ops::Try<Output = B>,
        {
            while let Option::Some(x) = self.next() {
                match crate::ops::Try::branch(f(init, x)) {
                    crate::ops::ControlFlow::Continue(v) => init = v,
                    crate::ops::ControlFlow::Break(r) => return crate::ops::FromResidual::from_residual(r),
                }
            }
            crate::ops::Try::from_output(init)
        }

        #[inline]
        fn for_each<F: FnMut(Self::Item)>(mut self, mut f: F) {
            while let Option::Some(x) = self.next() {
                f(x);
            }
        }

        fn try_for_each<F, R>(&mut self, mut f: F) -> R
        where
            F: FnMut(Self::Item) -> R,
            R: crate::ops::Try<Output = ()>,
        {
            while let Option::Some(x) = self.next() {
                match crate::ops::Try::branch(f(x)) {
                    crate::ops::ControlFlow::Continue(()) => {}
                    crate::ops::ControlFlow::Break(r) => {
                        return crate::ops::FromResidual::from_residual(r);
                    }
                }
            }
            crate::ops::Try::from_output(())
        }

        #[inline]
        #[rustc_inherit_overflow_checks]
        fn count(mut self) -> usize {
            let mut n: usize = 0;
            while let Option::Some(_) = self.next() {
                n += 1;
            }
            n
        }

        fn last(mut self) -> Option<Self::Item> {
            let mut out: Option<Self::Item> = Option::None;
            while let Option::Some(x) = self.next() {
                out = Option::Some(x);
            }
            out
        }

        fn nth(&mut self, mut n: usize) -> Option<Self::Item> {
            while let Option::Some(x) = self.next() {
                if n == 0 {
                    return Option::Some(x);
                }
                n -= 1;
            }
            Option::None
        }

        #[inline]
        fn any<F: FnMut(Self::Item) -> bool>(&mut self, mut f: F) -> bool {
            while let Option::Some(x) = self.next() {
                if f(x) {
                    return true;
                }
            }
            false
        }

        #[inline]
        fn all<F: FnMut(Self::Item) -> bool>(&mut self, mut f: F) -> bool {
            while let Option::Some(x) = self.next() {
                if !f(x) {
                    return false;
                }
            }
            true
        }

        #[inline]
        fn is_partitioned<P: FnMut(Self::Item) -> bool>(mut self, mut predicate: P) -> bool {
            while let Option::Some(x) = self.next() {
                if !predicate(x) {
                    while let Option::Some(y) = self.next() {
                        if predicate(y) {
                            return false;
                        }
                    }
                    return true;
                }
            }
            true
        }

        #[inline]
        fn is_sorted(mut self) -> bool
        where
            Self::Item: crate::cmp::PartialOrd,
        {
            let mut last = match self.next() {
                Option::Some(v) => v,
                Option::None => return true,
            };
            while let Option::Some(curr) = self.next() {
                if !(last <= curr) {
                    return false;
                }
                last = curr;
            }
            true
        }

        #[inline]
        fn is_sorted_by<F: FnMut(&Self::Item, &Self::Item) -> bool>(
            mut self,
            mut compare: F,
        ) -> bool {
            let mut last = match self.next() {
                Option::Some(v) => v,
                Option::None => return true,
            };
            while let Option::Some(curr) = self.next() {
                if !compare(&last, &curr) {
                    return false;
                }
                last = curr;
            }
            true
        }

        #[inline]
        fn is_sorted_by_key<F: FnMut(Self::Item) -> K, K: crate::cmp::PartialOrd>(
            mut self,
            mut f: F,
        ) -> bool {
            let mut last = match self.next() {
                Option::Some(v) => f(v),
                Option::None => return true,
            };
            while let Option::Some(curr) = self.next() {
                let k = f(curr);
                if !(last <= k) {
                    return false;
                }
                last = k;
            }
            true
        }

        #[inline]
        fn find<P: FnMut(&Self::Item) -> bool>(&mut self, mut predicate: P) -> Option<Self::Item> {
            while let Option::Some(x) = self.next() {
                if predicate(&x) {
                    return Option::Some(x);
                }
            }
            Option::None
        }

        #[inline]
        #[rustc_inherit_overflow_checks]
        fn position<P: FnMut(Self::Item) -> bool>(&mut self, mut predicate: P) -> Option<usize> {
            let mut i: usize = 0;
            while let Option::Some(x) = self.next() {
                if predicate(x) {
                    return Option::Some(i);
                }
                i += 1;
            }
            Option::None
        }

        #[inline]
        fn collect<B: FromIterator<Self::Item>>(self) -> B {
            <B as FromIterator<Self::Item>>::from_iter(self)
        }

        #[inline]
        fn try_collect<B>(
            &mut self,
        ) -> <<Self::Item as crate::ops::Try>::Residual as crate::ops::Residual<B>>::TryType
        where
            Self::Item: crate::ops::Try,
            <Self::Item as crate::ops::Try>::Residual: crate::ops::Residual<B>,
            B: FromIterator<<Self::Item as crate::ops::Try>::Output>,
        {
            let mut items = crate::vec::Vec::new();
            while let Option::Some(item) = self.next() {
                match crate::ops::Try::branch(item) {
                    crate::ops::ControlFlow::Continue(v) => items.push(v),
                    crate::ops::ControlFlow::Break(r) => {
                        return crate::ops::FromResidual::from_residual(r);
                    }
                }
            }
            crate::ops::Try::from_output(
                <B as FromIterator<<Self::Item as crate::ops::Try>::Output>>::from_iter(
                    items.into_iter(),
                ),
            )
        }

        fn sum<S: Sum<Self::Item>>(self) -> S {
            <S as Sum<Self::Item>>::sum(self)
        }

        fn product<P: Product<Self::Item>>(self) -> P {
            <P as Product<Self::Item>>::product(self)
        }

        #[inline]
        fn cloned(self) -> Cloned<Self> {
            Cloned { iter: self }
        }

        #[inline]
        fn copied(self) -> Copied<Self> {
            Copied { iter: self }
        }

        #[inline]
        fn by_ref(&mut self) -> &mut Self where Self: Sized {
            self
        }

        fn peekable(self) -> Peekable<Self> {
            Peekable { iter: self, peeked: Option::None }
        }

        fn intersperse(self, separator: Self::Item) -> Intersperse<Self>
        where
            Self::Item: crate::clone::Clone,
        {
            Intersperse {
                iter: self.peekable(),
                separator,
                needs_sep: false,
            }
        }

        fn cycle(self) -> Cycle<Self>
        where
            Self: crate::clone::Clone,
        {
            let orig = crate::clone::Clone::clone(&self);
            Cycle { orig, iter: self }
        }

        fn max(mut self) -> Option<Self::Item>
        where
            Self::Item: crate::cmp::Ord,
        {
            let mut best = match self.next() {
                Option::Some(v) => v,
                Option::None => return Option::None,
            };
            while let Option::Some(x) = self.next() {
                if crate::cmp::Ord::cmp(&x, &best).is_ge() {
                    best = x;
                }
            }
            Option::Some(best)
        }

        fn min(mut self) -> Option<Self::Item>
        where
            Self::Item: crate::cmp::Ord,
        {
            let mut best = match self.next() {
                Option::Some(v) => v,
                Option::None => return Option::None,
            };
            while let Option::Some(x) = self.next() {
                if crate::cmp::Ord::cmp(&x, &best).is_lt() {
                    best = x;
                }
            }
            Option::Some(best)
        }

        fn max_by<F: FnMut(&Self::Item, &Self::Item) -> crate::cmp::Ordering>(mut self, mut compare: F) -> Option<Self::Item> {
            let mut best = match self.next() {
                Option::Some(v) => v,
                Option::None => return Option::None,
            };
            while let Option::Some(x) = self.next() {
                if compare(&x, &best).is_ge() {
                    best = x;
                }
            }
            Option::Some(best)
        }

        fn min_by<F: FnMut(&Self::Item, &Self::Item) -> crate::cmp::Ordering>(mut self, mut compare: F) -> Option<Self::Item> {
            let mut best = match self.next() {
                Option::Some(v) => v,
                Option::None => return Option::None,
            };
            while let Option::Some(x) = self.next() {
                if compare(&x, &best).is_lt() {
                    best = x;
                }
            }
            Option::Some(best)
        }

        fn max_by_key<B: crate::cmp::Ord, F: FnMut(&Self::Item) -> B>(mut self, mut f: F) -> Option<Self::Item> {
            let mut best = match self.next() {
                Option::Some(v) => v,
                Option::None => return Option::None,
            };
            let mut best_k = f(&best);
            while let Option::Some(x) = self.next() {
                let k = f(&x);
                if crate::cmp::Ord::cmp(&k, &best_k).is_ge() {
                    best = x;
                    best_k = k;
                }
            }
            Option::Some(best)
        }

        fn min_by_key<B: crate::cmp::Ord, F: FnMut(&Self::Item) -> B>(mut self, mut f: F) -> Option<Self::Item> {
            let mut best = match self.next() {
                Option::Some(v) => v,
                Option::None => return Option::None,
            };
            let mut best_k = f(&best);
            while let Option::Some(x) = self.next() {
                let k = f(&x);
                if crate::cmp::Ord::cmp(&k, &best_k).is_lt() {
                    best = x;
                    best_k = k;
                }
            }
            Option::Some(best)
        }

        fn reduce<F: FnMut(Self::Item, Self::Item) -> Self::Item>(mut self, mut f: F) -> Option<Self::Item> {
            let mut acc = match self.next() {
                Option::Some(v) => v,
                Option::None => return Option::None,
            };
            while let Option::Some(x) = self.next() {
                acc = f(acc, x);
            }
            Option::Some(acc)
        }

        fn try_reduce<R, F>(
            &mut self,
            mut f: F,
        ) -> <<R as crate::ops::Try>::Residual as crate::ops::Residual<Option<Self::Item>>>::TryType
        where
            F: FnMut(Self::Item, Self::Item) -> R,
            R: crate::ops::Try<Output = Self::Item>,
            R::Residual: crate::ops::Residual<Option<Self::Item>>,
            <<R as crate::ops::Try>::Residual as crate::ops::Residual<Option<Self::Item>>>::TryType:
                crate::ops::Try<Output = Option<Self::Item>, Residual = R::Residual>,
        {
            let mut acc = match self.next() {
                Option::Some(v) => v,
                Option::None => return crate::ops::Try::from_output(Option::None),
            };
            while let Option::Some(x) = self.next() {
                match crate::ops::Try::branch(f(acc, x)) {
                    crate::ops::ControlFlow::Continue(v) => acc = v,
                    crate::ops::ControlFlow::Break(r) => {
                        return crate::ops::FromResidual::from_residual(r);
                    }
                }
            }
            crate::ops::Try::from_output(Option::Some(acc))
        }

        #[inline]
        fn find_map<B, F: FnMut(Self::Item) -> Option<B>>(&mut self, mut f: F) -> Option<B> {
            while let Option::Some(x) = self.next() {
                if let Option::Some(b) = f(x) {
                    return Option::Some(b);
                }
            }
            Option::None
        }

        fn eq<I: IntoIterator>(mut self, other: I) -> bool
        where
            Self::Item: crate::cmp::PartialEq<I::Item>,
        {
            let mut o = other.into_iter();
            loop {
                match (self.next(), o.next()) {
                    (Option::Some(a), Option::Some(b)) => {
                        if !crate::cmp::PartialEq::eq(&a, &b) {
                            return false;
                        }
                    }
                    (Option::None, Option::None) => return true,
                    _ => return false,
                }
            }
        }

        fn ne<I: IntoIterator>(self, other: I) -> bool
        where
            Self::Item: crate::cmp::PartialEq<I::Item>,
        {
            !self.eq(other)
        }

        fn partial_cmp<I: IntoIterator>(mut self, other: I) -> Option<crate::cmp::Ordering>
        where
            Self::Item: crate::cmp::PartialOrd<I::Item>,
        {
            let mut o = other.into_iter();
            loop {
                match (self.next(), o.next()) {
                    (Option::Some(a), Option::Some(b)) => match crate::cmp::PartialOrd::partial_cmp(&a, &b) {
                        Option::Some(crate::cmp::Ordering::Equal) => {}
                        non_eq => return non_eq,
                    },
                    (Option::None, Option::None) => return Option::Some(crate::cmp::Ordering::Equal),
                    (Option::None, Option::Some(_)) => return Option::Some(crate::cmp::Ordering::Less),
                    (Option::Some(_), Option::None) => return Option::Some(crate::cmp::Ordering::Greater),
                }
            }
        }

        fn cmp<I: IntoIterator<Item = Self::Item>>(mut self, other: I) -> crate::cmp::Ordering
        where
            Self::Item: crate::cmp::Ord,
        {
            let mut o = other.into_iter();
            loop {
                match (self.next(), o.next()) {
                    (Option::Some(a), Option::Some(b)) => match crate::cmp::Ord::cmp(&a, &b) {
                        crate::cmp::Ordering::Equal => {}
                        non_eq => return non_eq,
                    },
                    (Option::None, Option::None) => return crate::cmp::Ordering::Equal,
                    (Option::None, Option::Some(_)) => return crate::cmp::Ordering::Less,
                    (Option::Some(_), Option::None) => return crate::cmp::Ordering::Greater,
                }
            }
        }

        fn lt<I: IntoIterator>(self, other: I) -> bool
        where
            Self::Item: crate::cmp::PartialOrd<I::Item>,
        {
            match self.partial_cmp(other) {
                Option::Some(crate::cmp::Ordering::Less) => true,
                _ => false,
            }
        }

        fn le<I: IntoIterator>(self, other: I) -> bool
        where
            Self::Item: crate::cmp::PartialOrd<I::Item>,
        {
            match self.partial_cmp(other) {
                Option::Some(crate::cmp::Ordering::Less) | Option::Some(crate::cmp::Ordering::Equal) => true,
                _ => false,
            }
        }

        fn gt<I: IntoIterator>(self, other: I) -> bool
        where
            Self::Item: crate::cmp::PartialOrd<I::Item>,
        {
            match self.partial_cmp(other) {
                Option::Some(crate::cmp::Ordering::Greater) => true,
                _ => false,
            }
        }

        fn ge<I: IntoIterator>(self, other: I) -> bool
        where
            Self::Item: crate::cmp::PartialOrd<I::Item>,
        {
            match self.partial_cmp(other) {
                Option::Some(crate::cmp::Ordering::Greater) | Option::Some(crate::cmp::Ordering::Equal) => true,
                _ => false,
            }
        }
    }

    pub struct Cloned<I> {
        pub iter: I,
    }

    impl<I: crate::clone::Clone> crate::clone::Clone for Cloned<I> {
        fn clone(&self) -> Cloned<I> {
            Cloned {
                iter: <I as crate::clone::Clone>::clone(&self.iter),
            }
        }
    }

    impl<I: Iterator<Item = &T>, T: crate::clone::Clone> Iterator for Cloned<I> {
        type Item = T;
        #[inline]
        fn next(&mut self) -> Option<T> {
            match self.iter.next() {
                Option::Some(r) => Option::Some(crate::clone::Clone::clone(r)),
                Option::None => Option::None,
            }
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.iter.size_hint()
        }
    }

    impl<I: DoubleEndedIterator + Iterator<Item = &T>, T: crate::clone::Clone> DoubleEndedIterator for Cloned<I> {
        #[inline]
        fn next_back(&mut self) -> Option<T> {
            match self.iter.next_back() {
                Option::Some(r) => Option::Some(crate::clone::Clone::clone(r)),
                Option::None => Option::None,
            }
        }
    }

    impl<I: ExactSizeIterator + Iterator<Item = &T>, T: crate::clone::Clone> ExactSizeIterator for Cloned<I> {
        #[inline]
        fn len(&self) -> usize {
            ExactSizeIterator::len(&self.iter)
        }
    }

    pub struct Copied<I> {
        pub iter: I,
    }

    impl<I: crate::clone::Clone> crate::clone::Clone for Copied<I> {
        #[inline]
        fn clone(&self) -> Copied<I> {
            Copied {
                iter: <I as crate::clone::Clone>::clone(&self.iter),
            }
        }
    }

    impl<I: Iterator<Item = &T>, T: crate::marker::Copy> Iterator for Copied<I> {
        type Item = T;
        #[inline]
        fn next(&mut self) -> Option<T> {
            match self.iter.next() {
                Option::Some(r) => Option::Some(*r),
                Option::None => Option::None,
            }
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.iter.size_hint()
        }
    }

    impl<I: DoubleEndedIterator + Iterator<Item = &T>, T: crate::marker::Copy> DoubleEndedIterator for Copied<I> {
        #[inline]
        fn next_back(&mut self) -> Option<T> {
            match self.iter.next_back() {
                Option::Some(r) => Option::Some(*r),
                Option::None => Option::None,
            }
        }
    }

    impl<I: ExactSizeIterator + Iterator<Item = &T>, T: crate::marker::Copy> ExactSizeIterator for Copied<I> {
        #[inline]
        fn len(&self) -> usize {
            ExactSizeIterator::len(&self.iter)
        }
    }

    pub struct Peekable<I: Iterator> {
        pub iter: I,
        pub peeked: Option<Option<I::Item>>,
    }

    impl<I: Iterator + crate::clone::Clone> crate::clone::Clone for Peekable<I>
    where
        I::Item: crate::clone::Clone,
    {
        #[inline]
        fn clone(&self) -> Peekable<I> {
            Peekable {
                iter: crate::clone::Clone::clone(&self.iter),
                peeked: crate::clone::Clone::clone(&self.peeked),
            }
        }
    }

    impl<I: Iterator> Peekable<I> {
        pub fn peek(&mut self) -> Option<&I::Item> {
            if self.peeked.is_none() {
                self.peeked = Option::Some(self.iter.next());
            }
            match &self.peeked {
                Option::Some(Option::Some(v)) => Option::Some(v),
                _ => Option::None,
            }
        }
        pub fn peek_mut(&mut self) -> Option<&mut I::Item> {
            if self.peeked.is_none() {
                self.peeked = Option::Some(self.iter.next());
            }
            match &mut self.peeked {
                Option::Some(Option::Some(v)) => Option::Some(v),
                _ => Option::None,
            }
        }
        pub fn next_if<F: FnOnce(&I::Item) -> bool>(&mut self, func: F) -> Option<I::Item> {
            match self.next() {
                Option::Some(matched) => {
                    if func(&matched) {
                        Option::Some(matched)
                    } else {
                        self.peeked = Option::Some(Option::Some(matched));
                        Option::None
                    }
                }
                Option::None => Option::None,
            }
        }
        pub fn next_if_eq<T: ?Sized>(&mut self, expected: &T) -> Option<I::Item>
        where
            I::Item: crate::cmp::PartialEq<T>,
        {
            self.next_if(|next| next == expected)
        }
    }

    impl<I: Iterator> Iterator for Peekable<I> {
        type Item = I::Item;
        fn next(&mut self) -> Option<I::Item> {
            match self.peeked.take() {
                Option::Some(v) => v,
                Option::None => self.iter.next(),
            }
        }
    }

    impl<I: DoubleEndedIterator> DoubleEndedIterator for Peekable<I> {
        fn next_back(&mut self) -> Option<I::Item> {
            match self.peeked.as_mut() {
                Option::Some(Option::None) => Option::None,
                Option::Some(_) => match self.iter.next_back() {
                    Option::Some(v) => Option::Some(v),
                    Option::None => match self.peeked.take() {
                        Option::Some(v) => v,
                        Option::None => Option::None,
                    },
                },
                Option::None => self.iter.next_back(),
            }
        }
    }

    impl<I: ExactSizeIterator> ExactSizeIterator for Peekable<I> {
        fn len(&self) -> usize {
            let base = ExactSizeIterator::len(&self.iter);
            match &self.peeked {
                Option::Some(Option::Some(_)) => base + 1,
                Option::Some(Option::None) => 0,
                Option::None => base,
            }
        }
    }

    pub struct Intersperse<I: Iterator> {
        pub iter: Peekable<I>,
        pub separator: I::Item,
        pub needs_sep: bool,
    }

    impl<I: Iterator> Iterator for Intersperse<I>
    where
        I::Item: crate::clone::Clone,
    {
        type Item = I::Item;
        fn next(&mut self) -> Option<I::Item> {
            if self.needs_sep && self.iter.peek().is_some() {
                self.needs_sep = false;
                Option::Some(crate::clone::Clone::clone(&self.separator))
            } else {
                self.needs_sep = true;
                self.iter.next()
            }
        }
    }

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

    pub trait DoubleEndedIterator: Iterator {
        fn next_back(&mut self) -> Option<Self::Item>;

        fn nth_back(&mut self, mut n: usize) -> Option<Self::Item> {
            while let Option::Some(x) = self.next_back() {
                if n == 0 {
                    return Option::Some(x);
                }
                n -= 1;
            }
            Option::None
        }

        fn rfind<P: FnMut(&Self::Item) -> bool>(&mut self, mut predicate: P) -> Option<Self::Item> {
            while let Option::Some(x) = self.next_back() {
                if predicate(&x) {
                    return Option::Some(x);
                }
            }
            Option::None
        }

        fn rfold<B, F: FnMut(B, Self::Item) -> B>(mut self, mut accum: B, mut f: F) -> B {
            while let Option::Some(x) = self.next_back() {
                accum = f(accum, x);
            }
            accum
        }

        fn rposition<P: FnMut(Self::Item) -> bool>(&mut self, mut predicate: P) -> Option<usize>
        where
            Self: ExactSizeIterator,
        {
            let mut i = self.len();
            while let Option::Some(x) = self.next_back() {
                i -= 1;
                if predicate(x) {
                    return Option::Some(i);
                }
            }
            Option::None
        }
    }

    pub trait ExactSizeIterator: Iterator {
        fn len(&self) -> usize {
            let (lower, _) = self.size_hint();
            lower
        }
        fn is_empty(&self) -> bool {
            self.len() == 0
        }
    }
    impl<I: ExactSizeIterator + ?Sized> ExactSizeIterator for &mut I {
        fn len(&self) -> usize {
            <I as ExactSizeIterator>::len(*self)
        }
    }
    pub trait FusedIterator: Iterator {}

    pub trait Extend<A> {
        fn extend<T: IntoIterator<Item = A>>(&mut self, iter: T);
        fn extend_one(&mut self, item: A) {
            self.extend(once(item));
        }
    }

    impl<A, B, ExtendA: Extend<A>, ExtendB: Extend<B>> Extend<(A, B)> for (ExtendA, ExtendB) {
        fn extend<T: IntoIterator<Item = (A, B)>>(&mut self, iter: T) {
            let mut it = iter.into_iter();
            while let Option::Some((a, b)) = it.next() {
                self.0.extend(once(a));
                self.1.extend(once(b));
            }
        }
    }

    pub trait FromIterator<A> {
        fn from_iter<T: IntoIterator<Item = A>>(iter: T) -> Self;
    }

    impl FromIterator<()> for () {
        fn from_iter<T: IntoIterator<Item = ()>>(iter: T) -> () {
            let mut it = iter.into_iter();
            while let Option::Some(()) = it.next() {}
        }
    }

    impl<A, E, V: FromIterator<A>> FromIterator<crate::result::Result<A, E>>
        for crate::result::Result<V, E>
    {
        fn from_iter<T: IntoIterator<Item = crate::result::Result<A, E>>>(
            iter: T,
        ) -> crate::result::Result<V, E> {
            let mut ok_items: crate::vec::Vec<A> = crate::vec::Vec::new();
            let mut it = iter.into_iter();
            while let Option::Some(item) = it.next() {
                match item {
                    crate::result::Result::Ok(a) => ok_items.push(a),
                    crate::result::Result::Err(e) => return crate::result::Result::Err(e),
                }
            }
            crate::result::Result::Ok(<V as FromIterator<A>>::from_iter(ok_items))
        }
    }

    impl<A, V: FromIterator<A>> FromIterator<Option<A>> for Option<V> {
        fn from_iter<T: IntoIterator<Item = Option<A>>>(iter: T) -> Option<V> {
            let mut some_items: crate::vec::Vec<A> = crate::vec::Vec::new();
            let mut it = iter.into_iter();
            while let Option::Some(item) = it.next() {
                match item {
                    Option::Some(a) => some_items.push(a),
                    Option::None => return Option::None,
                }
            }
            Option::Some(<V as FromIterator<A>>::from_iter(some_items))
        }
    }

    #[diagnostic::on_unimplemented(message = "a value of type `{Self}` cannot be made by summing an iterator over elements of type `{A}`")]
    pub trait Sum<A = Self> {
        fn sum<I: Iterator<Item = A>>(iter: I) -> Self;
    }

    #[diagnostic::on_unimplemented(message = "a value of type `{Self}` cannot be made by multiplying all elements of type `{A}` from an iterator")]
    pub trait Product<A = Self> {
        fn product<I: Iterator<Item = A>>(iter: I) -> Self;
    }

    macro_rules! impl_sum_prod_int {
        ($($t:ty),*) => {
            $(
                impl Sum<$t> for $t {
                    #[rustc_inherit_overflow_checks]
                    fn sum<I: Iterator<Item = $t>>(mut iter: I) -> $t {
                        let mut acc: $t = 0;
                        while let Option::Some(x) = iter.next() {
                            acc = acc + x;
                        }
                        acc
                    }
                }
                impl Sum<&$t> for $t {
                    #[rustc_inherit_overflow_checks]
                    fn sum<I: Iterator<Item = &$t>>(mut iter: I) -> $t {
                        let mut acc: $t = 0;
                        while let Option::Some(x) = iter.next() {
                            acc = acc + *x;
                        }
                        acc
                    }
                }
                impl Product<$t> for $t {
                    #[rustc_inherit_overflow_checks]
                    fn product<I: Iterator<Item = $t>>(mut iter: I) -> $t {
                        let mut acc: $t = 1;
                        while let Option::Some(x) = iter.next() {
                            acc = acc * x;
                        }
                        acc
                    }
                }
                impl Product<&$t> for $t {
                    #[rustc_inherit_overflow_checks]
                    fn product<I: Iterator<Item = &$t>>(mut iter: I) -> $t {
                        let mut acc: $t = 1;
                        while let Option::Some(x) = iter.next() {
                            acc = acc * *x;
                        }
                        acc
                    }
                }
            )*
        };
    }

    impl_sum_prod_int!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);

    impl Sum<f32> for f32 {
        fn sum<I: Iterator<Item = f32>>(mut iter: I) -> f32 {
            let mut acc: f32 = 0.0;
            while let Option::Some(x) = iter.next() { acc = acc + x; }
            acc
        }
    }
    impl Sum<&f32> for f32 {
        fn sum<I: Iterator<Item = &f32>>(mut iter: I) -> f32 {
            let mut acc: f32 = 0.0;
            while let Option::Some(x) = iter.next() { acc = acc + *x; }
            acc
        }
    }
    impl Product<f32> for f32 {
        fn product<I: Iterator<Item = f32>>(mut iter: I) -> f32 {
            let mut acc: f32 = 1.0;
            while let Option::Some(x) = iter.next() { acc = acc * x; }
            acc
        }
    }
    impl Product<&f32> for f32 {
        fn product<I: Iterator<Item = &f32>>(mut iter: I) -> f32 {
            let mut acc: f32 = 1.0;
            while let Option::Some(x) = iter.next() { acc = acc * *x; }
            acc
        }
    }
    impl Sum<f64> for f64 {
        fn sum<I: Iterator<Item = f64>>(mut iter: I) -> f64 {
            let mut acc: f64 = 0.0;
            while let Option::Some(x) = iter.next() { acc = acc + x; }
            acc
        }
    }
    impl Sum<&f64> for f64 {
        fn sum<I: Iterator<Item = &f64>>(mut iter: I) -> f64 {
            let mut acc: f64 = 0.0;
            while let Option::Some(x) = iter.next() { acc = acc + *x; }
            acc
        }
    }
    impl Product<f64> for f64 {
        fn product<I: Iterator<Item = f64>>(mut iter: I) -> f64 {
            let mut acc: f64 = 1.0;
            while let Option::Some(x) = iter.next() { acc = acc * x; }
            acc
        }
    }
    impl Product<&f64> for f64 {
        fn product<I: Iterator<Item = &f64>>(mut iter: I) -> f64 {
            let mut acc: f64 = 1.0;
            while let Option::Some(x) = iter.next() { acc = acc * *x; }
            acc
        }
    }

    impl<T, U: Sum<T>> Sum<Option<T>> for Option<U> {
        fn sum<I: Iterator<Item = Option<T>>>(mut iter: I) -> Option<U> {
            let mut items: crate::vec::Vec<T> = crate::vec::Vec::new();
            while let Option::Some(x) = iter.next() {
                match x {
                    Option::Some(v) => items.push(v),
                    Option::None => return Option::None,
                }
            }
            Option::Some(<U as Sum<T>>::sum(items.into_iter()))
        }
    }
    impl<T, U: Product<T>> Product<Option<T>> for Option<U> {
        fn product<I: Iterator<Item = Option<T>>>(mut iter: I) -> Option<U> {
            let mut items: crate::vec::Vec<T> = crate::vec::Vec::new();
            while let Option::Some(x) = iter.next() {
                match x {
                    Option::Some(v) => items.push(v),
                    Option::None => return Option::None,
                }
            }
            Option::Some(<U as Product<T>>::product(items.into_iter()))
        }
    }
    impl<T, U: Sum<T>, E> Sum<crate::result::Result<T, E>> for crate::result::Result<U, E> {
        fn sum<I: Iterator<Item = crate::result::Result<T, E>>>(mut iter: I) -> crate::result::Result<U, E> {
            let mut items: crate::vec::Vec<T> = crate::vec::Vec::new();
            while let Option::Some(x) = iter.next() {
                match x {
                    crate::result::Result::Ok(v) => items.push(v),
                    crate::result::Result::Err(e) => return crate::result::Result::Err(e),
                }
            }
            crate::result::Result::Ok(<U as Sum<T>>::sum(items.into_iter()))
        }
    }
    impl<T, U: Product<T>, E> Product<crate::result::Result<T, E>> for crate::result::Result<U, E> {
        fn product<I: Iterator<Item = crate::result::Result<T, E>>>(mut iter: I) -> crate::result::Result<U, E> {
            let mut items: crate::vec::Vec<T> = crate::vec::Vec::new();
            while let Option::Some(x) = iter.next() {
                match x {
                    crate::result::Result::Ok(v) => items.push(v),
                    crate::result::Result::Err(e) => return crate::result::Result::Err(e),
                }
            }
            crate::result::Result::Ok(<U as Product<T>>::product(items.into_iter()))
        }
    }

    pub struct FromFn<F> {
        f: F,
    }

    impl<F: crate::clone::Clone> crate::clone::Clone for FromFn<F> {
        fn clone(&self) -> FromFn<F> {
            FromFn { f: crate::clone::Clone::clone(&self.f) }
        }
    }

    impl<T, F: FnMut() -> Option<T>> Iterator for FromFn<F> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            (self.f)()
        }
    }

    pub fn from_fn<T, F: FnMut() -> Option<T>>(f: F) -> FromFn<F> {
        FromFn { f }
    }

    pub struct Successors<T, F> {
        next: Option<T>,
        succ: F,
    }

    impl<T, F: FnMut(&T) -> Option<T>> Iterator for Successors<T, F> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            match self.next.take() {
                Option::Some(item) => {
                    self.next = (self.succ)(&item);
                    Option::Some(item)
                }
                Option::None => Option::None,
            }
        }
    }

    impl<T: crate::clone::Clone, F: crate::clone::Clone> crate::clone::Clone for Successors<T, F> {
        fn clone(&self) -> Successors<T, F> {
            Successors {
                next: crate::clone::Clone::clone(&self.next),
                succ: crate::clone::Clone::clone(&self.succ),
            }
        }
    }

    pub fn successors<T, F: FnMut(&T) -> Option<T>>(first: Option<T>, succ: F) -> Successors<T, F> {
        Successors { next: first, succ }
    }

    pub struct Inspect<I, F> {
        pub iter: I,
        pub f: F,
    }

    impl<I: Iterator, F: FnMut(&I::Item)> Iterator for Inspect<I, F> {
        type Item = I::Item;
        fn next(&mut self) -> Option<I::Item> {
            match self.iter.next() {
                Option::Some(x) => {
                    (self.f)(&x);
                    Option::Some(x)
                }
                Option::None => Option::None,
            }
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.iter.size_hint()
        }
    }

    impl<I: DoubleEndedIterator, F: FnMut(&I::Item)> DoubleEndedIterator for Inspect<I, F> {
        fn next_back(&mut self) -> Option<I::Item> {
            match self.iter.next_back() {
                Option::Some(x) => {
                    (self.f)(&x);
                    Option::Some(x)
                }
                Option::None => Option::None,
            }
        }
    }

    pub struct Map<I, F> {
        pub iter: I,
        pub f: F,
    }

    impl<I: crate::clone::Clone, F: crate::clone::Clone> crate::clone::Clone for Map<I, F> {
        fn clone(&self) -> Map<I, F> {
            Map {
                iter: <I as crate::clone::Clone>::clone(&self.iter),
                f: <F as crate::clone::Clone>::clone(&self.f),
            }
        }
    }

    impl<I: Iterator, F: FnMut(I::Item) -> B, B> Iterator for Map<I, F> {
        type Item = B;
        #[inline]
        fn next(&mut self) -> Option<B> {
            match self.iter.next() {
                Option::Some(x) => Option::Some((self.f)(x)),
                Option::None => Option::None,
            }
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.iter.size_hint()
        }
    }

    impl<I: DoubleEndedIterator, F: FnMut(I::Item) -> B, B> DoubleEndedIterator for Map<I, F> {
        #[inline]
        fn next_back(&mut self) -> Option<B> {
            match self.iter.next_back() {
                Option::Some(x) => Option::Some((self.f)(x)),
                Option::None => Option::None,
            }
        }
    }

    impl<I: ExactSizeIterator, F: FnMut(I::Item) -> B, B> ExactSizeIterator for Map<I, F> {
        #[inline]
        fn len(&self) -> usize {
            ExactSizeIterator::len(&self.iter)
        }
    }

    pub struct Filter<I, P> {
        pub iter: I,
        pub predicate: P,
    }

    impl<I: crate::clone::Clone, P: crate::clone::Clone> crate::clone::Clone for Filter<I, P> {
        fn clone(&self) -> Filter<I, P> {
            Filter {
                iter: <I as crate::clone::Clone>::clone(&self.iter),
                predicate: <P as crate::clone::Clone>::clone(&self.predicate),
            }
        }
    }

    impl<I: Iterator, P: FnMut(&I::Item) -> bool> Iterator for Filter<I, P> {
        type Item = I::Item;
        #[inline]
        fn next(&mut self) -> Option<I::Item> {
            while let Option::Some(x) = self.iter.next() {
                if (self.predicate)(&x) {
                    return Option::Some(x);
                }
            }
            Option::None
        }
    }

    impl<I: DoubleEndedIterator, P: FnMut(&I::Item) -> bool> DoubleEndedIterator for Filter<I, P> {
        #[inline]
        fn next_back(&mut self) -> Option<I::Item> {
            while let Option::Some(x) = self.iter.next_back() {
                if (self.predicate)(&x) {
                    return Option::Some(x);
                }
            }
            Option::None
        }
    }

    pub struct Scan<I, St, F> {
        pub iter: I,
        pub state: St,
        pub f: F,
    }

    impl<I: Iterator, St, B, F: FnMut(&mut St, I::Item) -> Option<B>> Iterator for Scan<I, St, F> {
        type Item = B;
        fn next(&mut self) -> Option<B> {
            match self.iter.next() {
                Option::Some(x) => (self.f)(&mut self.state, x),
                Option::None => Option::None,
            }
        }
    }

    pub struct MapWhile<I, P> {
        pub iter: I,
        pub predicate: P,
    }

    impl<I: Iterator, B, P: FnMut(I::Item) -> Option<B>> Iterator for MapWhile<I, P> {
        type Item = B;
        fn next(&mut self) -> Option<B> {
            let x = self.iter.next()?;
            (self.predicate)(x)
        }
    }

    pub struct FilterMap<I, F> {
        pub iter: I,
        pub f: F,
    }

    impl<I: crate::clone::Clone, F: crate::clone::Clone> crate::clone::Clone for FilterMap<I, F> {
        fn clone(&self) -> FilterMap<I, F> {
            FilterMap {
                iter: <I as crate::clone::Clone>::clone(&self.iter),
                f: <F as crate::clone::Clone>::clone(&self.f),
            }
        }
    }

    impl<I: Iterator, F: FnMut(I::Item) -> Option<B>, B> Iterator for FilterMap<I, F> {
        type Item = B;
        #[inline]
        fn next(&mut self) -> Option<B> {
            while let Option::Some(x) = self.iter.next() {
                if let Option::Some(y) = (self.f)(x) {
                    return Option::Some(y);
                }
            }
            Option::None
        }
    }
    impl<I: DoubleEndedIterator, F: FnMut(I::Item) -> Option<B>, B> DoubleEndedIterator for FilterMap<I, F> {
        #[inline]
        fn next_back(&mut self) -> Option<B> {
            while let Option::Some(x) = self.iter.next_back() {
                if let Option::Some(y) = (self.f)(x) {
                    return Option::Some(y);
                }
            }
            Option::None
        }
    }

    pub struct Flatten<I: Iterator, U = <<I as Iterator>::Item as IntoIterator>::IntoIter> {
        pub iter: I,
        pub frontiter: Option<U>,
        pub backiter: Option<U>,
    }

    pub type FlatMap<I, U, F> = Flatten<Map<I, F>, <U as IntoIterator>::IntoIter>;

    impl<I: Iterator + crate::clone::Clone, U: crate::clone::Clone> crate::clone::Clone for Flatten<I, U> {
        fn clone(&self) -> Flatten<I, U> {
            Flatten {
                iter: <I as crate::clone::Clone>::clone(&self.iter),
                frontiter: crate::clone::Clone::clone(&self.frontiter),
                backiter: crate::clone::Clone::clone(&self.backiter),
            }
        }
    }

    impl<I: Iterator, U: Iterator> Iterator for Flatten<I, U>
    where
        I::Item: IntoIterator<IntoIter = U>,
    {
        type Item = U::Item;
        fn next(&mut self) -> Option<U::Item> {
            loop {
                if let Option::Some(inner) = &mut self.frontiter {
                    if let Option::Some(item) = inner.next() {
                        return Option::Some(item);
                    }
                }
                match self.iter.next() {
                    Option::Some(next_iter) => {
                        self.frontiter = Option::Some(next_iter.into_iter());
                    }
                    Option::None => {
                        self.frontiter = Option::None;
                        if let Option::Some(back) = &mut self.backiter {
                            return back.next();
                        }
                        return Option::None;
                    }
                }
            }
        }
    }

    impl<I: DoubleEndedIterator, U: DoubleEndedIterator> DoubleEndedIterator for Flatten<I, U>
    where
        I::Item: IntoIterator<IntoIter = U>,
    {
        fn next_back(&mut self) -> Option<U::Item> {
            loop {
                if let Option::Some(inner) = &mut self.backiter {
                    if let Option::Some(item) = inner.next_back() {
                        return Option::Some(item);
                    }
                }
                match self.iter.next_back() {
                    Option::Some(next_iter) => {
                        self.backiter = Option::Some(next_iter.into_iter());
                    }
                    Option::None => {
                        self.backiter = Option::None;
                        if let Option::Some(front) = &mut self.frontiter {
                            return front.next_back();
                        }
                        return Option::None;
                    }
                }
            }
        }
    }

    pub struct Enumerate<I> {
        pub iter: I,
        pub count: usize,
    }

    impl<I: Iterator> Iterator for Enumerate<I> {
        type Item = (usize, I::Item);
        #[inline]
        #[rustc_inherit_overflow_checks]
        fn next(&mut self) -> Option<(usize, I::Item)> {
            match self.iter.next() {
                Option::Some(x) => {
                    let i = self.count;
                    self.count += 1;
                    Option::Some((i, x))
                }
                Option::None => Option::None,
            }
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.iter.size_hint()
        }
    }

    impl<I: ExactSizeIterator> ExactSizeIterator for Enumerate<I> {
        #[inline]
        fn len(&self) -> usize {
            ExactSizeIterator::len(&self.iter)
        }
    }

    impl<I: DoubleEndedIterator + ExactSizeIterator> DoubleEndedIterator for Enumerate<I> {
        #[inline]
        fn next_back(&mut self) -> Option<(usize, I::Item)> {
            match self.iter.next_back() {
                Option::Some(x) => {
                    let l = ExactSizeIterator::len(&self.iter);
                    Option::Some((self.count + l, x))
                }
                Option::None => Option::None,
            }
        }
    }

    pub struct Zip<A, B> {
        pub a: A,
        pub b: B,
    }

    pub fn zip<A: IntoIterator, B: IntoIterator>(a: A, b: B) -> Zip<A::IntoIter, B::IntoIter> {
        Zip {
            a: a.into_iter(),
            b: b.into_iter(),
        }
    }

    pub fn chain<A: IntoIterator, B: IntoIterator<Item = A::Item>>(
        a: A,
        b: B,
    ) -> Chain<A::IntoIter, B::IntoIter> {
        Chain {
            a: a.into_iter(),
            b: b.into_iter(),
            a_done: false,
            b_done: false,
        }
    }

    impl<A: Iterator, B: Iterator> Iterator for Zip<A, B> {
        type Item = (A::Item, B::Item);
        #[inline]
        fn next(&mut self) -> Option<(A::Item, B::Item)> {
            match self.a.next() {
                Option::Some(x) => match self.b.next() {
                    Option::Some(y) => Option::Some((x, y)),
                    Option::None => Option::None,
                },
                Option::None => Option::None,
            }
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            let (al, ah) = self.a.size_hint();
            let (bl, bh) = self.b.size_hint();
            let lo = if al < bl { al } else { bl };
            let hi = match (ah, bh) {
                (Option::Some(x), Option::Some(y)) => Option::Some(if x < y { x } else { y }),
                (Option::Some(x), Option::None) => Option::Some(x),
                (Option::None, Option::Some(y)) => Option::Some(y),
                (Option::None, Option::None) => Option::None,
            };
            (lo, hi)
        }
    }

    impl<A: ExactSizeIterator, B: ExactSizeIterator> ExactSizeIterator for Zip<A, B> {
        fn len(&self) -> usize {
            let la = ExactSizeIterator::len(&self.a);
            let lb = ExactSizeIterator::len(&self.b);
            if la < lb { la } else { lb }
        }
    }

    impl<A: DoubleEndedIterator + ExactSizeIterator, B: DoubleEndedIterator + ExactSizeIterator> DoubleEndedIterator for Zip<A, B> {
        fn next_back(&mut self) -> Option<(A::Item, B::Item)> {
            let mut la = ExactSizeIterator::len(&self.a);
            let mut lb = ExactSizeIterator::len(&self.b);
            while la > lb {
                let _ = self.a.next_back();
                la -= 1;
            }
            while lb > la {
                let _ = self.b.next_back();
                lb -= 1;
            }
            match (self.a.next_back(), self.b.next_back()) {
                (Option::Some(x), Option::Some(y)) => Option::Some((x, y)),
                _ => Option::None,
            }
        }
    }

    pub struct Take<I> {
        pub iter: I,
        pub n: usize,
    }

    pub struct Cycle<I> {
        pub orig: I,
        pub iter: I,
    }

    impl<I: crate::clone::Clone + Iterator> Iterator for Cycle<I> {
        type Item = I::Item;
        fn next(&mut self) -> Option<I::Item> {
            match self.iter.next() {
                Option::Some(x) => Option::Some(x),
                Option::None => {
                    self.iter = crate::clone::Clone::clone(&self.orig);
                    self.iter.next()
                }
            }
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            match self.orig.size_hint() {
                (0, Option::Some(0)) => (0, Option::Some(0)),
                (0, _) => (0, Option::None),
                _ => (usize::MAX, Option::None),
            }
        }
    }

    impl<I: Iterator> Iterator for Take<I> {
        type Item = I::Item;
        #[inline]
        fn next(&mut self) -> Option<I::Item> {
            if self.n == 0 {
                return Option::None;
            }
            self.n -= 1;
            self.iter.next()
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            let (lo, hi) = self.iter.size_hint();
            let lo2 = if lo < self.n { lo } else { self.n };
            let hi2 = match hi {
                Option::Some(h) => Option::Some(if h < self.n { h } else { self.n }),
                Option::None => Option::Some(self.n),
            };
            (lo2, hi2)
        }
    }

    impl<I: ExactSizeIterator> ExactSizeIterator for Take<I> {
        fn len(&self) -> usize {
            let l = ExactSizeIterator::len(&self.iter);
            if l < self.n { l } else { self.n }
        }
    }

    impl<I: DoubleEndedIterator + ExactSizeIterator> DoubleEndedIterator for Take<I> {
        fn next_back(&mut self) -> Option<I::Item> {
            if self.n == 0 {
                return Option::None;
            }
            let mut l = ExactSizeIterator::len(&self.iter);
            while l > self.n {
                let _ = self.iter.next_back();
                l -= 1;
            }
            self.n -= 1;
            self.iter.next_back()
        }
    }

    pub struct Skip<I> {
        pub iter: I,
        pub n: usize,
    }

    impl<I: Iterator> Iterator for Skip<I> {
        type Item = I::Item;
        #[inline]
        fn next(&mut self) -> Option<I::Item> {
            while self.n > 0 {
                self.n -= 1;
                match self.iter.next() {
                    Option::Some(_) => {}
                    Option::None => return Option::None,
                }
            }
            self.iter.next()
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            let (lo, hi) = self.iter.size_hint();
            let lo2 = if lo > self.n { lo - self.n } else { 0 };
            let hi2 = match hi {
                Option::Some(h) => Option::Some(if h > self.n { h - self.n } else { 0 }),
                Option::None => Option::None,
            };
            (lo2, hi2)
        }
    }

    impl<I: ExactSizeIterator> ExactSizeIterator for Skip<I> {
        fn len(&self) -> usize {
            let l = ExactSizeIterator::len(&self.iter);
            if l > self.n { l - self.n } else { 0 }
        }
    }

    impl<I: DoubleEndedIterator + ExactSizeIterator> DoubleEndedIterator for Skip<I> {
        fn next_back(&mut self) -> Option<I::Item> {
            if ExactSizeIterator::len(&self.iter) > self.n {
                self.iter.next_back()
            } else {
                Option::None
            }
        }
    }

    pub struct Chain<A, B> {
        pub a: A,
        pub b: B,
        pub a_done: bool,
        pub b_done: bool,
    }

    impl<I: crate::fmt::Debug, F> crate::fmt::Debug for Map<I, F> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_struct("Map").field("iter", &self.iter).finish()
        }
    }

    impl<I: crate::fmt::Debug, P> crate::fmt::Debug for Filter<I, P> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_struct("Filter").field("iter", &self.iter).finish()
        }
    }

    impl<I: crate::fmt::Debug, F> crate::fmt::Debug for FilterMap<I, F> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_struct("FilterMap").field("iter", &self.iter).finish()
        }
    }

    impl<I: crate::fmt::Debug, P> crate::fmt::Debug for MapWhile<I, P> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_struct("MapWhile").field("iter", &self.iter).finish()
        }
    }

    impl<I: crate::fmt::Debug, F> crate::fmt::Debug for Inspect<I, F> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_struct("Inspect").field("iter", &self.iter).finish()
        }
    }

    impl<I: crate::fmt::Debug, P> crate::fmt::Debug for TakeWhile<I, P> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_struct("TakeWhile").field("iter", &self.iter).finish()
        }
    }

    impl<I: crate::fmt::Debug, P> crate::fmt::Debug for SkipWhile<I, P> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_struct("SkipWhile").field("iter", &self.iter).finish()
        }
    }

    impl<I: crate::fmt::Debug> crate::fmt::Debug for Enumerate<I> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_struct("Enumerate").field("iter", &self.iter).finish()
        }
    }

    impl<I: crate::fmt::Debug> crate::fmt::Debug for Take<I> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_struct("Take").field("iter", &self.iter).finish()
        }
    }

    impl<I: crate::fmt::Debug> crate::fmt::Debug for Skip<I> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_struct("Skip").field("iter", &self.iter).finish()
        }
    }

    impl<I: crate::fmt::Debug> crate::fmt::Debug for Cloned<I> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_struct("Cloned").field("it", &self.iter).finish()
        }
    }

    impl<I: crate::fmt::Debug> crate::fmt::Debug for Copied<I> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_struct("Copied").field("it", &self.iter).finish()
        }
    }

    impl<I: crate::fmt::Debug> crate::fmt::Debug for Rev<I> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_struct("Rev").field("iter", &self.iter).finish()
        }
    }

    impl<I: crate::fmt::Debug> crate::fmt::Debug for Fuse<I> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_struct("Fuse").field("iter", &self.iter).finish()
        }
    }

    impl<I: crate::fmt::Debug> crate::fmt::Debug for StepBy<I> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_struct("StepBy").field("iter", &self.iter).finish()
        }
    }

    impl<I: crate::fmt::Debug> crate::fmt::Debug for Cycle<I> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_struct("Cycle").field("iter", &self.iter).finish()
        }
    }

    impl<A: crate::fmt::Debug, B: crate::fmt::Debug> crate::fmt::Debug for Zip<A, B> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_struct("Zip").field("a", &self.a).field("b", &self.b).finish()
        }
    }

    impl<I: Iterator + crate::fmt::Debug> crate::fmt::Debug for Peekable<I> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.debug_struct("Peekable").field("iter", &self.iter).finish()
        }
    }

    impl<A, B> crate::fmt::Debug for Chain<A, B> {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.write_str("Chain")
        }
    }

    pub struct TakeWhile<I, P> {
        pub iter: I,
        pub flag: bool,
        pub predicate: P,
    }

    impl<I: Iterator, P: FnMut(&I::Item) -> bool> Iterator for TakeWhile<I, P> {
        type Item = I::Item;
        fn next(&mut self) -> Option<I::Item> {
            if self.flag {
                return Option::None;
            }
            match self.iter.next() {
                Option::Some(x) => {
                    if (self.predicate)(&x) {
                        Option::Some(x)
                    } else {
                        self.flag = true;
                        Option::None
                    }
                }
                Option::None => Option::None,
            }
        }
    }

    pub struct SkipWhile<I, P> {
        pub iter: I,
        pub flag: bool,
        pub predicate: P,
    }

    impl<I: Iterator, P: FnMut(&I::Item) -> bool> Iterator for SkipWhile<I, P> {
        type Item = I::Item;
        fn next(&mut self) -> Option<I::Item> {
            if self.flag {
                return self.iter.next();
            }
            while let Option::Some(x) = self.iter.next() {
                if !(self.predicate)(&x) {
                    self.flag = true;
                    return Option::Some(x);
                }
            }
            self.flag = true;
            Option::None
        }
    }

    impl<T> IntoIterator for &[T] {
        type Item = &T;
        type IntoIter = crate::slice::SliceIter<T>;
        #[inline]
        fn into_iter(self) -> crate::slice::SliceIter<T> {
            crate::slice::iter(self)
        }
    }

    impl<T> IntoIterator for &mut [T] {
        type Item = &mut T;
        type IntoIter = crate::slice::SliceIterMut<T>;
        #[inline]
        fn into_iter(self) -> crate::slice::SliceIterMut<T> {
            crate::slice::iter_mut(self)
        }
    }

    impl<T, const N: usize> IntoIterator for &[T; N] {
        type Item = &T;
        type IntoIter = crate::slice::SliceIter<T>;
        #[inline]
        fn into_iter(self) -> crate::slice::SliceIter<T> {
            crate::slice::iter(self)
        }
    }

    impl<T, const N: usize> IntoIterator for &mut [T; N] {
        type Item = &mut T;
        type IntoIter = crate::slice::SliceIterMut<T>;
        #[inline]
        fn into_iter(self) -> crate::slice::SliceIterMut<T> {
            crate::slice::iter_mut(self)
        }
    }

    impl<I: Iterator + ?Sized> Iterator for &mut I {
        type Item = I::Item;
        #[inline]
        fn next(&mut self) -> Option<I::Item> {
            (**self).next()
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            (**self).size_hint()
        }
    }

    impl<I: DoubleEndedIterator + ?Sized> DoubleEndedIterator for &mut I {
        #[inline]
        fn next_back(&mut self) -> Option<I::Item> {
            (**self).next_back()
        }
    }

    impl<A: Iterator, B: Iterator<Item = A::Item>> Iterator for Chain<A, B> {
        type Item = A::Item;
        #[inline]
        fn next(&mut self) -> Option<A::Item> {
            if !self.a_done {
                match self.a.next() {
                    Option::Some(x) => return Option::Some(x),
                    Option::None => { self.a_done = true; }
                }
            }
            if self.b_done {
                Option::None
            } else {
                self.b.next()
            }
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            if self.a_done {
                if self.b_done { (0, Option::Some(0)) } else { self.b.size_hint() }
            } else if self.b_done {
                self.a.size_hint()
            } else {
                let (al, _) = self.a.size_hint();
                let (bl, _) = self.b.size_hint();
                (al.saturating_add(bl), Option::None)
            }
        }
    }

    impl<A: DoubleEndedIterator, B: DoubleEndedIterator<Item = A::Item>> DoubleEndedIterator for Chain<A, B> {
        #[inline]
        fn next_back(&mut self) -> Option<A::Item> {
            if !self.b_done {
                match self.b.next_back() {
                    Option::Some(x) => return Option::Some(x),
                    Option::None => { self.b_done = true; }
                }
            }
            if self.a_done {
                Option::None
            } else {
                self.a.next_back()
            }
        }
    }

    #[derive(crate::clone::Clone)]
    pub struct Rev<I> {
        pub iter: I,
    }

    impl<I: DoubleEndedIterator> Iterator for Rev<I> {
        type Item = I::Item;
        #[inline]
        fn next(&mut self) -> Option<I::Item> {
            self.iter.next_back()
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.iter.size_hint()
        }
    }

    impl<I: DoubleEndedIterator> DoubleEndedIterator for Rev<I> {
        #[inline]
        fn next_back(&mut self) -> Option<I::Item> {
            self.iter.next()
        }
    }

    impl<I: DoubleEndedIterator + ExactSizeIterator> ExactSizeIterator for Rev<I> {
        #[inline]
        fn len(&self) -> usize {
            ExactSizeIterator::len(&self.iter)
        }
    }

    #[derive(crate::clone::Clone)]
    pub struct Fuse<I> {
        pub iter: I,
        pub done: bool,
    }

    impl<I: Iterator> Iterator for Fuse<I> {
        type Item = I::Item;
        #[inline]
        fn next(&mut self) -> Option<I::Item> {
            if self.done {
                return Option::None;
            }
            match self.iter.next() {
                Option::Some(x) => Option::Some(x),
                Option::None => {
                    self.done = true;
                    Option::None
                }
            }
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            if self.done {
                (0, Option::Some(0))
            } else {
                self.iter.size_hint()
            }
        }
    }

    impl<I: ExactSizeIterator> ExactSizeIterator for Fuse<I> {
        fn len(&self) -> usize {
            if self.done {
                0
            } else {
                ExactSizeIterator::len(&self.iter)
            }
        }
    }

    impl<I: DoubleEndedIterator> DoubleEndedIterator for Fuse<I> {
        fn next_back(&mut self) -> Option<I::Item> {
            if self.done {
                return Option::None;
            }
            match self.iter.next_back() {
                Option::Some(x) => Option::Some(x),
                Option::None => {
                    self.done = true;
                    Option::None
                }
            }
        }
    }

    pub struct StepBy<I> {
        pub iter: I,
        pub step: usize,
        pub first_take: bool,
    }

    impl<I: Iterator> Iterator for StepBy<I> {
        type Item = I::Item;
        fn next(&mut self) -> Option<I::Item> {
            if self.first_take {
                self.first_take = false;
                return self.iter.next();
            }
            self.iter.nth(self.step - 1)
        }
    }

    #[derive(crate::clone::Clone)]
    pub struct Once<T> {
        pub inner: Option<T>,
    }

    impl<T> Iterator for Once<T> {
        type Item = T;
        #[inline]
        fn next(&mut self) -> Option<T> {
            self.inner.take()
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            let n = if self.inner.is_some() { 1 } else { 0 };
            (n, Option::Some(n))
        }
    }

    impl<T> DoubleEndedIterator for Once<T> {
        #[inline]
        fn next_back(&mut self) -> Option<T> {
            self.inner.take()
        }
    }

    impl<T> ExactSizeIterator for Once<T> {
        #[inline]
        fn len(&self) -> usize {
            if self.inner.is_some() { 1 } else { 0 }
        }
    }

    #[inline]
    pub fn once<T>(value: T) -> Once<T> {
        Once { inner: Option::Some(value) }
    }

    pub struct OnceWith<F> {
        pub make: Option<F>,
    }

    impl<A, F: crate::ops::FnOnce() -> A> Iterator for OnceWith<F> {
        type Item = A;
        #[inline]
        fn next(&mut self) -> Option<A> {
            match self.make.take() {
                Option::Some(f) => Option::Some(f()),
                Option::None => Option::None,
            }
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            let n = if self.make.is_some() { 1 } else { 0 };
            (n, Option::Some(n))
        }
    }

    impl<A, F: crate::ops::FnOnce() -> A> DoubleEndedIterator for OnceWith<F> {
        #[inline]
        fn next_back(&mut self) -> Option<A> {
            self.next()
        }
    }

    impl<A, F: crate::ops::FnOnce() -> A> ExactSizeIterator for OnceWith<F> {
        #[inline]
        fn len(&self) -> usize {
            if self.make.is_some() { 1 } else { 0 }
        }
    }

    #[inline]
    pub fn once_with<A, F: crate::ops::FnOnce() -> A>(make: F) -> OnceWith<F> {
        OnceWith { make: Option::Some(make) }
    }

    pub struct Empty<T> {
        pub __m: crate::marker::PhantomData<T>,
    }

    impl<T> Iterator for Empty<T> {
        type Item = T;
        #[inline]
        fn next(&mut self) -> Option<T> {
            Option::None
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            (0, Option::Some(0))
        }
    }

    impl<T> ExactSizeIterator for Empty<T> {
        #[inline]
        fn len(&self) -> usize {
            0
        }
    }

    impl<T> DoubleEndedIterator for Empty<T> {
        fn next_back(&mut self) -> Option<T> {
            Option::None
        }
    }


    impl<T> crate::clone::Clone for Empty<T> {
        fn clone(&self) -> Empty<T> {
            Empty { __m: crate::marker::PhantomData }
        }
    }

    pub const fn empty<T>() -> Empty<T> {
        Empty { __m: crate::marker::PhantomData }
    }

    pub struct Repeat<T> {
        pub element: T,
    }

    impl<T: crate::clone::Clone> Iterator for Repeat<T> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            Option::Some(self.element.clone())
        }
    }

    pub fn repeat<T: crate::clone::Clone>(elt: T) -> Repeat<T> {
        Repeat { element: elt }
    }

    pub struct RepeatN<T> {
        pub element: Option<T>,
        pub count: usize,
    }

    impl<T: crate::clone::Clone> crate::clone::Clone for RepeatN<T> {
        fn clone(&self) -> RepeatN<T> {
            RepeatN {
                element: self.element.clone(),
                count: self.count,
            }
        }
    }

    impl<T: crate::clone::Clone> Iterator for RepeatN<T> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            if self.count == 0 {
                return Option::None;
            }
            self.count -= 1;
            if self.count == 0 {
                self.element.take()
            } else {
                match &self.element {
                    Option::Some(v) => Option::Some(v.clone()),
                    Option::None => Option::None,
                }
            }
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            (self.count, Option::Some(self.count))
        }
    }

    impl<T: crate::clone::Clone> DoubleEndedIterator for RepeatN<T> {
        fn next_back(&mut self) -> Option<T> {
            self.next()
        }
    }

    impl<T: crate::clone::Clone> ExactSizeIterator for RepeatN<T> {
        fn len(&self) -> usize {
            self.count
        }
    }

    pub fn repeat_n<T: crate::clone::Clone>(element: T, count: usize) -> RepeatN<T> {
        RepeatN {
            element: if count == 0 { Option::None } else { Option::Some(element) },
            count,
        }
    }

    pub struct RepeatWith<F> {
        pub repeater: F,
    }

    impl<A, F: FnMut() -> A> Iterator for RepeatWith<F> {
        type Item = A;
        fn next(&mut self) -> Option<A> {
            Option::Some((self.repeater)())
        }
    }

    #[diagnostic::on_unimplemented(message = "`std::ops::Range<{Self}>` is not an iterator")]
    pub trait Step: crate::clone::Clone + crate::cmp::PartialOrd + crate::marker::Sized {
        fn steps_between(start: &Self, end: &Self) -> (usize, Option<usize>);
        fn forward_checked(start: Self, count: usize) -> Option<Self>;
        fn backward_checked(start: Self, count: usize) -> Option<Self>;
        fn forward_overflowing(start: Self, count: usize) -> (Self, bool) {
            match Self::forward_checked(start.clone(), count) {
                Option::Some(v) => (v, false),
                Option::None => (start, true),
            }
        }
        fn forward(start: Self, count: usize) -> Self {
            Self::forward_checked(start, count).expect("Step::forward overflow")
        }
        unsafe fn forward_unchecked(start: Self, count: usize) -> Self {
            Self::forward(start, count)
        }
        fn backward_overflowing(start: Self, count: usize) -> (Self, bool) {
            match Self::backward_checked(start.clone(), count) {
                Option::Some(v) => (v, false),
                Option::None => (start, true),
            }
        }
        fn backward(start: Self, count: usize) -> Self {
            Self::backward_checked(start, count).expect("Step::backward overflow")
        }
        unsafe fn backward_unchecked(start: Self, count: usize) -> Self {
            Self::backward(start, count)
        }
    }
    macro_rules! __impl_step_unsigned {
        ($($t:ty),* $(,)?) => {$(
            impl Step for $t {
                #[inline]
                fn steps_between(start: &$t, end: &$t) -> (usize, Option<usize>) {
                    if *start <= *end {
                        let diff = (*end - *start) as u128;
                        if diff <= (usize::MAX as u128) {
                            (diff as usize, Option::Some(diff as usize))
                        } else {
                            (usize::MAX, Option::None)
                        }
                    } else {
                        (0, Option::None)
                    }
                }
                #[inline]
                fn forward(start: $t, count: usize) -> $t {
                    if Self::forward_checked(start, count).is_none() {
                        let _ = <$t>::MAX + 1;
                    }
                    start.wrapping_add(count as $t)
                }
                #[inline]
                unsafe fn forward_unchecked(start: $t, count: usize) -> $t {
                    start.wrapping_add(count as $t)
                }
                #[inline]
                fn backward(start: $t, count: usize) -> $t {
                    if Self::backward_checked(start, count).is_none() {
                        let _ = <$t>::MIN - 1;
                    }
                    start.wrapping_sub(count as $t)
                }
                #[inline]
                unsafe fn backward_unchecked(start: $t, count: usize) -> $t {
                    start.wrapping_sub(count as $t)
                }
                #[inline]
                fn forward_checked(start: $t, count: usize) -> Option<$t> {
                    if (count as u128) <= (<$t>::MAX as u128) {
                        start.checked_add(count as $t)
                    } else {
                        Option::None
                    }
                }
                #[inline]
                fn backward_checked(start: $t, count: usize) -> Option<$t> {
                    if (count as u128) <= (<$t>::MAX as u128) {
                        start.checked_sub(count as $t)
                    } else {
                        Option::None
                    }
                }
            }
        )*};
    }
    macro_rules! __impl_step_signed {
        ($($t:ty),* $(,)?) => {$(
            impl Step for $t {
                #[inline]
                fn steps_between(start: &$t, end: &$t) -> (usize, Option<usize>) {
                    if *start <= *end {
                        let diff = ((*end as i128) - (*start as i128)) as u128;
                        if diff <= (usize::MAX as u128) {
                            (diff as usize, Option::Some(diff as usize))
                        } else {
                            (usize::MAX, Option::None)
                        }
                    } else {
                        (0, Option::None)
                    }
                }
                #[inline]
                fn forward(start: $t, count: usize) -> $t {
                    if Self::forward_checked(start, count).is_none() {
                        let _ = <$t>::MAX + 1;
                    }
                    start.wrapping_add(count as $t)
                }
                #[inline]
                unsafe fn forward_unchecked(start: $t, count: usize) -> $t {
                    start.wrapping_add(count as $t)
                }
                #[inline]
                fn backward(start: $t, count: usize) -> $t {
                    if Self::backward_checked(start, count).is_none() {
                        let _ = <$t>::MIN - 1;
                    }
                    start.wrapping_sub(count as $t)
                }
                #[inline]
                unsafe fn backward_unchecked(start: $t, count: usize) -> $t {
                    start.wrapping_sub(count as $t)
                }
                #[inline]
                fn forward_checked(start: $t, count: usize) -> Option<$t> {
                    let res = (start as i128) + (count as i128);
                    if res >= (<$t>::MIN as i128) && res <= (<$t>::MAX as i128) {
                        Option::Some(res as $t)
                    } else {
                        Option::None
                    }
                }
                #[inline]
                fn backward_checked(start: $t, count: usize) -> Option<$t> {
                    let res = (start as i128) - (count as i128);
                    if res >= (<$t>::MIN as i128) && res <= (<$t>::MAX as i128) {
                        Option::Some(res as $t)
                    } else {
                        Option::None
                    }
                }
            }
        )*};
    }
    __impl_step_unsigned!(u8, u16, u32, u64, u128, usize);
    __impl_step_signed!(i8, i16, i32, i64, i128, isize);

    const impl Step for char {
        #[inline]
        fn steps_between(start: &char, end: &char) -> (usize, Option<usize>) {
            let (start, end) = (*start as u32, *end as u32);
            if start > end {
                return (0, Option::None);
            }
            // The surrogates 0xD800..0xE000 are not characters.
            let gap = if start < 0xD800 && 0xE000 <= end { 0x800 } else { 0 };
            let steps = (end - start - gap) as usize;
            (steps, Option::Some(steps))
        }
        #[inline]
        fn forward_checked(start: char, count: usize) -> Option<char> {
            let start = start as u32;
            let mut res = u32::forward_checked(start, count)?;
            if start < 0xD800 && 0xD800 <= res {
                res = u32::forward_checked(res, 0x800)?;
            }
            crate::char::from_u32(res)
        }
        #[inline]
        fn backward_checked(start: char, count: usize) -> Option<char> {
            let start = start as u32;
            let mut res = u32::backward_checked(start, count)?;
            if start >= 0xE000 && 0xE000 > res {
                res = u32::backward_checked(res, 0x800)?;
            }
            crate::char::from_u32(res)
        }
    }

    pub fn repeat_with<A, F: FnMut() -> A>(repeater: F) -> RepeatWith<F> {
        RepeatWith { repeater }
    }
}

