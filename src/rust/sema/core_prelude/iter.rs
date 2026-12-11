pub mod iter {
    use crate::option::Option;

    pub trait Iterator {
        type Item;
        fn next(&mut self) -> Option<Self::Item>;

        fn size_hint(&self) -> (usize, Option<usize>) {
            (0, Option::None)
        }

        fn map<B, F: FnMut(Self::Item) -> B>(self, f: F) -> Map<Self, F, B> {
            Map { iter: self, f, __m: crate::marker::PhantomData }
        }

        fn filter<P: FnMut(&Self::Item) -> bool>(self, predicate: P) -> Filter<Self, P> {
            Filter { iter: self, predicate }
        }

        fn filter_map<B, F: FnMut(Self::Item) -> Option<B>>(self, f: F) -> FilterMap<Self, F, B> {
            FilterMap { iter: self, f, __m: crate::marker::PhantomData }
        }

        fn flatten(self) -> Flatten<Self, <Self::Item as IntoIterator>::IntoIter>
        where
            Self::Item: IntoIterator,
        {
            Flatten { iter: self, frontiter: Option::None }
        }

        fn flat_map<U: IntoIterator, F: FnMut(Self::Item) -> U>(self, f: F) -> Flatten<Map<Self, F, U>, U::IntoIter> {
            Flatten { iter: self.map(f), frontiter: Option::None }
        }

        fn enumerate(self) -> Enumerate<Self> {
            Enumerate { iter: self, count: 0 }
        }

        fn zip<U: IntoIterator>(self, other: U) -> Zip<Self, U::IntoIter> {
            Zip { a: self, b: other.into_iter() }
        }

        fn take(self, n: usize) -> Take<Self> {
            Take { iter: self, n }
        }

        fn take_while<P: FnMut(&Self::Item) -> bool>(self, predicate: P) -> TakeWhile<Self, P> {
            TakeWhile { iter: self, flag: false, predicate }
        }

        fn skip(self, n: usize) -> Skip<Self> {
            Skip { iter: self, n }
        }

        fn skip_while<P: FnMut(&Self::Item) -> bool>(self, predicate: P) -> SkipWhile<Self, P> {
            SkipWhile { iter: self, flag: false, predicate }
        }

        fn chain<U: IntoIterator<Item = Self::Item>>(self, other: U) -> Chain<Self, U::IntoIter> {
            Chain { a: self, b: other.into_iter(), a_done: false }
        }

        fn rev(self) -> Rev<Self> {
            Rev { iter: self }
        }

        fn fuse(self) -> Fuse<Self> {
            Fuse { iter: self, done: false }
        }

        fn step_by(self, step: usize) -> StepBy<Self> {
            StepBy { iter: self, step, first_take: true }
        }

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
                    crate::ops::ControlFlow::Break(r) => return crate::ops::Try::from_residual(r),
                }
            }
            crate::ops::Try::from_output(init)
        }

        fn for_each<F: FnMut(Self::Item)>(mut self, mut f: F) {
            while let Option::Some(x) = self.next() {
                f(x);
            }
        }

        fn try_for_each<E, F: FnMut(Self::Item) -> crate::result::Result<(), E>>(
            &mut self,
            mut f: F,
        ) -> crate::result::Result<(), E> {
            while let Option::Some(x) = self.next() {
                match f(x) {
                    crate::result::Result::Ok(()) => {}
                    crate::result::Result::Err(e) => return crate::result::Result::Err(e),
                }
            }
            crate::result::Result::Ok(())
        }

        fn try_fold<B, E, F: FnMut(B, Self::Item) -> crate::result::Result<B, E>>(
            &mut self,
            mut acc: B,
            mut f: F,
        ) -> crate::result::Result<B, E> {
            while let Option::Some(x) = self.next() {
                match f(acc, x) {
                    crate::result::Result::Ok(next) => {
                        acc = next;
                    }
                    crate::result::Result::Err(e) => return crate::result::Result::Err(e),
                }
            }
            crate::result::Result::Ok(acc)
        }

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

        fn any<F: FnMut(Self::Item) -> bool>(&mut self, mut f: F) -> bool {
            while let Option::Some(x) = self.next() {
                if f(x) {
                    return true;
                }
            }
            false
        }

        fn all<F: FnMut(Self::Item) -> bool>(&mut self, mut f: F) -> bool {
            while let Option::Some(x) = self.next() {
                if !f(x) {
                    return false;
                }
            }
            true
        }

        fn find<P: FnMut(&Self::Item) -> bool>(&mut self, mut predicate: P) -> Option<Self::Item> {
            while let Option::Some(x) = self.next() {
                if predicate(&x) {
                    return Option::Some(x);
                }
            }
            Option::None
        }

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

        fn collect<B: FromIterator<Self::Item>>(self) -> B {
            <B as FromIterator<Self::Item>>::from_iter(self)
        }

        fn sum<S: Sum<Self::Item>>(self) -> S {
            S::sum(self)
        }

        fn product<P: Product<Self::Item>>(self) -> P {
            P::product(self)
        }

        fn cloned<T: crate::clone::Clone>(self) -> Cloned<Self, T> {
            Cloned { iter: self, __m: crate::marker::PhantomData }
        }

        fn copied<T: crate::marker::Copy>(self) -> Copied<Self, T> {
            Copied { iter: self, __m: crate::marker::PhantomData }
        }

        fn by_ref(&mut self) -> &mut Self {
            self
        }

        fn peekable(self) -> Peekable<Self> {
            Peekable { iter: self, peeked: Option::None }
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

    pub struct Cloned<I, T> {
        pub iter: I,
        pub __m: crate::marker::PhantomData<T>,
    }

    impl<I: crate::clone::Clone, T> crate::clone::Clone for Cloned<I, T> {
        fn clone(&self) -> Cloned<I, T> {
            Cloned {
                iter: <I as crate::clone::Clone>::clone(&self.iter),
                __m: crate::marker::PhantomData,
            }
        }
    }

    impl<I: Iterator<Item = &T>, T: crate::clone::Clone> Iterator for Cloned<I, T> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            match self.iter.next() {
                Option::Some(r) => Option::Some(crate::clone::Clone::clone(r)),
                Option::None => Option::None,
            }
        }
    }

    pub struct Copied<I, T> {
        pub iter: I,
        pub __m: crate::marker::PhantomData<T>,
    }

    impl<I: crate::clone::Clone, T> crate::clone::Clone for Copied<I, T> {
        fn clone(&self) -> Copied<I, T> {
            Copied {
                iter: <I as crate::clone::Clone>::clone(&self.iter),
                __m: crate::marker::PhantomData,
            }
        }
    }

    impl<I: Iterator<Item = &T>, T: crate::marker::Copy> Iterator for Copied<I, T> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            match self.iter.next() {
                Option::Some(r) => Option::Some(*r),
                Option::None => Option::None,
            }
        }
    }

    pub struct Peekable<I: Iterator> {
        pub iter: I,
        pub peeked: Option<Option<I::Item>>,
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

    pub trait IntoIterator {
        type Item;
        type IntoIter;
        fn into_iter(self) -> Self::IntoIter;
    }

    impl<I: Iterator> IntoIterator for I {
        type Item = I::Item;
        type IntoIter = I;
        fn into_iter(self) -> I {
            self
        }
    }

    pub trait DoubleEndedIterator: Iterator {
        fn next_back(&mut self) -> Option<Self::Item>;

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
            0
        }
    }
    impl<I: ExactSizeIterator> ExactSizeIterator for &mut I {
        fn len(&self) -> usize {
            <I as ExactSizeIterator>::len(*self)
        }
    }
    pub trait FusedIterator: Iterator {}

    pub trait Extend<A> {
        fn extend<T: IntoIterator<Item = A>>(&mut self, iter: T);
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

    pub trait Sum<A = Self> {
        fn sum<I: Iterator<Item = A>>(iter: I) -> Self;
    }

    pub trait Product<A = Self> {
        fn product<I: Iterator<Item = A>>(iter: I) -> Self;
    }

    macro_rules! impl_sum_prod_int {
        ($($t:ty),*) => {
            $(
                impl Sum<$t> for $t {
                    fn sum<I: Iterator<Item = $t>>(mut iter: I) -> $t {
                        let mut acc: $t = 0;
                        while let Option::Some(x) = iter.next() {
                            acc = acc + x;
                        }
                        acc
                    }
                }
                impl Sum<&$t> for $t {
                    fn sum<I: Iterator<Item = &$t>>(mut iter: I) -> $t {
                        let mut acc: $t = 0;
                        while let Option::Some(x) = iter.next() {
                            acc = acc + *x;
                        }
                        acc
                    }
                }
                impl Product<$t> for $t {
                    fn product<I: Iterator<Item = $t>>(mut iter: I) -> $t {
                        let mut acc: $t = 1;
                        while let Option::Some(x) = iter.next() {
                            acc = acc * x;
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
    impl Sum<f64> for f64 {
        fn sum<I: Iterator<Item = f64>>(mut iter: I) -> f64 {
            let mut acc: f64 = 0.0;
            while let Option::Some(x) = iter.next() { acc = acc + x; }
            acc
        }
    }

    pub struct Map<I, F, B> {
        pub iter: I,
        pub f: F,
        pub __m: crate::marker::PhantomData<B>,
    }

    impl<I: Iterator, F: FnMut(I::Item) -> B, B> Iterator for Map<I, F, B> {
        type Item = B;
        fn next(&mut self) -> Option<B> {
            match self.iter.next() {
                Option::Some(x) => Option::Some((self.f)(x)),
                Option::None => Option::None,
            }
        }
    }

    impl<I: DoubleEndedIterator, F: FnMut(I::Item) -> B, B> DoubleEndedIterator for Map<I, F, B> {
        fn next_back(&mut self) -> Option<B> {
            match self.iter.next_back() {
                Option::Some(x) => Option::Some((self.f)(x)),
                Option::None => Option::None,
            }
        }
    }

    pub struct Filter<I, P> {
        pub iter: I,
        pub predicate: P,
    }

    impl<I: Iterator, P: FnMut(&I::Item) -> bool> Iterator for Filter<I, P> {
        type Item = I::Item;
        fn next(&mut self) -> Option<I::Item> {
            while let Option::Some(x) = self.iter.next() {
                if (self.predicate)(&x) {
                    return Option::Some(x);
                }
            }
            Option::None
        }
    }

    pub struct FilterMap<I, F, B> {
        pub iter: I,
        pub f: F,
        pub __m: crate::marker::PhantomData<B>,
    }

    impl<I: Iterator, F: FnMut(I::Item) -> Option<B>, B> Iterator for FilterMap<I, F, B> {
        type Item = B;
        fn next(&mut self) -> Option<B> {
            while let Option::Some(x) = self.iter.next() {
                if let Option::Some(y) = (self.f)(x) {
                    return Option::Some(y);
                }
            }
            Option::None
        }
    }

    pub struct Flatten<I, U> {
        pub iter: I,
        pub frontiter: Option<U>,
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
    }

    pub struct Zip<A, B> {
        pub a: A,
        pub b: B,
    }

    impl<A: Iterator, B: Iterator> Iterator for Zip<A, B> {
        type Item = (A::Item, B::Item);
        fn next(&mut self) -> Option<(A::Item, B::Item)> {
            match self.a.next() {
                Option::Some(x) => match self.b.next() {
                    Option::Some(y) => Option::Some((x, y)),
                    Option::None => Option::None,
                },
                Option::None => Option::None,
            }
        }
    }

    impl<A: ExactSizeIterator, B: ExactSizeIterator> ExactSizeIterator for Zip<A, B> {
        fn len(&self) -> usize {
            let la = ExactSizeIterator::len(&self.a);
            let lb = ExactSizeIterator::len(&self.b);
            if la < lb { la } else { lb }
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
    }

    impl<I: Iterator> Iterator for Take<I> {
        type Item = I::Item;
        fn next(&mut self) -> Option<I::Item> {
            if self.n == 0 {
                return Option::None;
            }
            self.n -= 1;
            self.iter.next()
        }
    }

    pub struct Skip<I> {
        pub iter: I,
        pub n: usize,
    }

    impl<I: Iterator> Iterator for Skip<I> {
        type Item = I::Item;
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
    }

    pub struct Chain<A, B> {
        pub a: A,
        pub b: B,
        pub a_done: bool,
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
        fn into_iter(self) -> crate::slice::SliceIter<T> {
            crate::slice::iter(self)
        }
    }

    impl<T> IntoIterator for &mut [T] {
        type Item = &mut T;
        type IntoIter = crate::slice::SliceIterMut<T>;
        fn into_iter(self) -> crate::slice::SliceIterMut<T> {
            crate::slice::iter_mut(self)
        }
    }

    impl<T, const N: usize> IntoIterator for &[T; N] {
        type Item = &T;
        type IntoIter = crate::slice::SliceIter<T>;
        fn into_iter(self) -> crate::slice::SliceIter<T> {
            crate::slice::iter(self)
        }
    }

    impl<T, const N: usize> IntoIterator for &mut [T; N] {
        type Item = &mut T;
        type IntoIter = crate::slice::SliceIterMut<T>;
        fn into_iter(self) -> crate::slice::SliceIterMut<T> {
            crate::slice::iter_mut(self)
        }
    }

    impl<I: Iterator> Iterator for &mut I {
        type Item = I::Item;
        fn next(&mut self) -> Option<I::Item> {
            (**self).next()
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            (**self).size_hint()
        }
    }

    impl<I: DoubleEndedIterator> DoubleEndedIterator for &mut I {
        fn next_back(&mut self) -> Option<I::Item> {
            (**self).next_back()
        }
    }

    impl<A: Iterator, B: Iterator<Item = A::Item>> Iterator for Chain<A, B> {
        type Item = A::Item;
        fn next(&mut self) -> Option<A::Item> {
            if !self.a_done {
                match self.a.next() {
                    Option::Some(x) => return Option::Some(x),
                    Option::None => { self.a_done = true; }
                }
            }
            self.b.next()
        }
    }

    pub struct Rev<I> {
        pub iter: I,
    }

    impl<I: DoubleEndedIterator> Iterator for Rev<I> {
        type Item = I::Item;
        fn next(&mut self) -> Option<I::Item> {
            self.iter.next_back()
        }
    }

    impl<I: DoubleEndedIterator> DoubleEndedIterator for Rev<I> {
        fn next_back(&mut self) -> Option<I::Item> {
            self.iter.next()
        }
    }

    pub struct Fuse<I> {
        pub iter: I,
        pub done: bool,
    }

    impl<I: Iterator> Iterator for Fuse<I> {
        type Item = I::Item;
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
            let mut skip = if self.step > 0 { self.step - 1 } else { 0 };
            while skip > 0 {
                skip -= 1;
                match self.iter.next() {
                    Option::Some(_) => {}
                    Option::None => return Option::None,
                }
            }
            self.iter.next()
        }
    }

    pub struct Once<T> {
        pub inner: Option<T>,
    }

    impl<T> Iterator for Once<T> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            self.inner.take()
        }
    }

    pub fn once<T>(value: T) -> Once<T> {
        Once { inner: Option::Some(value) }
    }

    pub struct Empty<T> {
        pub __m: crate::marker::PhantomData<T>,
    }

    impl<T> Iterator for Empty<T> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            Option::None
        }
    }

    impl<T> DoubleEndedIterator for Empty<T> {
        fn next_back(&mut self) -> Option<T> {
            Option::None
        }
    }

    impl<T> ExactSizeIterator for Empty<T> {
        fn len(&self) -> usize {
            0
        }
    }

    impl<T> crate::clone::Clone for Empty<T> {
        fn clone(&self) -> Empty<T> {
            Empty { __m: crate::marker::PhantomData }
        }
    }

    pub fn empty<T>() -> Empty<T> {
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

    pub struct RepeatWith<F> {
        pub repeater: F,
    }

    impl<A, F: FnMut() -> A> Iterator for RepeatWith<F> {
        type Item = A;
        fn next(&mut self) -> Option<A> {
            Option::Some((self.repeater)())
        }
    }

    pub fn repeat_with<A, F: FnMut() -> A>(repeater: F) -> RepeatWith<F> {
        RepeatWith { repeater }
    }
}

