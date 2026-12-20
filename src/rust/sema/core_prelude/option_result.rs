pub mod option {
    pub enum Option<T> {
        None,
        Some(T),
    }

    impl<T> Option<T> {
        #[inline]
        pub const fn is_some(&self) -> bool {
            match self {
                Option::Some(_) => true,
                Option::None => false,
            }
        }

        #[inline]
        pub const fn is_none(&self) -> bool {
            match self {
                Option::Some(_) => false,
                Option::None => true,
            }
        }

        #[inline]
        pub const fn as_ref(&self) -> Option<&T> {
            match self {
                Option::Some(v) => Option::Some(v),
                Option::None => Option::None,
            }
        }

        #[inline]
        pub fn as_mut(&mut self) -> Option<&mut T> {
            match self {
                Option::Some(v) => Option::Some(v),
                Option::None => Option::None,
            }
        }

        #[inline]
        pub fn as_slice(&self) -> &[T] {
            match self {
                Option::Some(v) => crate::slice::from_ref(v),
                Option::None => &[],
            }
        }

        #[inline]
        pub fn as_mut_slice(&mut self) -> &mut [T] {
            match self {
                Option::Some(v) => crate::slice::from_mut(v),
                Option::None => &mut [],
            }
        }

        #[inline]
        pub const fn unwrap(self) -> T {
            match self {
                Option::Some(v) => v,
                Option::None => panic!("called `Option::unwrap()` on a `None` value"),
            }
        }

        #[inline]
        pub const fn expect(self, msg: &str) -> T {
            match self {
                Option::Some(v) => v,
                Option::None => panic!("{}", msg),
            }
        }

        #[inline]
        pub const unsafe fn unwrap_unchecked(self) -> T {
            match self {
                Option::Some(v) => v,
                Option::None => panic!("called `Option::unwrap_unchecked()` on a `None` value"),
            }
        }

        #[inline]
        pub const fn unwrap_or(self, default: T) -> T {
            match self {
                Option::Some(v) => v,
                Option::None => default,
            }
        }

        #[inline]
        pub fn unwrap_or_else<F: FnOnce() -> T>(self, f: F) -> T {
            match self {
                Option::Some(v) => v,
                Option::None => f(),
            }
        }

        #[inline]
        pub fn unwrap_or_default(self) -> T
        where
            T: crate::default::Default,
        {
            match self {
                Option::Some(v) => v,
                Option::None => T::default(),
            }
        }

        #[inline]
        pub fn inspect<F: FnOnce(&T)>(self, f: F) -> Option<T> {
            if let Option::Some(ref v) = self {
                f(v);
            }
            self
        }

        #[inline]
        pub fn map<U, F: FnOnce(T) -> U>(self, f: F) -> Option<U> {
            match self {
                Option::Some(v) => Option::Some(f(v)),
                Option::None => Option::None,
            }
        }

        #[inline]
        pub fn map_or<U, F: FnOnce(T) -> U>(self, default: U, f: F) -> U {
            match self {
                Option::Some(v) => f(v),
                Option::None => default,
            }
        }

        #[inline]
        pub fn map_or_else<U, D: FnOnce() -> U, F: FnOnce(T) -> U>(self, default: D, f: F) -> U {
            match self {
                Option::Some(v) => f(v),
                Option::None => default(),
            }
        }

        #[inline]
        pub fn map_or_default<U: crate::default::Default, F: FnOnce(T) -> U>(self, f: F) -> U {
            match self {
                Option::Some(v) => f(v),
                Option::None => U::default(),
            }
        }

        #[inline]
        pub fn and<U>(self, optb: Option<U>) -> Option<U> {
            match self {
                Option::Some(_) => optb,
                Option::None => Option::None,
            }
        }

        #[inline]
        pub fn xor(self, optb: Option<T>) -> Option<T> {
            match (self, optb) {
                (Option::Some(a), Option::None) => Option::Some(a),
                (Option::None, Option::Some(b)) => Option::Some(b),
                _ => Option::None,
            }
        }

        #[inline]
        pub fn and_then<U, F: FnOnce(T) -> Option<U>>(self, f: F) -> Option<U> {
            match self {
                Option::Some(v) => f(v),
                Option::None => Option::None,
            }
        }

        #[inline]
        pub fn zip<U>(self, other: Option<U>) -> Option<(T, U)> {
            match (self, other) {
                (Option::Some(a), Option::Some(b)) => Option::Some((a, b)),
                _ => Option::None,
            }
        }

        #[inline]
        pub fn zip_with<U, F: FnOnce(T, U) -> R, R>(self, other: Option<U>, f: F) -> Option<R> {
            match (self, other) {
                (Option::Some(a), Option::Some(b)) => Option::Some(f(a, b)),
                _ => Option::None,
            }
        }

        #[inline]
        pub fn ok_or<E>(self, err: E) -> crate::result::Result<T, E> {
            match self {
                Option::Some(v) => crate::result::Result::Ok(v),
                Option::None => crate::result::Result::Err(err),
            }
        }

        #[inline]
        pub fn ok_or_else<E, F: FnOnce() -> E>(self, err: F) -> crate::result::Result<T, E> {
            match self {
                Option::Some(v) => crate::result::Result::Ok(v),
                Option::None => crate::result::Result::Err(err()),
            }
        }

        #[inline]
        pub fn take(&mut self) -> Option<T> {
            crate::mem::replace(self, Option::None)
        }

        #[inline]
        pub fn take_if<P: crate::ops::FnOnce(&mut T) -> bool>(&mut self, predicate: P) -> Option<T> {
            let take = match self {
                Option::Some(v) => predicate(v),
                Option::None => false,
            };
            if take {
                self.take()
            } else {
                Option::None
            }
        }

        #[inline]
        pub fn replace(&mut self, value: T) -> Option<T> {
            crate::mem::replace(self, Option::Some(value))
        }

        #[inline]
        pub fn insert(&mut self, value: T) -> &mut T {
            *self = Option::Some(value);
            match self {
                Option::Some(v) => v,
                Option::None => unreachable!(),
            }
        }

        #[inline]
        pub fn get_or_insert(&mut self, value: T) -> &mut T {
            if self.is_none() {
                *self = Option::Some(value);
            }
            match self {
                Option::Some(v) => v,
                Option::None => unreachable!(),
            }
        }

        #[inline]
        pub fn get_or_insert_with<F: FnOnce() -> T>(&mut self, f: F) -> &mut T {
            if self.is_none() {
                *self = Option::Some(f());
            }
            match self {
                Option::Some(v) => v,
                Option::None => unreachable!(),
            }
        }

        #[inline]
        pub fn get_or_insert_default(&mut self) -> &mut T
        where
            T: crate::default::Default,
        {
            self.get_or_insert_with(T::default)
        }

        #[inline]
        pub fn filter<P: FnOnce(&T) -> bool>(self, predicate: P) -> Option<T> {
            match self {
                Option::Some(v) => {
                    if predicate(&v) {
                        Option::Some(v)
                    } else {
                        Option::None
                    }
                }
                Option::None => Option::None,
            }
        }

        #[inline]
        pub const fn or(self, optb: Option<T>) -> Option<T> {
            match self {
                Option::Some(v) => Option::Some(v),
                Option::None => optb,
            }
        }

        #[inline]
        pub fn or_else<F: FnOnce() -> Option<T>>(self, f: F) -> Option<T> {
            match self {
                Option::Some(v) => Option::Some(v),
                Option::None => f(),
            }
        }

        #[inline]
        pub fn is_some_and<F: FnOnce(T) -> bool>(self, f: F) -> bool {
            match self {
                Option::Some(v) => f(v),
                Option::None => false,
            }
        }

        #[inline]
        pub fn is_none_or<F: FnOnce(T) -> bool>(self, f: F) -> bool {
            match self {
                Option::Some(v) => f(v),
                Option::None => true,
            }
        }

        #[inline]
        pub fn iter(&self) -> Iter<T> {
            match self {
                Option::Some(v) => Iter { ptr: v as *const T },
                Option::None => Iter { ptr: 0 as *const T },
            }
        }

        #[inline]
        pub fn iter_mut(&mut self) -> IterMut<T> {
            match self {
                Option::Some(v) => IterMut { ptr: v as *mut T },
                Option::None => IterMut { ptr: 0 as *mut T },
            }
        }
    }

    impl<T> Option<Option<T>> {
        #[inline]
        pub fn flatten(self) -> Option<T> {
            match self {
                Option::Some(inner) => inner,
                Option::None => Option::None,
            }
        }
    }

    impl<T> Option<&Option<T>> {
        #[inline]
        pub fn flatten_ref(self) -> Option<&T> {
            match self {
                Option::Some(inner) => inner.as_ref(),
                Option::None => Option::None,
            }
        }
    }

    impl<T> Option<&mut Option<T>> {
        #[inline]
        pub fn flatten_ref(self) -> Option<&T> {
            match self {
                Option::Some(inner) => inner.as_ref(),
                Option::None => Option::None,
            }
        }
        #[inline]
        pub fn flatten_mut(self) -> Option<&mut T> {
            match self {
                Option::Some(inner) => inner.as_mut(),
                Option::None => Option::None,
            }
        }
    }

    impl<T, E> Option<crate::result::Result<T, E>> {
        #[inline]
        pub fn transpose(self) -> crate::result::Result<Option<T>, E> {
            match self {
                Option::Some(crate::result::Result::Ok(x)) => crate::result::Result::Ok(Option::Some(x)),
                Option::Some(crate::result::Result::Err(e)) => crate::result::Result::Err(e),
                Option::None => crate::result::Result::Ok(Option::None),
            }
        }
    }

    pub struct Iter<T> {
        ptr: *const T,
    }
    impl<T> crate::clone::Clone for Iter<T> {
        #[inline]
        fn clone(&self) -> Iter<T> { Iter { ptr: self.ptr } }
    }
    impl<T> crate::iter::Iterator for Iter<T> {
        type Item = &T;
        #[inline]
        fn next(&mut self) -> Option<&T> {
            if (self.ptr as usize) == 0 {
                Option::None
            } else {
                let p = self.ptr;
                self.ptr = 0 as *const T;
                Option::Some(unsafe { &*p })
            }
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            let n = if (self.ptr as usize) == 0 { 0 } else { 1 };
            (n, Option::Some(n))
        }
    }
    impl<T> crate::iter::DoubleEndedIterator for Iter<T> {
        #[inline]
        fn next_back(&mut self) -> Option<&T> {
            crate::iter::Iterator::next(self)
        }
    }
    impl<T> crate::iter::ExactSizeIterator for Iter<T> {
        #[inline]
        fn len(&self) -> usize {
            if (self.ptr as usize) == 0 { 0 } else { 1 }
        }
    }

    impl<T> crate::convert::From<T> for Option<T> {
        #[inline]
        fn from(val: T) -> Option<T> {
            Option::Some(val)
        }
    }

    pub struct IterMut<T> {
        ptr: *mut T,
    }
    impl<T> crate::iter::Iterator for IterMut<T> {
        type Item = &mut T;
        #[inline]
        fn next(&mut self) -> Option<&mut T> {
            if (self.ptr as usize) == 0 {
                Option::None
            } else {
                let p = self.ptr;
                self.ptr = 0 as *mut T;
                Option::Some(unsafe { &mut *p })
            }
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            let n = if (self.ptr as usize) == 0 { 0 } else { 1 };
            (n, Option::Some(n))
        }
    }
    impl<T> crate::iter::DoubleEndedIterator for IterMut<T> {
        #[inline]
        fn next_back(&mut self) -> Option<&mut T> {
            crate::iter::Iterator::next(self)
        }
    }

    pub struct IntoIter<T> {
        val: Option<T>,
    }
    impl<T: crate::clone::Clone> crate::clone::Clone for IntoIter<T> {
        #[inline]
        fn clone(&self) -> IntoIter<T> { IntoIter { val: self.val.clone() } }
    }
    impl<T> crate::iter::Iterator for IntoIter<T> {
        type Item = T;
        #[inline]
        fn next(&mut self) -> Option<T> {
            self.val.take()
        }
        #[inline]
        fn size_hint(&self) -> (usize, Option<usize>) {
            let n = if self.val.is_some() { 1 } else { 0 };
            (n, Option::Some(n))
        }
    }
    impl<T> crate::iter::DoubleEndedIterator for IntoIter<T> {
        #[inline]
        fn next_back(&mut self) -> Option<T> {
            self.val.take()
        }
    }
    impl<T> crate::iter::ExactSizeIterator for IntoIter<T> {
        #[inline]
        fn len(&self) -> usize {
            if self.val.is_some() { 1 } else { 0 }
        }
    }
    impl<T: crate::ops::Deref> Option<T> {
        #[inline]
        pub fn as_deref(&self) -> Option<&T::Target> {
            match self {
                Option::Some(t) => Option::Some(crate::ops::Deref::deref(t)),
                Option::None => Option::None,
            }
        }
    }

    impl<T: crate::ops::DerefMut> Option<T> {
        #[inline]
        pub fn as_deref_mut(&mut self) -> Option<&mut T::Target> {
            match self {
                Option::Some(t) => Option::Some(crate::ops::DerefMut::deref_mut(t)),
                Option::None => Option::None,
            }
        }
    }

    impl<T> crate::iter::IntoIterator for Option<T> {
        type Item = T;
        type IntoIter = IntoIter<T>;
        #[inline]
        fn into_iter(self) -> IntoIter<T> {
            IntoIter { val: self }
        }
    }
    impl<T: crate::iter::IntoIterator> Option<T> {
        #[inline]
        pub fn into_flat_iter(self) -> crate::iter::Flatten<IntoIter<T>> {
            crate::iter::Iterator::flatten(IntoIter { val: self })
        }
    }
    impl<T> crate::iter::IntoIterator for &Option<T> {
        type Item = &T;
        type IntoIter = Iter<T>;
        #[inline]
        fn into_iter(self) -> Iter<T> {
            self.iter()
        }
    }
    impl<T> crate::iter::IntoIterator for &mut Option<T> {
        type Item = &mut T;
        type IntoIter = IterMut<T>;
        #[inline]
        fn into_iter(self) -> IterMut<T> {
            self.iter_mut()
        }
    }

    impl<T> Option<&T> {
        #[inline]
        pub fn copied(self) -> Option<T> {
            match self {
                Option::Some(v) => Option::Some(*v),
                Option::None => Option::None,
            }
        }

        #[inline]
        pub fn cloned(self) -> Option<T>
        where
            T: crate::clone::Clone,
        {
            match self {
                Option::Some(v) => Option::Some(crate::clone::Clone::clone(v)),
                Option::None => Option::None,
            }
        }
    }

    impl<T, U> Option<(T, U)> {
        #[inline]
        pub fn unzip(self) -> (Option<T>, Option<U>) {
            match self {
                Option::Some((a, b)) => (Option::Some(a), Option::Some(b)),
                Option::None => (Option::None, Option::None),
            }
        }
    }

    impl<T> Option<&mut T> {
        #[inline]
        pub fn copied(self) -> Option<T>
        where
            T: crate::marker::Copy,
        {
            match self {
                Option::Some(v) => Option::Some(*v),
                Option::None => Option::None,
            }
        }

        #[inline]
        pub fn cloned(self) -> Option<T>
        where
            T: crate::clone::Clone,
        {
            match self {
                Option::Some(v) => Option::Some(crate::clone::Clone::clone(v)),
                Option::None => Option::None,
            }
        }
    }
}

pub mod result {
    pub enum Result<T, E> {
        Ok(T),
        Err(E),
    }

    impl<T, E> Result<T, E> {
        #[inline]
        pub const fn is_ok(&self) -> bool {
            match self {
                Result::Ok(_) => true,
                Result::Err(_) => false,
            }
        }

        #[inline]
        pub const fn is_err(&self) -> bool {
            match self {
                Result::Ok(_) => false,
                Result::Err(_) => true,
            }
        }

        #[inline]
        pub const fn as_ref(&self) -> Result<&T, &E> {
            match self {
                Result::Ok(v) => Result::Ok(v),
                Result::Err(e) => Result::Err(e),
            }
        }

        #[inline]
        pub fn as_mut(&mut self) -> Result<&mut T, &mut E> {
            match self {
                Result::Ok(v) => Result::Ok(v),
                Result::Err(e) => Result::Err(e),
            }
        }

        #[inline]
        pub const fn ok(self) -> crate::option::Option<T> {
            match self {
                Result::Ok(v) => crate::option::Option::Some(v),
                Result::Err(_) => crate::option::Option::None,
            }
        }

        #[inline]
        pub const fn err(self) -> crate::option::Option<E> {
            match self {
                Result::Ok(_) => crate::option::Option::None,
                Result::Err(e) => crate::option::Option::Some(e),
            }
        }

        #[inline]
        pub const fn unwrap(self) -> T {
            match self {
                Result::Ok(v) => v,
                Result::Err(_) => panic!("called `Result::unwrap()` on an `Err` value"),
            }
        }

        pub fn unwrap_or_default(self) -> T
        where
            T: crate::default::Default,
        {
            match self {
                Result::Ok(v) => v,
                Result::Err(_) => <T as crate::default::Default>::default(),
            }
        }

        pub const fn expect(self, msg: &str) -> T {
            match self {
                Result::Ok(v) => v,
                Result::Err(_) => panic!("{}", msg),
            }
        }

        pub const unsafe fn unwrap_unchecked(self) -> T {
            match self {
                Result::Ok(v) => v,
                Result::Err(_) => panic!("called `Result::unwrap_unchecked()` on an `Err` value"),
            }
        }

        pub const unsafe fn unwrap_err_unchecked(self) -> E {
            match self {
                Result::Ok(_) => panic!("called `Result::unwrap_err_unchecked()` on an `Ok` value"),
                Result::Err(e) => e,
            }
        }

        pub const fn unwrap_err(self) -> E {
            match self {
                Result::Ok(_) => panic!("called `Result::unwrap_err()` on an `Ok` value"),
                Result::Err(e) => e,
            }
        }

        pub const fn expect_err(self, msg: &str) -> E {
            match self {
                Result::Ok(_) => panic!("{}", msg),
                Result::Err(e) => e,
            }
        }

        #[inline]
        pub fn unwrap_or(self, default: T) -> T {
            match self {
                Result::Ok(v) => v,
                Result::Err(_) => default,
            }
        }

        #[inline]
        pub fn unwrap_or_else<F: FnOnce(E) -> T>(self, op: F) -> T {
            match self {
                Result::Ok(v) => v,
                Result::Err(e) => op(e),
            }
        }

        pub fn unwrap_or_default(self) -> T
        where
            T: crate::default::Default,
        {
            match self {
                Result::Ok(v) => v,
                Result::Err(_) => <T as crate::default::Default>::default(),
            }
        }

        pub fn or<E2>(self, res: Result<T, E2>) -> Result<T, E2> {
            match self {
                Result::Ok(v) => Result::Ok(v),
                Result::Err(_) => res,
            }
        }

        pub fn or_else<E2, F: FnOnce(E) -> Result<T, E2>>(self, op: F) -> Result<T, E2> {
            match self {
                Result::Ok(v) => Result::Ok(v),
                Result::Err(e) => op(e),
            }
        }

        pub fn map_or<U, F: FnOnce(T) -> U>(self, default: U, f: F) -> U {
            match self {
                Result::Ok(v) => f(v),
                Result::Err(_) => default,
            }
        }

        pub fn map_or_else<U, D: FnOnce(E) -> U, F: FnOnce(T) -> U>(self, default: D, f: F) -> U {
            match self {
                Result::Ok(v) => f(v),
                Result::Err(e) => default(e),
            }
        }

        pub fn map_or_default<U: crate::default::Default, F: FnOnce(T) -> U>(self, f: F) -> U {
            match self {
                Result::Ok(v) => f(v),
                Result::Err(_) => U::default(),
            }
        }

        pub fn inspect<F: FnOnce(&T)>(self, f: F) -> Result<T, E> {
            if let Result::Ok(ref v) = self {
                f(v);
            }
            self
        }

        pub fn inspect_err<F: FnOnce(&E)>(self, f: F) -> Result<T, E> {
            if let Result::Err(ref e) = self {
                f(e);
            }
            self
        }

        #[inline]
        pub fn map<U, F: FnOnce(T) -> U>(self, op: F) -> Result<U, E> {
            match self {
                Result::Ok(v) => Result::Ok(op(v)),
                Result::Err(e) => Result::Err(e),
            }
        }

        #[inline]
        pub fn map_err<E2, F: FnOnce(E) -> E2>(self, op: F) -> Result<T, E2> {
            match self {
                Result::Ok(v) => Result::Ok(v),
                Result::Err(e) => Result::Err(op(e)),
            }
        }

        #[inline]
        pub fn and<U>(self, res: Result<U, E>) -> Result<U, E> {
            match self {
                Result::Ok(_) => res,
                Result::Err(e) => Result::Err(e),
            }
        }

        #[inline]
        pub fn is_ok_and<F: FnOnce(T) -> bool>(self, f: F) -> bool {
            match self {
                Result::Ok(v) => f(v),
                Result::Err(_) => false,
            }
        }

        #[inline]
        pub fn is_err_and<F: FnOnce(E) -> bool>(self, f: F) -> bool {
            match self {
                Result::Ok(_) => false,
                Result::Err(e) => f(e),
            }
        }

        #[inline]
        pub fn and_then<U, F: FnOnce(T) -> Result<U, E>>(self, op: F) -> Result<U, E> {
            match self {
                Result::Ok(v) => op(v),
                Result::Err(e) => Result::Err(e),
            }
        }
    }

    impl<T, E> crate::iter::IntoIterator for Result<T, E> {
        type Item = T;
        type IntoIter = crate::option::IntoIter<T>;
        fn into_iter(self) -> crate::option::IntoIter<T> {
            self.ok().into_iter()
        }
    }
    impl<T, E> crate::iter::IntoIterator for &Result<T, E> {
        type Item = &T;
        type IntoIter = crate::option::IntoIter<&T>;
        fn into_iter(self) -> crate::option::IntoIter<&T> {
            match self {
                Result::Ok(v) => crate::option::Option::Some(v).into_iter(),
                Result::Err(_) => crate::option::Option::None.into_iter(),
            }
        }
    }
    impl<T, E> crate::iter::IntoIterator for &mut Result<T, E> {
        type Item = &mut T;
        type IntoIter = crate::option::IntoIter<&mut T>;
        fn into_iter(self) -> crate::option::IntoIter<&mut T> {
            match self {
                Result::Ok(v) => crate::option::Option::Some(v).into_iter(),
                Result::Err(_) => crate::option::Option::None.into_iter(),
            }
        }
    }

    impl<T: crate::ops::Deref, E> Result<T, E> {
        pub fn as_deref(&self) -> Result<&T::Target, &E> {
            match self {
                Result::Ok(t) => Result::Ok(crate::ops::Deref::deref(t)),
                Result::Err(e) => Result::Err(e),
            }
        }
    }

    impl<T: crate::ops::DerefMut, E> Result<T, E> {
        pub fn as_deref_mut(&mut self) -> Result<&mut T::Target, &mut E> {
            match self {
                Result::Ok(t) => Result::Ok(crate::ops::DerefMut::deref_mut(t)),
                Result::Err(e) => Result::Err(e),
            }
        }
    }

    impl<T, E> Result<crate::option::Option<T>, E> {
        pub fn transpose(self) -> crate::option::Option<Result<T, E>> {
            match self {
                Result::Ok(crate::option::Option::Some(x)) => crate::option::Option::Some(Result::Ok(x)),
                Result::Ok(crate::option::Option::None) => crate::option::Option::None,
                Result::Err(e) => crate::option::Option::Some(Result::Err(e)),
            }
        }
    }

    impl<T, E> Result<T, E> {
        #[inline]
        pub fn iter(&self) -> crate::option::Iter<T> {
            match self {
                Result::Ok(v) => crate::option::Iter { ptr: v as *const T },
                Result::Err(_) => crate::option::Iter { ptr: 0 as *const T },
            }
        }
        #[inline]
        pub fn iter_mut(&mut self) -> crate::option::IterMut<T> {
            match self {
                Result::Ok(v) => crate::option::IterMut { ptr: v as *mut T },
                Result::Err(_) => crate::option::IterMut { ptr: 0 as *mut T },
            }
        }
    }

    impl<T, E> crate::iter::IntoIterator for Result<T, E> {
        type Item = T;
        type IntoIter = crate::option::IntoIter<T>;
        #[inline]
        fn into_iter(self) -> crate::option::IntoIter<T> {
            crate::option::IntoIter { val: self.ok() }
        }
    }

    impl<T, E> crate::iter::IntoIterator for &Result<T, E> {
        type Item = &T;
        type IntoIter = crate::option::Iter<T>;
        #[inline]
        fn into_iter(self) -> crate::option::Iter<T> {
            self.iter()
        }
    }

    impl<T, E> crate::iter::IntoIterator for &mut Result<T, E> {
        type Item = &mut T;
        type IntoIter = crate::option::IterMut<T>;
        #[inline]
        fn into_iter(self) -> crate::option::IterMut<T> {
            self.iter_mut()
        }
    }

    impl<T, E> Result<Result<T, E>, E> {
        pub fn flatten(self) -> Result<T, E> {
            match self {
                Result::Ok(inner) => inner,
                Result::Err(e) => Result::Err(e),
            }
        }
    }

    impl<T: crate::marker::Copy, E> Result<&T, E> {
        pub fn copied(self) -> Result<T, E> {
            match self {
                Result::Ok(v) => Result::Ok(*v),
                Result::Err(e) => Result::Err(e),
            }
        }
    }

    impl<T: crate::marker::Copy, E> Result<&mut T, E> {
        pub fn copied(self) -> Result<T, E> {
            match self {
                Result::Ok(v) => Result::Ok(*v),
                Result::Err(e) => Result::Err(e),
            }
        }
    }

    impl<T: crate::clone::Clone, E> Result<&T, E> {
        pub fn cloned(self) -> Result<T, E> {
            match self {
                Result::Ok(v) => Result::Ok(crate::clone::Clone::clone(v)),
                Result::Err(e) => Result::Err(e),
            }
        }
    }

    impl<T: crate::clone::Clone, E> Result<&mut T, E> {
        pub fn cloned(self) -> Result<T, E> {
            match self {
                Result::Ok(v) => Result::Ok(crate::clone::Clone::clone(v)),
                Result::Err(e) => Result::Err(e),
            }
        }
    }

    impl<T> Result<T, !> {
        #[inline]
        pub fn into_ok(self) -> T {
            match self {
                Result::Ok(v) => v,
                Result::Err(e) => match e {},
            }
        }
    }

    impl<E> Result<!, E> {
        #[inline]
        pub fn into_err(self) -> E {
            match self {
                Result::Ok(v) => match v {},
                Result::Err(e) => e,
            }
        }
    }

    impl<T: crate::cmp::PartialOrd, E: crate::cmp::PartialOrd> crate::cmp::PartialOrd
        for Result<T, E>
    {
        #[inline]
        fn partial_cmp(&self, other: &Result<T, E>) -> crate::option::Option<crate::cmp::Ordering> {
            match (self, other) {
                (Result::Ok(a), Result::Ok(b)) => a.partial_cmp(b),
                (Result::Err(a), Result::Err(b)) => a.partial_cmp(b),
                (Result::Ok(_), Result::Err(_)) => {
                    crate::option::Option::Some(crate::cmp::Ordering::Less)
                }
                (Result::Err(_), Result::Ok(_)) => {
                    crate::option::Option::Some(crate::cmp::Ordering::Greater)
                }
            }
        }
    }
    impl<T: crate::cmp::Ord, E: crate::cmp::Ord> crate::cmp::Ord for Result<T, E> {
        #[inline]
        fn cmp(&self, other: &Result<T, E>) -> crate::cmp::Ordering {
            match (self, other) {
                (Result::Ok(a), Result::Ok(b)) => a.cmp(b),
                (Result::Err(a), Result::Err(b)) => a.cmp(b),
                (Result::Ok(_), Result::Err(_)) => crate::cmp::Ordering::Less,
                (Result::Err(_), Result::Ok(_)) => crate::cmp::Ordering::Greater,
            }
        }
    }
}

