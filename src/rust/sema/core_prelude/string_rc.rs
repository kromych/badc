pub mod borrow {
    pub trait Borrow<Borrowed: ?Sized> {
        fn borrow(&self) -> &Borrowed;
    }

    pub trait BorrowMut<Borrowed: ?Sized>: Borrow<Borrowed> {
        fn borrow_mut(&mut self) -> &mut Borrowed;
    }

    impl<T: ?Sized> Borrow<T> for T {
        #[inline]
        fn borrow(&self) -> &T { self }
    }
    impl<T: ?Sized> Borrow<T> for &T {
        #[inline]
        fn borrow(&self) -> &T { *self }
    }
    impl<T: ?Sized> Borrow<T> for &mut T {
        #[inline]
        fn borrow(&self) -> &T { *self }
    }
    impl<T: ?Sized> BorrowMut<T> for T {
        #[inline]
        fn borrow_mut(&mut self) -> &mut T { self }
    }
    impl Borrow<str> for crate::string::String {
        #[inline]
        fn borrow(&self) -> &str { self.as_str() }
    }
    impl<T> Borrow<[T]> for crate::vec::Vec<T> {
        #[inline]
        fn borrow(&self) -> &[T] { self.as_slice() }
    }
    impl<T: ?Sized> Borrow<T> for crate::boxed::Box<T> {
        #[inline]
        fn borrow(&self) -> &T { unsafe { &*self.__ptr } }
    }
    impl<T: ?Sized> Borrow<T> for crate::rc::Rc<T> {
        #[inline]
        fn borrow(&self) -> &T { crate::ops::Deref::deref(self) }
    }
    impl<T: ?Sized> Borrow<T> for crate::sync::Arc<T> {
        #[inline]
        fn borrow(&self) -> &T { crate::ops::Deref::deref(self) }
    }

    pub trait ToOwned {
        type Owned;
        fn to_owned(&self) -> Self::Owned;
        fn clone_into(&self, target: &mut Self::Owned) {
            *target = self.to_owned();
        }
    }

    impl ToOwned for str {
        type Owned = crate::string::String;
        fn to_owned(&self) -> crate::string::String {
            crate::string::String::from(self)
        }
    }

    impl<T: crate::clone::Clone> ToOwned for [T] {
        type Owned = crate::vec::Vec<T>;
        fn to_owned(&self) -> crate::vec::Vec<T> {
            let mut v = crate::vec::Vec::with_capacity(self.len());
            v.extend_from_slice(self);
            v
        }
    }

    impl<T: crate::clone::Clone> ToOwned for T {
        type Owned = T;
        fn to_owned(&self) -> T {
            self.clone()
        }
    }

    pub enum Cow<B: ToOwned + ?Sized> {
        Borrowed(&B),
        Owned(<B as ToOwned>::Owned),
    }

    impl<B: ToOwned + ?Sized> Cow<B> {
        pub fn is_borrowed(&self) -> bool {
            matches!(self, Cow::Borrowed(_))
        }
        pub fn is_owned(&self) -> bool {
            matches!(self, Cow::Owned(_))
        }
        pub fn into_owned(self) -> <B as ToOwned>::Owned {
            match self {
                Cow::Borrowed(b) => ToOwned::to_owned(b),
                Cow::Owned(o) => o,
            }
        }
        pub fn to_mut(&mut self) -> &mut <B as ToOwned>::Owned {
            match self {
                Cow::Borrowed(b) => {
                    let owned = ToOwned::to_owned(*b);
                    *self = Cow::Owned(owned);
                    match self {
                        Cow::Owned(o) => o,
                        Cow::Borrowed(_) => unreachable!(),
                    }
                }
                Cow::Owned(o) => o,
            }
        }
    }

    impl<B: ToOwned + ?Sized> crate::ops::Deref for Cow<B>
    where
        <B as ToOwned>::Owned: Borrow<B>,
    {
        type Target = B;
        fn deref(&self) -> &B {
            match self {
                Cow::Borrowed(b) => b,
                Cow::Owned(o) => Borrow::borrow(o),
            }
        }
    }

    impl<B: ToOwned + ?Sized> crate::clone::Clone for Cow<B>
    where
        <B as ToOwned>::Owned: crate::clone::Clone,
    {
        fn clone(&self) -> Cow<B> {
            match self {
                Cow::Borrowed(b) => Cow::Borrowed(b),
                Cow::Owned(o) => Cow::Owned(o.clone()),
            }
        }
    }

    impl<T: crate::clone::Clone> crate::convert::From<&[T]> for Cow<[T]> {
        fn from(s: &[T]) -> Cow<[T]> { Cow::Borrowed(s) }
    }
    impl<T: crate::clone::Clone> crate::convert::From<crate::vec::Vec<T>> for Cow<[T]> {
        fn from(v: crate::vec::Vec<T>) -> Cow<[T]> { Cow::Owned(v) }
    }
    impl<T: crate::clone::Clone> crate::convert::From<&crate::vec::Vec<T>> for Cow<[T]> {
        fn from(v: &crate::vec::Vec<T>) -> Cow<[T]> { Cow::Borrowed(v.as_slice()) }
    }
    impl<B: ToOwned + ?Sized> crate::convert::AsRef<B> for Cow<B>
    where
        <B as ToOwned>::Owned: Borrow<B>,
    {
        fn as_ref(&self) -> &B {
            match self {
                Cow::Borrowed(b) => b,
                Cow::Owned(o) => Borrow::borrow(o),
            }
        }
    }
    impl crate::convert::From<&str> for Cow<str> {
        fn from(s: &str) -> Cow<str> { Cow::Borrowed(s) }
    }
    impl crate::convert::From<crate::string::String> for Cow<str> {
        fn from(s: crate::string::String) -> Cow<str> { Cow::Owned(s) }
    }
    impl crate::convert::From<&crate::string::String> for Cow<str> {
        fn from(s: &crate::string::String) -> Cow<str> { Cow::Borrowed(s.as_str()) }
    }
    impl crate::default::Default for Cow<str> {
        fn default() -> Cow<str> { Cow::Borrowed("") }
    }
    impl crate::ops::Add<&str> for Cow<str> {
        type Output = Cow<str>;
        fn add(mut self, rhs: &str) -> Cow<str> {
            self += rhs;
            self
        }
    }
    impl crate::ops::Add<Cow<str>> for Cow<str> {
        type Output = Cow<str>;
        fn add(mut self, rhs: Cow<str>) -> Cow<str> {
            self += rhs;
            self
        }
    }
    impl crate::ops::AddAssign<&str> for Cow<str> {
        fn add_assign(&mut self, rhs: &str) {
            if self.is_empty() {
                *self = Cow::Borrowed(rhs);
            } else if !rhs.is_empty() {
                self.to_mut().push_str(rhs);
            }
        }
    }
    impl crate::ops::AddAssign<Cow<str>> for Cow<str> {
        fn add_assign(&mut self, rhs: Cow<str>) {
            if self.is_empty() {
                *self = rhs;
            } else if !rhs.is_empty() {
                self.to_mut().push_str(rhs.as_ref());
            }
        }
    }
    impl<T: crate::clone::Clone> crate::default::Default for Cow<[T]> {
        fn default() -> Cow<[T]> { Cow::Borrowed(&[]) }
    }
    impl<T: crate::clone::Clone> crate::iter::FromIterator<T> for Cow<[T]> {
        fn from_iter<I: crate::iter::IntoIterator<Item = T>>(iter: I) -> Cow<[T]> {
            let v: crate::vec::Vec<T> =
                <crate::vec::Vec<T> as crate::iter::FromIterator<T>>::from_iter(iter);
            Cow::Owned(v)
        }
    }
    impl crate::iter::FromIterator<char> for Cow<str> {
        fn from_iter<I: crate::iter::IntoIterator<Item = char>>(iter: I) -> Cow<str> {
            let s: crate::string::String =
                <crate::string::String as crate::iter::FromIterator<char>>::from_iter(iter);
            Cow::Owned(s)
        }
    }
    impl crate::iter::FromIterator<&str> for Cow<str> {
        fn from_iter<I: crate::iter::IntoIterator<Item = &str>>(iter: I) -> Cow<str> {
            let s: crate::string::String =
                <crate::string::String as crate::iter::FromIterator<&str>>::from_iter(iter);
            Cow::Owned(s)
        }
    }
    impl crate::iter::FromIterator<crate::string::String> for Cow<str> {
        fn from_iter<I: crate::iter::IntoIterator<Item = crate::string::String>>(iter: I) -> Cow<str> {
            let s: crate::string::String =
                <crate::string::String as crate::iter::FromIterator<crate::string::String>>::from_iter(iter);
            Cow::Owned(s)
        }
    }
    impl crate::cmp::PartialEq for Cow<str> {
        fn eq(&self, other: &Cow<str>) -> bool {
            let a: &str = match self { Cow::Borrowed(s) => s, Cow::Owned(s) => s.as_str() };
            let b: &str = match other { Cow::Borrowed(s) => s, Cow::Owned(s) => s.as_str() };
            a == b
        }
    }
    impl crate::cmp::PartialEq<&str> for Cow<str> {
        fn eq(&self, other: &&str) -> bool {
            let a: &str = match self { Cow::Borrowed(s) => s, Cow::Owned(s) => s.as_str() };
            a == *other
        }
    }
    impl crate::cmp::PartialEq<str> for Cow<str> {
        fn eq(&self, other: &str) -> bool {
            let a: &str = match self { Cow::Borrowed(s) => s, Cow::Owned(s) => s.as_str() };
            a == other
        }
    }
    impl crate::cmp::PartialEq<crate::string::String> for Cow<str> {
        fn eq(&self, other: &crate::string::String) -> bool {
            let a: &str = match self { Cow::Borrowed(s) => s, Cow::Owned(s) => s.as_str() };
            a == other.as_str()
        }
    }
    impl crate::cmp::PartialEq<Cow<str>> for &str {
        fn eq(&self, other: &Cow<str>) -> bool {
            let b: &str = match other { Cow::Borrowed(s) => s, Cow::Owned(s) => s.as_str() };
            *self == b
        }
    }
    impl crate::cmp::PartialEq<Cow<str>> for str {
        fn eq(&self, other: &Cow<str>) -> bool {
            let b: &str = match other { Cow::Borrowed(s) => s, Cow::Owned(s) => s.as_str() };
            self == b
        }
    }
    impl crate::cmp::PartialEq<Cow<str>> for crate::string::String {
        fn eq(&self, other: &Cow<str>) -> bool {
            let b: &str = match other { Cow::Borrowed(s) => s, Cow::Owned(s) => s.as_str() };
            self.as_str() == b
        }
    }
    impl<T: crate::clone::Clone + crate::cmp::PartialEq> crate::cmp::PartialEq<&[T]> for Cow<[T]> {
        fn eq(&self, other: &&[T]) -> bool {
            let a: &[T] = match self { Cow::Borrowed(s) => s, Cow::Owned(v) => v.as_slice() };
            a == *other
        }
    }
    impl<T: crate::clone::Clone + crate::cmp::PartialEq> crate::cmp::PartialEq<Cow<[T]>> for &[T] {
        fn eq(&self, other: &Cow<[T]>) -> bool {
            let b: &[T] = match other { Cow::Borrowed(s) => s, Cow::Owned(v) => v.as_slice() };
            *self == b
        }
    }
    impl<T: crate::clone::Clone + crate::cmp::PartialEq> crate::cmp::PartialEq for Cow<[T]> {
        fn eq(&self, other: &Cow<[T]>) -> bool {
            let a: &[T] = match self { Cow::Borrowed(s) => s, Cow::Owned(v) => v.as_slice() };
            let b: &[T] = match other { Cow::Borrowed(s) => s, Cow::Owned(v) => v.as_slice() };
            a == b
        }
    }
    impl<T: crate::clone::Clone + crate::cmp::Eq> crate::cmp::Eq for Cow<[T]> {}
    impl<T: crate::clone::Clone + crate::cmp::PartialOrd> crate::cmp::PartialOrd for Cow<[T]> {
        fn partial_cmp(&self, other: &Cow<[T]>) -> crate::option::Option<crate::cmp::Ordering> {
            let a: &[T] = match self { Cow::Borrowed(s) => s, Cow::Owned(v) => v.as_slice() };
            let b: &[T] = match other { Cow::Borrowed(s) => s, Cow::Owned(v) => v.as_slice() };
            crate::cmp::PartialOrd::partial_cmp(&a, &b)
        }
    }
    impl<T: crate::clone::Clone + crate::cmp::Ord> crate::cmp::Ord for Cow<[T]> {
        fn cmp(&self, other: &Cow<[T]>) -> crate::cmp::Ordering {
            let a: &[T] = match self { Cow::Borrowed(s) => s, Cow::Owned(v) => v.as_slice() };
            let b: &[T] = match other { Cow::Borrowed(s) => s, Cow::Owned(v) => v.as_slice() };
            crate::cmp::Ord::cmp(&a, &b)
        }
    }
    impl<T: crate::clone::Clone + crate::hash::Hash> crate::hash::Hash for Cow<[T]> {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            let s: &[T] = match self { Cow::Borrowed(x) => x, Cow::Owned(x) => x.as_slice() };
            crate::hash::Hash::hash(&s, state);
        }
    }
    impl<T: crate::clone::Clone + crate::fmt::Debug> crate::fmt::Debug for Cow<[T]> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            let s: &[T] = match self { Cow::Borrowed(x) => x, Cow::Owned(x) => x.as_slice() };
            crate::fmt::Debug::fmt(&s, f)
        }
    }
    impl crate::cmp::Eq for Cow<str> {}
    impl crate::cmp::PartialOrd for Cow<str> {
        fn partial_cmp(&self, other: &Cow<str>) -> crate::option::Option<crate::cmp::Ordering> {
            let a: &str = match self { Cow::Borrowed(s) => s, Cow::Owned(s) => s.as_str() };
            let b: &str = match other { Cow::Borrowed(s) => s, Cow::Owned(s) => s.as_str() };
            crate::option::Option::Some(crate::cmp::Ord::cmp(&a, &b))
        }
    }
    impl crate::cmp::Ord for Cow<str> {
        fn cmp(&self, other: &Cow<str>) -> crate::cmp::Ordering {
            let a: &str = match self { Cow::Borrowed(s) => s, Cow::Owned(s) => s.as_str() };
            let b: &str = match other { Cow::Borrowed(s) => s, Cow::Owned(s) => s.as_str() };
            crate::cmp::Ord::cmp(&a, &b)
        }
    }
    impl crate::hash::Hash for Cow<str> {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            let s: &str = match self { Cow::Borrowed(x) => x, Cow::Owned(x) => x.as_str() };
            crate::hash::Hash::hash(&s, state);
        }
    }
    impl crate::convert::AsRef<str> for Cow<str> {
        fn as_ref(&self) -> &str {
            match self { Cow::Borrowed(s) => s, Cow::Owned(s) => s.as_str() }
        }
    }
    impl crate::convert::AsRef<[u8]> for Cow<str> {
        fn as_ref(&self) -> &[u8] {
            match self { Cow::Borrowed(s) => s.as_bytes(), Cow::Owned(s) => s.as_bytes() }
        }
    }
    impl Borrow<str> for Cow<str> {
        fn borrow(&self) -> &str {
            match self { Cow::Borrowed(s) => s, Cow::Owned(s) => s.as_str() }
        }
    }
    impl<B: ?Sized + ToOwned> Borrow<B> for Cow<B>
    where
        <B as ToOwned>::Owned: Borrow<B>,
    {
        fn borrow(&self) -> &B {
            match self {
                Cow::Borrowed(b) => b,
                Cow::Owned(o) => Borrow::borrow(o),
            }
        }
    }
    impl crate::fmt::Display for Cow<str> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            let s: &str = match self { Cow::Borrowed(x) => x, Cow::Owned(x) => x.as_str() };
            f.pad(s)
        }
    }
    impl crate::fmt::Debug for Cow<str> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            let s: &str = match self { Cow::Borrowed(x) => x, Cow::Owned(x) => x.as_str() };
            crate::fmt::Debug::fmt(&s, f)
        }
    }
    impl<B: ?Sized + ToOwned + crate::fmt::Debug> crate::fmt::Debug for Cow<B>
    where
        <B as ToOwned>::Owned: crate::fmt::Debug,
    {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            match self {
                Cow::Borrowed(b) => crate::fmt::Debug::fmt(b, f),
                Cow::Owned(o) => crate::fmt::Debug::fmt(o, f),
            }
        }
    }
    impl<B: ?Sized + ToOwned + crate::fmt::Display> crate::fmt::Display for Cow<B>
    where
        <B as ToOwned>::Owned: crate::fmt::Display,
    {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            match self {
                Cow::Borrowed(b) => crate::fmt::Display::fmt(b, f),
                Cow::Owned(o) => crate::fmt::Display::fmt(o, f),
            }
        }
    }
    impl<B: ?Sized + ToOwned + crate::hash::Hash> crate::hash::Hash for Cow<B>
    where
        <B as ToOwned>::Owned: Borrow<B>,
    {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            let b: &B = match self {
                Cow::Borrowed(x) => x,
                Cow::Owned(o) => Borrow::borrow(o),
            };
            crate::hash::Hash::hash(b, state);
        }
    }
    impl<B: ?Sized + ToOwned + crate::cmp::PartialEq> crate::cmp::PartialEq for Cow<B>
    where
        <B as ToOwned>::Owned: Borrow<B>,
    {
        fn eq(&self, other: &Cow<B>) -> bool {
            let a: &B = match self {
                Cow::Borrowed(x) => x,
                Cow::Owned(o) => Borrow::borrow(o),
            };
            let b: &B = match other {
                Cow::Borrowed(x) => x,
                Cow::Owned(o) => Borrow::borrow(o),
            };
            crate::cmp::PartialEq::eq(a, b)
        }
    }
    impl<B: ?Sized + ToOwned + crate::cmp::Eq> crate::cmp::Eq for Cow<B>
    where
        <B as ToOwned>::Owned: Borrow<B>,
    {}
    impl<B: ?Sized + ToOwned + crate::cmp::PartialOrd> crate::cmp::PartialOrd for Cow<B>
    where
        <B as ToOwned>::Owned: Borrow<B>,
    {
        fn partial_cmp(&self, other: &Cow<B>) -> crate::option::Option<crate::cmp::Ordering> {
            let a: &B = match self {
                Cow::Borrowed(x) => x,
                Cow::Owned(o) => Borrow::borrow(o),
            };
            let b: &B = match other {
                Cow::Borrowed(x) => x,
                Cow::Owned(o) => Borrow::borrow(o),
            };
            crate::cmp::PartialOrd::partial_cmp(a, b)
        }
    }
    impl<B: ?Sized + ToOwned + crate::cmp::Ord> crate::cmp::Ord for Cow<B>
    where
        <B as ToOwned>::Owned: Borrow<B>,
    {
        fn cmp(&self, other: &Cow<B>) -> crate::cmp::Ordering {
            let a: &B = match self {
                Cow::Borrowed(x) => x,
                Cow::Owned(o) => Borrow::borrow(o),
            };
            let b: &B = match other {
                Cow::Borrowed(x) => x,
                Cow::Owned(o) => Borrow::borrow(o),
            };
            crate::cmp::Ord::cmp(a, b)
        }
    }
}

pub mod string {
    use crate::option::Option;

    pub type ParseError = crate::convert::Infallible;

    #[repr(C)]
    pub struct String {
        pub vec: crate::vec::Vec<u8>,
    }

    pub trait ToString {
        fn to_string(&self) -> String;
    }

    impl<T: crate::fmt::Display + ?Sized> ToString for T {
        fn to_string(&self) -> String {
            let mut s = String::new();
            let mut f = crate::fmt::__make_formatter(&mut s);
            let _ = crate::fmt::Display::fmt(self, &mut f);
            s
        }
    }

    impl String {
        pub const fn new() -> String {
            String {
                vec: crate::vec::Vec::new(),
            }
        }

        pub unsafe fn from_raw_parts(buf: *mut u8, length: usize, capacity: usize) -> String {
            String {
                vec: unsafe { crate::vec::Vec::from_raw_parts(buf, length, capacity) },
            }
        }

        pub fn into_raw_parts(self) -> (*mut u8, usize, usize) {
            let v = self.vec;
            crate::mem::forget(self);
            v.into_raw_parts()
        }

        pub fn with_capacity(capacity: usize) -> String {
            String {
                vec: crate::vec::Vec::with_capacity(capacity),
            }
        }

        #[inline]
        pub fn len(&self) -> usize {
            self.vec.len()
        }

        #[inline]
        pub fn is_empty(&self) -> bool {
            self.vec.is_empty()
        }

        #[inline]
        pub fn capacity(&self) -> usize {
            self.vec.capacity()
        }

        pub fn reserve(&mut self, additional: usize) {
            self.vec.reserve(additional);
        }

        pub fn reserve_exact(&mut self, additional: usize) {
            self.vec.reserve(additional);
        }

        pub fn try_reserve(
            &mut self,
            additional: usize,
        ) -> crate::result::Result<(), crate::alloc::TryReserveError> {
            self.vec.try_reserve(additional)
        }

        pub fn try_reserve_exact(
            &mut self,
            additional: usize,
        ) -> crate::result::Result<(), crate::alloc::TryReserveError> {
            self.vec.try_reserve_exact(additional)
        }

        pub fn shrink_to_fit(&mut self) {}

        pub fn insert(&mut self, idx: usize, ch: char) {
            let mut buf = [0u8; 4];
            let c = ch as u32;
            let n: usize = if c < 0x80 {
                buf[0] = c as u8;
                1
            } else if c < 0x800 {
                buf[0] = (0xC0 | (c >> 6)) as u8;
                buf[1] = (0x80 | (c & 0x3F)) as u8;
                2
            } else if c < 0x10000 {
                buf[0] = (0xE0 | (c >> 12)) as u8;
                buf[1] = (0x80 | ((c >> 6) & 0x3F)) as u8;
                buf[2] = (0x80 | (c & 0x3F)) as u8;
                3
            } else {
                buf[0] = (0xF0 | (c >> 18)) as u8;
                buf[1] = (0x80 | ((c >> 12) & 0x3F)) as u8;
                buf[2] = (0x80 | ((c >> 6) & 0x3F)) as u8;
                buf[3] = (0x80 | (c & 0x3F)) as u8;
                4
            };
            self.vec.reserve(n);
            let old_len = self.vec.__len;
            unsafe {
                let base = self.vec.__ptr as usize;
                if idx < old_len {
                    crate::alloc::memmove(
                        (base + idx + n) as *mut u8,
                        (base + idx) as *const u8,
                        old_len - idx,
                    );
                }
                crate::alloc::memcpy((base + idx) as *mut u8, buf.as_ptr(), n);
            }
            self.vec.__len = old_len + n;
        }

        pub fn insert_str(&mut self, idx: usize, string: &str) {
            let bs = string.as_bytes();
            let n = bs.len();
            if n == 0 {
                return;
            }
            self.vec.reserve(n);
            let old_len = self.vec.__len;
            unsafe {
                let base = self.vec.__ptr as usize;
                if idx < old_len {
                    crate::alloc::memmove(
                        (base + idx + n) as *mut u8,
                        (base + idx) as *const u8,
                        old_len - idx,
                    );
                }
                crate::alloc::memcpy((base + idx) as *mut u8, bs.as_ptr(), n);
            }
            self.vec.__len = old_len + n;
        }

        pub fn remove(&mut self, idx: usize) -> char {
            let ch = match self.as_str()[idx..].chars().next() {
                Option::Some(c) => c,
                Option::None => panic!("cannot remove a char from the end of a string"),
            };
            let n = ch.len_utf8();
            let old_len = self.vec.__len;
            unsafe {
                let base = self.vec.__ptr as usize;
                if idx + n < old_len {
                    crate::alloc::memmove(
                        (base + idx) as *mut u8,
                        (base + idx + n) as *const u8,
                        old_len - idx - n,
                    );
                }
            }
            self.vec.__len = old_len - n;
            ch
        }

        #[inline]
        pub fn as_bytes(&self) -> &[u8] {
            self.vec.as_slice()
        }

        #[inline]
        pub unsafe fn as_mut_vec(&mut self) -> &mut crate::vec::Vec<u8> {
            &mut self.vec
        }

        #[inline]
        pub fn as_ptr(&self) -> *const u8 {
            self.vec.as_ptr()
        }

        #[inline]
        pub fn as_str(&self) -> &str {
            unsafe { crate::str::from_utf8_unchecked(self.vec.as_slice()) }
        }

        #[inline]
        pub fn as_mut_str(&mut self) -> &mut str {
            unsafe { crate::str::from_utf8_unchecked_mut(self.vec.as_mut_slice()) }
        }

        #[inline]
        pub fn push_str(&mut self, string: &str) {
            let bs = string.as_bytes();
            let n = bs.len();
            if n == 0 {
                return;
            }
            self.vec.reserve(n);
            unsafe {
                let dst = ((self.vec.__ptr as usize) + self.vec.__len) as *mut u8;
                crate::alloc::memcpy(dst, bs.as_ptr(), n);
            }
            self.vec.__len += n;
        }

        pub fn push(&mut self, ch: char) {
            let c = ch as u32;
            if c < 0x80 {
                self.vec.push(c as u8);
            } else if c < 0x800 {
                self.vec.push((0xC0 | (c >> 6)) as u8);
                self.vec.push((0x80 | (c & 0x3F)) as u8);
            } else if c < 0x10000 {
                self.vec.push((0xE0 | (c >> 12)) as u8);
                self.vec.push((0x80 | ((c >> 6) & 0x3F)) as u8);
                self.vec.push((0x80 | (c & 0x3F)) as u8);
            } else {
                self.vec.push((0xF0 | (c >> 18)) as u8);
                self.vec.push((0x80 | ((c >> 12) & 0x3F)) as u8);
                self.vec.push((0x80 | ((c >> 6) & 0x3F)) as u8);
                self.vec.push((0x80 | (c & 0x3F)) as u8);
            }
        }

        pub fn clear(&mut self) {
            self.vec.clear();
        }

        pub fn retain<F: FnMut(char) -> bool>(&mut self, mut f: F) {
            let mut out = String::new();
            let mut it = self.as_str().chars();
            while let crate::option::Option::Some(ch) = it.next() {
                if f(ch) {
                    out.push(ch);
                }
            }
            *self = out;
        }

        pub fn truncate(&mut self, new_len: usize) {
            self.vec.truncate(new_len);
        }

        pub fn replace_range<R: crate::ops::RangeBounds<usize>>(&mut self, range: R, replace_with: &str) {
            let len = self.vec.__len;
            let start = match <R as crate::ops::RangeBounds<usize>>::start_bound(&range) {
                crate::ops::Bound::Included(n) => *n,
                crate::ops::Bound::Excluded(n) => *n + 1,
                crate::ops::Bound::Unbounded => 0,
            };
            let end = match <R as crate::ops::RangeBounds<usize>>::end_bound(&range) {
                crate::ops::Bound::Included(n) => *n + 1,
                crate::ops::Bound::Excluded(n) => *n,
                crate::ops::Bound::Unbounded => len,
            };
            let s = self.as_str();
            let mut out = String::with_capacity(start + replace_with.len() + (len - end));
            out.push_str(&s[..start]);
            out.push_str(replace_with);
            out.push_str(&s[end..]);
            *self = out;
        }

        pub fn split_off(&mut self, at: usize) -> String {
            String {
                vec: self.vec.split_off(at),
            }
        }

        pub fn into_bytes(self) -> crate::vec::Vec<u8> {
            self.vec
        }

        pub fn into_boxed_str(self) -> crate::boxed::Box<str> {
            crate::boxed::Box::from(self.as_str())
        }

        pub fn from_utf8(vec: crate::vec::Vec<u8>) -> crate::result::Result<String, FromUtf8Error> {
            match crate::str::from_utf8(vec.as_slice()) {
                crate::result::Result::Ok(_) => crate::result::Result::Ok(String { vec }),
                crate::result::Result::Err(error) => crate::result::Result::Err(FromUtf8Error { bytes: vec, error }),
            }
        }

        pub unsafe fn from_utf8_unchecked(vec: crate::vec::Vec<u8>) -> String {
            String { vec }
        }

        pub fn from_utf16(v: &[u16]) -> crate::result::Result<String, FromUtf16Error> {
            let mut out = String::new();
            let mut it = crate::char::decode_utf16(v.iter().copied());
            while let crate::option::Option::Some(res) = it.next() {
                match res {
                    crate::result::Result::Ok(c) => out.push(c),
                    crate::result::Result::Err(_) => {
                        return crate::result::Result::Err(FromUtf16Error(()));
                    }
                }
            }
            crate::result::Result::Ok(out)
        }
        pub fn from_utf16_lossy(v: &[u16]) -> String {
            let mut out = String::new();
            let mut it = crate::char::decode_utf16(v.iter().copied());
            while let crate::option::Option::Some(res) = it.next() {
                match res {
                    crate::result::Result::Ok(c) => out.push(c),
                    crate::result::Result::Err(_) => out.push('\u{FFFD}'),
                }
            }
            out
        }
        pub fn from_utf8_lossy(v: &[u8]) -> crate::borrow::Cow<str> {
            match crate::str::from_utf8(v) {
                crate::result::Result::Ok(s) => crate::borrow::Cow::Borrowed(s),
                crate::result::Result::Err(_) => {
                    let mut out = String::with_capacity(v.len());
                    let mut i: usize = 0;
                    while i < v.len() {
                        let b = v[i];
                        if b < 0x80 {
                            out.push(b as char);
                        } else {
                            out.push('\u{FFFD}');
                        }
                        i += 1;
                    }
                    crate::borrow::Cow::Owned(out)
                }
            }
        }
        pub fn from_utf8_lossy_owned(v: crate::vec::Vec<u8>) -> String {
            match String::from_utf8(v) {
                crate::result::Result::Ok(s) => s,
                crate::result::Result::Err(e) => {
                    let bytes = e.into_bytes();
                    match String::from_utf8_lossy(bytes.as_slice()) {
                        crate::borrow::Cow::Borrowed(s) => String::from(s),
                        crate::borrow::Cow::Owned(s) => s,
                    }
                }
            }
        }

        pub fn pop(&mut self) -> Option<char> {
            let mut end = self.vec.__len;
            if end == 0 {
                return Option::None;
            }
            let bs = self.vec.as_slice();
            let mut start = end - 1;
            while start > 0 && (bs[start] & 0xC0) == 0x80 {
                start -= 1;
            }
            let b0 = bs[start] as u32;
            let ch_u32 = if b0 < 0x80 {
                b0
            } else if (b0 & 0xE0) == 0xC0 && start + 1 < end {
                ((b0 & 0x1F) << 6) | ((bs[start + 1] as u32) & 0x3F)
            } else if (b0 & 0xF0) == 0xE0 && start + 2 < end {
                ((b0 & 0x0F) << 12)
                    | (((bs[start + 1] as u32) & 0x3F) << 6)
                    | ((bs[start + 2] as u32) & 0x3F)
            } else if start + 3 < end {
                ((b0 & 0x07) << 18)
                    | (((bs[start + 1] as u32) & 0x3F) << 12)
                    | (((bs[start + 2] as u32) & 0x3F) << 6)
                    | ((bs[start + 3] as u32) & 0x3F)
            } else {
                b0
            };
            self.vec.__len = start;
            let _ = end;
            Option::Some(unsafe { crate::mem::transmute::<u32, char>(ch_u32) })
        }

        pub fn leak(mut self) -> &'static mut str {
            let len = self.vec.len();
            let ptr = self.vec.as_mut_ptr();
            crate::mem::forget(self);
            unsafe {
                let bytes = crate::slice::from_raw_parts_mut(ptr, len);
                crate::mem::transmute::<&mut [u8], &'static mut str>(bytes)
            }
        }
    }

    impl crate::clone::Clone for String {
        fn clone(&self) -> String {
            String { vec: self.vec.clone() }
        }
    }

    impl crate::default::Default for String {
        fn default() -> String {
            String::new()
        }
    }

    impl crate::fmt::Write for String {
        fn write_str(&mut self, s: &str) -> crate::fmt::Result {
            self.push_str(s);
            crate::result::Result::Ok(())
        }
    }

    impl crate::fmt::Display for String {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.pad(self.as_str())
        }
    }

    impl crate::fmt::Debug for String {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::__write_str_debug(f, self.as_str())
        }
    }

    impl crate::ops::Deref for String {
        type Target = str;
        fn deref(&self) -> &str {
            self.as_str()
        }
    }

    impl crate::ops::DerefMut for String {
        fn deref_mut(&mut self) -> &mut str {
            unsafe {
                let bytes = crate::slice::from_raw_parts_mut(self.vec.as_mut_ptr(), self.vec.len());
                crate::mem::transmute::<&mut [u8], &mut str>(bytes)
            }
        }
    }

    impl crate::iter::FromIterator<char> for String {
        fn from_iter<I: crate::iter::IntoIterator<Item = char>>(iter: I) -> String {
            let mut it = iter.into_iter();
            let mut out = String::new();
            while let Option::Some(ch) = it.next() {
                out.push(ch);
            }
            out
        }
    }

    impl crate::iter::FromIterator<&str> for String {
        fn from_iter<I: crate::iter::IntoIterator<Item = &str>>(iter: I) -> String {
            let mut it = iter.into_iter();
            let mut out = String::new();
            while let Option::Some(s) = it.next() {
                out.push_str(s);
            }
            out
        }
    }

    impl crate::iter::FromIterator<String> for String {
        fn from_iter<I: crate::iter::IntoIterator<Item = String>>(iter: I) -> String {
            let mut it = iter.into_iter();
            let mut out = String::new();
            while let Option::Some(s) = it.next() {
                out.push_str(s.as_str());
            }
            out
        }
    }

    impl crate::iter::FromIterator<crate::borrow::Cow<str>> for String {
        fn from_iter<I: crate::iter::IntoIterator<Item = crate::borrow::Cow<str>>>(
            iter: I,
        ) -> String {
            let mut it = iter.into_iter();
            let mut out = String::new();
            while let Option::Some(s) = it.next() {
                out.push_str(s.as_ref());
            }
            out
        }
    }

    impl crate::iter::Extend<crate::borrow::Cow<str>> for String {
        fn extend<I: crate::iter::IntoIterator<Item = crate::borrow::Cow<str>>>(
            &mut self,
            iter: I,
        ) {
            let mut it = iter.into_iter();
            while let Option::Some(s) = it.next() {
                self.push_str(s.as_ref());
            }
        }
    }

    impl crate::iter::Extend<char> for String {
        fn extend<I: crate::iter::IntoIterator<Item = char>>(&mut self, iter: I) {
            let mut it = iter.into_iter();
            while let Option::Some(ch) = it.next() {
                self.push(ch);
            }
        }
    }

    impl crate::iter::Extend<&char> for String {
        fn extend<I: crate::iter::IntoIterator<Item = &char>>(&mut self, iter: I) {
            let mut it = iter.into_iter();
            while let Option::Some(ch) = it.next() {
                self.push(*ch);
            }
        }
    }

    impl crate::iter::FromIterator<&char> for String {
        fn from_iter<I: crate::iter::IntoIterator<Item = &char>>(iter: I) -> String {
            let mut it = iter.into_iter();
            let mut out = String::new();
            while let Option::Some(ch) = it.next() {
                out.push(*ch);
            }
            out
        }
    }

    impl crate::iter::Extend<&str> for String {
        fn extend<I: crate::iter::IntoIterator<Item = &str>>(&mut self, iter: I) {
            let mut it = iter.into_iter();
            while let Option::Some(s) = it.next() {
                self.push_str(s);
            }
        }
    }

    impl crate::iter::Extend<String> for String {
        fn extend<I: crate::iter::IntoIterator<Item = String>>(&mut self, iter: I) {
            let mut it = iter.into_iter();
            while let Option::Some(s) = it.next() {
                self.push_str(s.as_str());
            }
        }
    }

    impl crate::convert::From<&str> for String {
        fn from(s: &str) -> String {
            let mut out = String::with_capacity(s.len());
            out.push_str(s);
            out
        }
    }

    impl crate::convert::From<&mut str> for String {
        fn from(s: &mut str) -> String {
            let mut out = String::with_capacity(s.len());
            out.push_str(s);
            out
        }
    }

    impl crate::convert::From<&String> for String {
        fn from(s: &String) -> String {
            let mut out = String::with_capacity(s.len());
            out.push_str(s.as_str());
            out
        }
    }

    pub struct Drain {
        drained: String,
        pos: usize,
        end: usize,
    }

    impl Drain {
        pub fn as_str(&self) -> &str {
            &self.drained.as_str()[self.pos..self.end]
        }
    }

    impl crate::iter::Iterator for Drain {
        type Item = char;
        fn next(&mut self) -> Option<char> {
            let rem = &self.drained.as_str()[self.pos..self.end];
            let mut it = rem.chars();
            match it.next() {
                Option::Some(c) => {
                    self.pos += c.len_utf8();
                    Option::Some(c)
                }
                Option::None => Option::None,
            }
        }
    }

    impl crate::iter::DoubleEndedIterator for Drain {
        fn next_back(&mut self) -> Option<char> {
            let rem = &self.drained.as_str()[self.pos..self.end];
            let mut it = rem.chars();
            match it.next_back() {
                Option::Some(c) => {
                    self.end -= c.len_utf8();
                    Option::Some(c)
                }
                Option::None => Option::None,
            }
        }
    }

    impl String {
        pub fn drain<R: crate::ops::RangeBounds<usize>>(&mut self, range: R) -> Drain {
            let len = self.len();
            let start = match range.start_bound() {
                crate::ops::Bound::Included(&n) => n,
                crate::ops::Bound::Excluded(&n) => n + 1,
                crate::ops::Bound::Unbounded => 0,
            };
            let end = match range.end_bound() {
                crate::ops::Bound::Included(&n) => n + 1,
                crate::ops::Bound::Excluded(&n) => n,
                crate::ops::Bound::Unbounded => len,
            };
            let s = self.as_str();
            let drained = String::from(&s[start..end]);
            let mut kept = String::with_capacity(len - (end - start));
            kept.push_str(&s[..start]);
            kept.push_str(&s[end..]);
            *self = kept;
            let dlen = drained.len();
            Drain {
                drained,
                pos: 0,
                end: dlen,
            }
        }
    }

    impl crate::convert::From<crate::boxed::Box<str>> for String {
        fn from(s: crate::boxed::Box<str>) -> String {
            let mut out = String::with_capacity(s.len());
            out.push_str(&*s);
            out
        }
    }

    impl<'a> crate::convert::From<crate::borrow::Cow<'a, str>> for String {
        fn from(s: crate::borrow::Cow<'a, str>) -> String {
            match s {
                crate::borrow::Cow::Borrowed(b) => String::from(b),
                crate::borrow::Cow::Owned(o) => o,
            }
        }
    }

    impl crate::convert::From<char> for String {
        fn from(c: char) -> String {
            let mut out = String::with_capacity(4);
            out.push(c);
            out
        }
    }

    impl crate::ops::AddAssign<&str> for String {
        fn add_assign(&mut self, rhs: &str) {
            self.push_str(rhs);
        }
    }

    impl crate::ops::Add<&str> for String {
        type Output = String;
        fn add(mut self, rhs: &str) -> String {
            self.push_str(rhs);
            self
        }
    }

    #[derive(Clone, PartialEq, Eq, Debug)]
    pub struct FromUtf8Error {
        bytes: crate::vec::Vec<u8>,
        error: crate::str::Utf8Error,
    }
    impl FromUtf8Error {
        pub fn into_bytes(self) -> crate::vec::Vec<u8> { self.bytes }
        pub fn as_bytes(&self) -> &[u8] { self.bytes.as_slice() }
        pub fn utf8_error(&self) -> crate::str::Utf8Error { self.error }
    }
    impl crate::fmt::Display for FromUtf8Error {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "invalid utf-8 sequence")
        }
    }
    impl crate::error::Error for FromUtf8Error {}

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub struct FromUtf16Error(());
    impl crate::fmt::Display for FromUtf16Error {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "invalid utf-16: lone surrogate found")
        }
    }
    impl crate::error::Error for FromUtf16Error {}

    impl crate::cmp::PartialEq for String {
        fn eq(&self, other: &String) -> bool {
            self.as_str() == other.as_str()
        }
    }

    impl crate::cmp::PartialEq<&str> for String {
        fn eq(&self, other: &&str) -> bool {
            self.as_str() == *other
        }
    }

    impl crate::cmp::PartialEq<str> for String {
        fn eq(&self, other: &str) -> bool {
            self.as_str() == other
        }
    }

    impl crate::cmp::PartialEq<String> for &str {
        fn eq(&self, other: &String) -> bool {
            *self == other.as_str()
        }
    }

    impl crate::cmp::PartialEq<String> for str {
        fn eq(&self, other: &String) -> bool {
            self == other.as_str()
        }
    }

    impl crate::cmp::Eq for String {}

    impl crate::cmp::PartialOrd for String {
        fn partial_cmp(&self, other: &String) -> Option<crate::cmp::Ordering> {
            Option::Some(crate::cmp::Ord::cmp(self, other))
        }
    }

    impl crate::cmp::Ord for String {
        fn cmp(&self, other: &String) -> crate::cmp::Ordering {
            let a = self.as_bytes();
            let b = other.as_bytes();
            let n = if a.len() < b.len() { a.len() } else { b.len() };
            let mut i: usize = 0;
            while i < n {
                if a[i] < b[i] {
                    return crate::cmp::Ordering::Less;
                }
                if a[i] > b[i] {
                    return crate::cmp::Ordering::Greater;
                }
                i += 1;
            }
            if a.len() < b.len() {
                crate::cmp::Ordering::Less
            } else if a.len() > b.len() {
                crate::cmp::Ordering::Greater
            } else {
                crate::cmp::Ordering::Equal
            }
        }
    }
}

pub mod rc {
    #[repr(C)]
    pub struct RcInner<T: ?Sized> {
        pub strong: usize,
        pub weak: usize,
        pub value: T,
    }

    #[repr(transparent)]
    pub struct Rc<T: ?Sized> {
        pub __rc_ptr: *mut RcInner<T>,
    }

    impl<T> Rc<T> {
        pub fn new(value: T) -> Rc<T> {
            let sz = crate::mem::size_of::<RcInner<T>>();
            let raw = unsafe {
                if sz == 0 {
                    crate::alloc::malloc(1)
                } else {
                    crate::alloc::alloc(crate::alloc::Layout::new::<RcInner<T>>())
                }
            } as *mut RcInner<T>;
            unsafe {
                crate::ptr::write(raw, RcInner { strong: 1, weak: 1, value });
            }
            Rc { __rc_ptr: raw }
        }
        pub fn new_cyclic<F: crate::ops::FnOnce(&Weak<T>) -> T>(data_fn: F) -> Rc<T> {
            let sz = crate::mem::size_of::<RcInner<T>>();
            let raw = unsafe {
                if sz == 0 {
                    crate::alloc::malloc(1)
                } else {
                    crate::alloc::alloc(crate::alloc::Layout::new::<RcInner<T>>())
                }
            } as *mut RcInner<T>;
            unsafe {
                (*raw).strong = 0;
                (*raw).weak = 2;
            }
            let weak = Weak { __rc_ptr: raw };
            let val = data_fn(&weak);
            unsafe {
                crate::ptr::write(&mut (*raw).value as *mut T, val);
                (*raw).strong = 1;
            }
            crate::mem::drop(weak);
            Rc { __rc_ptr: raw }
        }
        pub fn into_raw(this: Rc<T>) -> *const T {
            let p = unsafe { &(*this.__rc_ptr).value as *const T };
            crate::mem::forget(this);
            p
        }
        pub fn pin(value: T) -> crate::pin::Pin<Rc<T>> {
            crate::pin::Pin { pointer: Rc::new(value) }
        }
        pub fn new_uninit() -> Rc<crate::mem::MaybeUninit<T>> {
            Rc::new(crate::mem::MaybeUninit::<T>::uninit())
        }
        pub fn new_zeroed() -> Rc<crate::mem::MaybeUninit<T>> {
            Rc::new(crate::mem::MaybeUninit::<T>::zeroed())
        }
        pub fn try_new_uninit() -> crate::result::Result<Rc<crate::mem::MaybeUninit<T>>, crate::alloc::AllocError> {
            crate::result::Result::Ok(Rc::<T>::new_uninit())
        }
        pub fn try_new_zeroed() -> crate::result::Result<Rc<crate::mem::MaybeUninit<T>>, crate::alloc::AllocError> {
            crate::result::Result::Ok(Rc::<T>::new_zeroed())
        }
        pub fn as_ptr(this: &Rc<T>) -> *const T {
            unsafe { &(*this.__rc_ptr).value as *const T }
        }
        pub unsafe fn from_raw(ptr: *const T) -> Rc<T> {
            let a = crate::mem::align_of::<T>();
            let hdr = 2 * crate::mem::size_of::<usize>();
            let off = if a > hdr { a } else { hdr };
            let mut raw = ptr as *mut RcInner<T>;
            unsafe {
                let data_slot = &mut raw as *mut *mut RcInner<T> as *mut usize;
                *data_slot = (*data_slot) - off;
            }
            Rc { __rc_ptr: raw }
        }
        pub unsafe fn increment_strong_count(ptr: *const T) {
            let a = crate::mem::align_of::<T>();
            let hdr = 2 * crate::mem::size_of::<usize>();
            let off = if a > hdr { a } else { hdr };
            let mut raw = ptr as *mut RcInner<T>;
            unsafe {
                let data_slot = &mut raw as *mut *mut RcInner<T> as *mut usize;
                *data_slot = (*data_slot) - off;
                (*raw).strong += 1;
            }
        }
        pub unsafe fn decrement_strong_count(ptr: *const T) {
            let _ = unsafe { Rc::from_raw(ptr) };
        }
        pub fn make_mut(this: &mut Rc<T>) -> &mut T where T: crate::clone::Clone {
            unsafe {
                if (*this.__rc_ptr).strong > 1 {
                    let cloned = crate::clone::Clone::clone(&(*this.__rc_ptr).value);
                    *this = Rc::new(cloned);
                }
                &mut (*this.__rc_ptr).value
            }
        }
        pub fn try_unwrap(this: Rc<T>) -> crate::result::Result<T, Rc<T>> {
            unsafe {
                if (*this.__rc_ptr).strong == 1 {
                    let p = this.__rc_ptr;
                    (*p).strong = 0;
                    let val = crate::ptr::read(&(*p).value as *const T);
                    (*p).weak -= 1;
                    if (*p).weak == 0 {
                        crate::alloc::__dealloc_aligned(
                            p as *mut u8,
                            crate::mem::align_of::<RcInner<T>>(),
                        );
                    }
                    crate::mem::forget(this);
                    crate::result::Result::Ok(val)
                } else {
                    crate::result::Result::Err(this)
                }
            }
        }
        pub fn unwrap_or_clone(this: Rc<T>) -> T where T: crate::clone::Clone {
            match Rc::try_unwrap(this) {
                crate::result::Result::Ok(v) => v,
                crate::result::Result::Err(rc) => crate::clone::Clone::clone(&*rc),
            }
        }
        pub fn into_inner(this: Rc<T>) -> crate::option::Option<T> {
            match Rc::try_unwrap(this) {
                crate::result::Result::Ok(v) => crate::option::Option::Some(v),
                crate::result::Result::Err(_) => crate::option::Option::None,
            }
        }
        pub fn unwrap_or_clone(this: Rc<T>) -> T where T: crate::clone::Clone {
            match Rc::try_unwrap(this) {
                crate::result::Result::Ok(v) => v,
                crate::result::Result::Err(r) => crate::clone::Clone::clone(&*r),
            }
        }
    }

    impl<T> Rc<crate::mem::MaybeUninit<T>> {
        pub unsafe fn assume_init(self) -> Rc<T> {
            let p = self.__rc_ptr as *mut RcInner<T>;
            crate::mem::forget(self);
            Rc { __rc_ptr: p }
        }
    }

    impl<T: ?Sized> Rc<T> {
        #[inline]
        pub fn strong_count(this: &Rc<T>) -> usize {
            unsafe { (*this.__rc_ptr).strong as usize }
        }
        #[inline]
        pub fn weak_count(this: &Rc<T>) -> usize {
            unsafe {
                let w = (*this.__rc_ptr).weak as usize;
                if w > 0 { w - 1 } else { 0 }
            }
        }
        #[inline]
        pub fn downgrade(this: &Rc<T>) -> Weak<T> {
            unsafe {
                (*this.__rc_ptr).weak += 1;
            }
            Weak { __rc_ptr: this.__rc_ptr }
        }
        #[inline]
        pub fn ptr_eq(this: &Rc<T>, other: &Rc<T>) -> bool {
            (this.__rc_ptr as *const u8 as usize) == (other.__rc_ptr as *const u8 as usize)
        }
        #[inline]
        pub fn clone(this: &Rc<T>) -> Rc<T> {
            unsafe {
                (*this.__rc_ptr).strong += 1;
            }
            Rc { __rc_ptr: this.__rc_ptr }
        }
        pub fn get_mut(this: &mut Rc<T>) -> crate::option::Option<&mut T> {
            unsafe {
                if (*this.__rc_ptr).strong == 1 && (*this.__rc_ptr).weak == 1 {
                    crate::option::Option::Some(&mut (*this.__rc_ptr).value)
                } else {
                    crate::option::Option::None
                }
            }
        }
    }

    impl<T: ?Sized> crate::clone::Clone for Rc<T> {
        #[inline]
        fn clone(&self) -> Rc<T> {
            Rc::clone(self)
        }
    }

    impl<T: ?Sized> crate::ops::Deref for Rc<T> {
        type Target = T;
        #[inline]
        fn deref(&self) -> &T {
            unsafe { &(*self.__rc_ptr).value }
        }
    }

    impl<T: crate::hash::Hash + ?Sized> crate::hash::Hash for Rc<T> {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            crate::hash::Hash::hash(unsafe { &(*self.__rc_ptr).value }, state);
        }
    }

    impl<T: crate::cmp::PartialEq + ?Sized> crate::cmp::PartialEq for Rc<T> {
        fn eq(&self, other: &Rc<T>) -> bool {
            unsafe { crate::cmp::PartialEq::eq(&(*self.__rc_ptr).value, &(*other.__rc_ptr).value) }
        }
    }

    impl<T: crate::cmp::Eq + ?Sized> crate::cmp::Eq for Rc<T> {}

    impl<T: crate::cmp::PartialOrd + ?Sized> crate::cmp::PartialOrd for Rc<T> {
        fn partial_cmp(&self, other: &Rc<T>) -> crate::option::Option<crate::cmp::Ordering> {
            unsafe { crate::cmp::PartialOrd::partial_cmp(&(*self.__rc_ptr).value, &(*other.__rc_ptr).value) }
        }
    }

    impl<T: crate::cmp::Ord + ?Sized> crate::cmp::Ord for Rc<T> {
        fn cmp(&self, other: &Rc<T>) -> crate::cmp::Ordering {
            unsafe { crate::cmp::Ord::cmp(&(*self.__rc_ptr).value, &(*other.__rc_ptr).value) }
        }
    }

    impl<T: ?Sized> crate::convert::AsRef<T> for Rc<T> {
        fn as_ref(&self) -> &T {
            unsafe { &(*self.__rc_ptr).value }
        }
    }

    impl<T: crate::fmt::Debug + ?Sized> crate::fmt::Debug for Rc<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            unsafe { crate::fmt::Debug::fmt(&(*self.__rc_ptr).value, f) }
        }
    }

    impl<T: crate::fmt::Display + ?Sized> crate::fmt::Display for Rc<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            unsafe { crate::fmt::Display::fmt(&(*self.__rc_ptr).value, f) }
        }
    }

    impl<T: ?Sized> crate::fmt::Pointer for Rc<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Pointer::fmt(&(self.__rc_ptr as *const ()), f)
        }
    }

    impl<T: ?Sized + crate::error::Error> crate::error::Error for Rc<T> {
        fn source(&self) -> crate::option::Option<&dyn crate::error::Error> {
            unsafe { crate::error::Error::source(&(*self.__rc_ptr).value) }
        }
    }

    impl crate::convert::From<&str> for Rc<str> {
        fn from(s: &str) -> Rc<str> {
            let bs = s.as_bytes();
            let len = bs.len();
            let hdr = 2 * crate::mem::size_of::<usize>();
            let raw = unsafe { crate::alloc::malloc(hdr + len) };
            unsafe {
                *(raw as *mut usize) = 1;
                *((raw as usize + crate::mem::size_of::<usize>()) as *mut usize) = 1;
                if len > 0 {
                    crate::alloc::memcpy(((raw as usize) + hdr) as *mut u8, bs.as_ptr(), len);
                }
                let fat = crate::ptr::slice_from_raw_parts(raw as *const u8, len);
                Rc { __rc_ptr: crate::mem::transmute::<*const [u8], *mut RcInner<str>>(fat) }
            }
        }
    }

    impl crate::convert::From<crate::string::String> for Rc<str> {
        fn from(s: crate::string::String) -> Rc<str> {
            Rc::<str>::from(s.as_str())
        }
    }

    impl<T: crate::clone::Clone> crate::convert::From<&[T]> for Rc<[T]> {
        fn from(s: &[T]) -> Rc<[T]> {
            let len = s.len();
            let elem_size = crate::mem::size_of::<T>();
            let elem_align = crate::mem::align_of::<T>();
            let min_hdr = 2 * crate::mem::size_of::<usize>();
            let header = if elem_align > min_hdr { elem_align } else { min_hdr };
            let raw = unsafe {
                crate::alloc::alloc(crate::alloc::Layout::from_size_align_unchecked(
                    header + len * elem_size,
                    header,
                ))
            };
            unsafe {
                *(raw as *mut usize) = 1;
                *((raw as usize + crate::mem::size_of::<usize>()) as *mut usize) = 1;
                let dst = ((raw as usize) + header) as *mut T;
                let mut i: usize = 0;
                while i < len {
                    crate::ptr::write(dst.add(i), crate::clone::Clone::clone(&s[i]));
                    i += 1;
                }
                let fat = crate::ptr::slice_from_raw_parts(raw as *const T, len);
                Rc { __rc_ptr: crate::mem::transmute::<*const [T], *mut RcInner<[T]>>(fat) }
            }
        }
    }

    impl<T: crate::clone::Clone> crate::convert::From<&mut [T]> for Rc<[T]> {
        fn from(s: &mut [T]) -> Rc<[T]> {
            <Rc<[T]> as crate::convert::From<&[T]>>::from(&*s)
        }
    }

    impl<T, const N: usize> crate::convert::From<[T; N]> for Rc<[T]> {
        fn from(arr: [T; N]) -> Rc<[T]> {
            let elem_size = crate::mem::size_of::<T>();
            let elem_align = crate::mem::align_of::<T>();
            let min_hdr = 2 * crate::mem::size_of::<usize>();
            let header = if elem_align > min_hdr { elem_align } else { min_hdr };
            let raw = unsafe {
                crate::alloc::alloc(crate::alloc::Layout::from_size_align_unchecked(
                    header + N * elem_size,
                    header,
                ))
            };
            unsafe {
                *(raw as *mut usize) = 1;
                *((raw as usize + crate::mem::size_of::<usize>()) as *mut usize) = 1;
                let dst = ((raw as usize) + header) as *mut T;
                let arr = crate::mem::ManuallyDrop::new(arr);
                crate::ptr::copy_nonoverlapping(arr.as_ptr(), dst, N);
                let fat = crate::ptr::slice_from_raw_parts(raw as *const T, N);
                Rc { __rc_ptr: crate::mem::transmute::<*const [T], *mut RcInner<[T]>>(fat) }
            }
        }
    }

    impl<T: crate::clone::Clone, const N: usize> crate::convert::From<&[T; N]> for Rc<[T]> {
        fn from(s: &[T; N]) -> Rc<[T]> {
            <Rc<[T]> as crate::convert::From<&[T]>>::from(&s[..])
        }
    }

    impl<T: crate::clone::Clone, const N: usize> crate::convert::From<&mut [T; N]> for Rc<[T]> {
        fn from(s: &mut [T; N]) -> Rc<[T]> {
            <Rc<[T]> as crate::convert::From<&[T]>>::from(&s[..])
        }
    }

    impl<T> crate::convert::From<crate::vec::Vec<T>> for Rc<[T]> {
        fn from(mut v: crate::vec::Vec<T>) -> Rc<[T]> {
            let len = v.len();
            let elem_size = crate::mem::size_of::<T>();
            let elem_align = crate::mem::align_of::<T>();
            let min_hdr = 2 * crate::mem::size_of::<usize>();
            let header = if elem_align > min_hdr { elem_align } else { min_hdr };
            let raw = unsafe {
                crate::alloc::alloc(crate::alloc::Layout::from_size_align_unchecked(
                    header + len * elem_size,
                    header,
                ))
            };
            unsafe {
                *(raw as *mut usize) = 1;
                *((raw as usize + crate::mem::size_of::<usize>()) as *mut usize) = 1;
                let dst = ((raw as usize) + header) as *mut T;
                if len > 0 && elem_size > 0 {
                    crate::alloc::memcpy(dst as *mut u8, v.as_ptr() as *const u8, len * elem_size);
                }
                v.__len = 0;
                let fat = crate::ptr::slice_from_raw_parts(raw as *const T, len);
                Rc { __rc_ptr: crate::mem::transmute::<*const [T], *mut RcInner<[T]>>(fat) }
            }
        }
    }

    impl<T> crate::iter::FromIterator<T> for Rc<[T]> {
        fn from_iter<I: crate::iter::IntoIterator<Item = T>>(iter: I) -> Rc<[T]> {
            let v: crate::vec::Vec<T> = <crate::vec::Vec<T> as crate::iter::FromIterator<T>>::from_iter(iter);
            <Rc<[T]> as crate::convert::From<crate::vec::Vec<T>>>::from(v)
        }
    }

    impl crate::default::Default for Rc<str> {
        fn default() -> Rc<str> {
            <Rc<str> as crate::convert::From<&str>>::from("")
        }
    }

    impl<T> crate::default::Default for Rc<[T]> {
        fn default() -> Rc<[T]> {
            <Rc<[T]> as crate::convert::From<crate::vec::Vec<T>>>::from(crate::vec::Vec::<T>::new())
        }
    }

    impl<T: crate::default::Default> crate::default::Default for Rc<T> {
        fn default() -> Rc<T> {
            Rc::new(T::default())
        }
    }

    impl<T> crate::convert::From<T> for Rc<T> {
        fn from(v: T) -> Rc<T> {
            Rc::new(v)
        }
    }
    impl<T: ?Sized> crate::convert::From<crate::boxed::Box<T>> for Rc<T> {
        fn from(b: crate::boxed::Box<T>) -> Rc<T> {
            let mut p: *mut T = crate::boxed::Box::into_raw(b);
            unsafe {
                let sz = crate::mem::size_of_val_raw(p as *const T);
                let align = crate::mem::align_of_val_raw(p as *const T);
                let min_hdr = 2 * crate::mem::size_of::<usize>();
                let hdr = if align > min_hdr { align } else { min_hdr };
                let raw = crate::alloc::alloc(
                    crate::alloc::Layout::from_size_align_unchecked(hdr + sz, hdr),
                );
                *(raw as *mut usize) = 1;
                *((raw as usize + crate::mem::size_of::<usize>()) as *mut usize) = 1;
                let src_data = *(&p as *const *mut T as *const *mut u8);
                if sz > 0 {
                    crate::alloc::memcpy(((raw as usize) + hdr) as *mut u8, src_data as *const u8, sz);
                    crate::alloc::__dealloc_aligned(src_data, align);
                }
                *(&mut p as *mut *mut T as *mut *mut u8) = raw;
                Rc { __rc_ptr: crate::mem::transmute_copy(&p) }
            }
        }
    }

    impl<T> crate::convert::From<crate::boxed::Box<[T]>> for Rc<[T]> {
        fn from(b: crate::boxed::Box<[T]>) -> Rc<[T]> {
            <Rc<[T]> as crate::convert::From<crate::vec::Vec<T>>>::from(b.into_vec())
        }
    }

    impl crate::convert::From<crate::boxed::Box<str>> for Rc<str> {
        fn from(b: crate::boxed::Box<str>) -> Rc<str> {
            <Rc<str> as crate::convert::From<&str>>::from(&*b)
        }
    }

    impl crate::convert::From<crate::borrow::Cow<str>> for Rc<str> {
        fn from(c: crate::borrow::Cow<str>) -> Rc<str> {
            <Rc<str> as crate::convert::From<&str>>::from(&*c)
        }
    }

    impl<T: crate::clone::Clone> crate::convert::From<crate::borrow::Cow<[T]>> for Rc<[T]> {
        fn from(c: crate::borrow::Cow<[T]>) -> Rc<[T]> {
            match c {
                crate::borrow::Cow::Borrowed(s) => <Rc<[T]> as crate::convert::From<&[T]>>::from(s),
                crate::borrow::Cow::Owned(v) => <Rc<[T]> as crate::convert::From<crate::vec::Vec<T>>>::from(v),
            }
        }
    }

    impl<T: ?Sized> crate::ops::Drop for Rc<T> {
        fn drop(&mut self) {
            unsafe {
                (*self.__rc_ptr).strong -= 1;
                if (*self.__rc_ptr).strong == 0 {
                    let align = crate::mem::align_of_val_raw(self.__rc_ptr as *const RcInner<T>);
                    crate::ptr::drop_in_place(&mut (*self.__rc_ptr).value as *mut T);
                    (*self.__rc_ptr).weak -= 1;
                    if (*self.__rc_ptr).weak == 0 {
                        crate::alloc::__dealloc_aligned(self.__rc_ptr as *mut u8, align);
                    }
                }
            }
        }
    }

    pub struct Weak<T: ?Sized> {
        pub __rc_ptr: *mut RcInner<T>,
    }

    impl<T> Weak<T> {
        pub const fn new() -> Weak<T> {
            Weak {
                __rc_ptr: 0 as *mut RcInner<T>,
            }
        }
        #[inline]
        pub fn as_ptr(&self) -> *const T {
            if (self.__rc_ptr as *const u8 as usize) == 0 {
                0 as *const T
            } else {
                unsafe { &(*self.__rc_ptr).value as *const T }
            }
        }
    }

    impl<T: ?Sized> Weak<T> {
        pub fn upgrade(&self) -> crate::option::Option<Rc<T>> {
            if (self.__rc_ptr as *const u8 as usize) == 0 {
                return crate::option::Option::None;
            }
            unsafe {
                if (*self.__rc_ptr).strong == 0 {
                    crate::option::Option::None
                } else {
                    (*self.__rc_ptr).strong += 1;
                    crate::option::Option::Some(Rc {
                        __rc_ptr: self.__rc_ptr,
                    })
                }
            }
        }
        pub fn strong_count(&self) -> usize {
            if (self.__rc_ptr as *const u8 as usize) == 0 {
                0
            } else {
                unsafe { (*self.__rc_ptr).strong as usize }
            }
        }
        pub fn weak_count(&self) -> usize {
            if (self.__rc_ptr as *const u8 as usize) == 0 {
                0
            } else {
                unsafe {
                    if (*self.__rc_ptr).strong == 0 {
                        0
                    } else {
                        let w = (*self.__rc_ptr).weak as usize;
                        if w > 0 { w - 1 } else { 0 }
                    }
                }
            }
        }
        pub fn ptr_eq(&self, other: &Weak<T>) -> bool {
            (self.__rc_ptr as *const u8 as usize) == (other.__rc_ptr as *const u8 as usize)
        }
    }
    impl<T> crate::default::Default for Weak<T> {
        fn default() -> Weak<T> { Weak::new() }
    }
    impl<T: ?Sized> crate::fmt::Debug for Weak<T> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("(Weak)")
        }
    }
    impl<T: ?Sized> crate::clone::Clone for Weak<T> {
        fn clone(&self) -> Weak<T> {
            if (self.__rc_ptr as *const u8 as usize) != 0 {
                unsafe { (*self.__rc_ptr).weak += 1; }
            }
            Weak { __rc_ptr: self.__rc_ptr }
        }
    }
    impl<T: ?Sized> crate::ops::Drop for Weak<T> {
        fn drop(&mut self) {
            if (self.__rc_ptr as *const u8 as usize) != 0 {
                unsafe {
                    (*self.__rc_ptr).weak -= 1;
                    if (*self.__rc_ptr).weak == 0 {
                        let align = crate::mem::align_of_val_raw(self.__rc_ptr as *const RcInner<T>);
                        crate::alloc::__dealloc_aligned(self.__rc_ptr as *mut u8, align);
                    }
                }
            }
        }
    }
}

impl char {
    pub fn escape_debug(self) -> crate::char::EscapeDebug {
        crate::char::EscapeDebug::new(self)
    }
    pub fn escape_default(self) -> crate::char::EscapeDefault {
        crate::char::EscapeDebug::new(self)
    }
    pub fn escape_unicode(self) -> crate::char::EscapeUnicode {
        crate::char::EscapeUnicode::new(self)
    }
    pub const fn is_ascii(&self) -> bool { (*self as u32) <= 0x7F }
    pub const fn is_ascii_alphabetic(&self) -> bool {
        let b = *self as u32;
        (b >= 65 && b <= 90) || (b >= 97 && b <= 122)
    }
    pub const fn is_ascii_uppercase(&self) -> bool {
        let b = *self as u32;
        b >= 65 && b <= 90
    }
    pub const fn is_ascii_lowercase(&self) -> bool {
        let b = *self as u32;
        b >= 97 && b <= 122
    }
    pub const fn is_ascii_digit(&self) -> bool {
        let b = *self as u32;
        b >= 48 && b <= 57
    }
    pub const fn is_ascii_alphanumeric(&self) -> bool {
        self.is_ascii_alphabetic() || self.is_ascii_digit()
    }
    pub const fn is_ascii_hexdigit(&self) -> bool {
        let b = *self as u32;
        (b >= 48 && b <= 57) || (b >= 65 && b <= 70) || (b >= 97 && b <= 102)
    }
    pub const fn is_ascii_whitespace(&self) -> bool {
        let b = *self as u32;
        b == 9 || b == 10 || b == 12 || b == 13 || b == 32
    }
    pub const fn is_ascii_control(&self) -> bool {
        let b = *self as u32;
        b <= 0x1F || b == 0x7F
    }
    pub const fn is_ascii_graphic(&self) -> bool {
        let b = *self as u32;
        b >= 0x21 && b <= 0x7E
    }
    pub const fn is_ascii_punctuation(&self) -> bool {
        self.is_ascii_graphic() && !self.is_ascii_alphanumeric()
    }
    pub const fn to_ascii_lowercase(&self) -> char {
        if self.is_ascii_uppercase() { ((*self as u8) + 32) as char } else { *self }
    }
    pub const fn to_ascii_uppercase(&self) -> char {
        if self.is_ascii_lowercase() { ((*self as u8) - 32) as char } else { *self }
    }
    pub fn make_ascii_lowercase(&mut self) {
        *self = self.to_ascii_lowercase();
    }
    pub fn make_ascii_uppercase(&mut self) {
        *self = self.to_ascii_uppercase();
    }
    pub const fn eq_ignore_ascii_case(&self, other: &char) -> bool {
        self.to_ascii_lowercase() == other.to_ascii_lowercase()
    }
    pub const fn is_whitespace(self) -> bool {
        let b = self as u32;
        if b == 9 || b == 10 || b == 11 || b == 12 || b == 13 || b == 32 { return true; }
        if b == 0x85 || b == 0xA0 || b == 0x1680 || b == 0x2028 || b == 0x2029 { return true; }
        if b == 0x202F || b == 0x205F || b == 0x3000 { return true; }
        b >= 0x2000 && b <= 0x200A
    }
    pub const fn is_control(self) -> bool {
        let b = self as u32;
        b <= 0x1F || (b >= 0x7F && b <= 0x9F)
    }
    pub const fn is_alphabetic(self) -> bool {
        let b = self as u32;
        if (b >= 65 && b <= 90) || (b >= 97 && b <= 122) { return true; }
        if b < 0x80 { return false; }
        if b == 0xAA || b == 0xB5 || b == 0xBA { return true; }
        if (b >= 0xC0 && b <= 0xD6) || (b >= 0xD8 && b <= 0xF6) || (b >= 0xF8 && b <= 0x2FF) { return true; }
        if (b >= 0x370 && b <= 0x377) || (b >= 0x37A && b <= 0x37D) || b == 0x37F { return true; }
        if (b >= 0x386 && b <= 0x3FF) && b != 0x387 && b != 0x38B && b != 0x38D && b != 0x3A2 { return true; }
        if b >= 0x400 && b <= 0x52F { return true; }
        if (b >= 0x531 && b <= 0x587) || (b >= 0x5D0 && b <= 0x5EA) || (b >= 0x620 && b <= 0x64A) { return true; }
        if (b >= 0x904 && b <= 0x939) || (b >= 0x1E00 && b <= 0x1FFF) { return true; }
        if (b >= 0x3041 && b <= 0x3096) || (b >= 0x309D && b <= 0x309F) || (b >= 0x30A1 && b <= 0x30FA) || (b >= 0x30FC && b <= 0x30FF) { return true; }
        if (b >= 0x3400 && b <= 0x4DBF) || (b >= 0x4E00 && b <= 0x9FFF) { return true; }
        if (b >= 0xAC00 && b <= 0xD7A3) || (b >= 0xF900 && b <= 0xFAFF) { return true; }
        (b >= 0xFF21 && b <= 0xFF3A) || (b >= 0xFF41 && b <= 0xFF5A)
    }
    pub const fn is_numeric(self) -> bool {
        let b = self as u32;
        if b >= 48 && b <= 57 { return true; }
        if b < 0x80 { return false; }
        if b == 0xB2 || b == 0xB3 || b == 0xB9 || (b >= 0xBC && b <= 0xBE) { return true; }
        if (b >= 0x660 && b <= 0x669) || (b >= 0x6F0 && b <= 0x6F9) { return true; }
        if (b >= 0x966 && b <= 0x96F) || (b >= 0x2070 && b <= 0x2089) { return true; }
        if (b >= 0x2150 && b <= 0x2189) || (b >= 0x2460 && b <= 0x249B) { return true; }
        b >= 0xFF10 && b <= 0xFF19
    }
    pub const fn is_alphanumeric(self) -> bool {
        self.is_alphabetic() || self.is_numeric()
    }
    pub const fn is_lowercase(self) -> bool {
        let b = self as u32;
        (b >= 97 && b <= 122) || (b >= 0xDF && b <= 0xF6) || (b >= 0xF8 && b <= 0xFF)
    }
    pub const fn is_uppercase(self) -> bool {
        let b = self as u32;
        (b >= 65 && b <= 90) || (b >= 0xC0 && b <= 0xD6) || (b >= 0xD8 && b <= 0xDE)
    }
    pub const fn is_titlecase(self) -> bool {
        let b = self as u32;
        b == 0x01C5
            || b == 0x01C8
            || b == 0x01CB
            || b == 0x01F2
            || (b >= 0x1F88 && b <= 0x1F8F)
            || (b >= 0x1F98 && b <= 0x1F9F)
            || (b >= 0x1FA8 && b <= 0x1FAF)
            || b == 0x1FBC
            || b == 0x1FCC
            || b == 0x1FFC
    }
    pub fn to_lowercase(self) -> crate::char::ToLowercase {
        crate::char::ToLowercase::new(self)
    }
    pub fn to_uppercase(self) -> crate::char::ToUppercase {
        crate::char::ToUppercase::new(self)
    }
    pub fn to_titlecase(self) -> crate::char::ToUppercase {
        crate::char::ToUppercase::new(self)
    }
    pub const fn len_utf8(self) -> usize {
        let code = self as u32;
        if code < 0x80 { 1 } else if code < 0x800 { 2 } else if code < 0x10000 { 3 } else { 4 }
    }
    pub const fn len_utf16(self) -> usize {
        if (self as u32) < 0x10000 { 1 } else { 2 }
    }
    pub fn encode_utf16(self, dst: &mut [u16]) -> &mut [u16] {
        let code = self as u32;
        if code < 0x10000 {
            dst[0] = code as u16;
            &mut dst[..1]
        } else {
            let adj = code - 0x10000;
            dst[0] = (0xD800 + (adj >> 10)) as u16;
            dst[1] = (0xDC00 + (adj & 0x3FF)) as u16;
            &mut dst[..2]
        }
    }
    pub const fn to_digit(self, radix: u32) -> crate::option::Option<u32> {
        let b = self as u32;
        let d = if b >= 48 && b <= 57 {
            b - 48
        } else if b >= 65 && b <= 90 {
            b - 65 + 10
        } else if b >= 97 && b <= 122 {
            b - 97 + 10
        } else {
            return crate::option::Option::None;
        };
        if d < radix { crate::option::Option::Some(d) } else { crate::option::Option::None }
    }
    pub const fn is_digit(self, radix: u32) -> bool {
        self.to_digit(radix).is_some()
    }
    pub fn encode_utf8(self, dst: &mut [u8]) -> &mut str {
        let c = self as u32;
        let n: usize = if c < 0x80 {
            dst[0] = c as u8;
            1usize
        } else if c < 0x800 {
            dst[0] = (0xC0 | (c >> 6)) as u8;
            dst[1] = (0x80 | (c & 0x3F)) as u8;
            2usize
        } else if c < 0x10000 {
            dst[0] = (0xE0 | (c >> 12)) as u8;
            dst[1] = (0x80 | ((c >> 6) & 0x3F)) as u8;
            dst[2] = (0x80 | (c & 0x3F)) as u8;
            3usize
        } else {
            dst[0] = (0xF0 | (c >> 18)) as u8;
            dst[1] = (0x80 | ((c >> 12) & 0x3F)) as u8;
            dst[2] = (0x80 | ((c >> 6) & 0x3F)) as u8;
            dst[3] = (0x80 | (c & 0x3F)) as u8;
            4usize
        };
        unsafe { crate::mem::transmute::<&mut [u8], &mut str>(&mut dst[..n]) }
    }
}

impl bool {
    pub fn then_some<T>(self, t: T) -> crate::option::Option<T> {
        if self {
            crate::option::Option::Some(t)
        } else {
            crate::option::Option::None
        }
    }
    pub fn then<T, F: FnOnce() -> T>(self, f: F) -> crate::option::Option<T> {
        if self {
            crate::option::Option::Some(f())
        } else {
            crate::option::Option::None
        }
    }
}

impl u8 {
    pub const fn is_ascii(&self) -> bool { *self <= 0x7F }
    pub const fn is_ascii_alphabetic(&self) -> bool {
        (*self >= 65 && *self <= 90) || (*self >= 97 && *self <= 122)
    }
    pub const fn is_ascii_uppercase(&self) -> bool { *self >= 65 && *self <= 90 }
    pub const fn is_ascii_lowercase(&self) -> bool { *self >= 97 && *self <= 122 }
    pub const fn is_ascii_digit(&self) -> bool { *self >= 48 && *self <= 57 }
    pub const fn is_ascii_alphanumeric(&self) -> bool {
        self.is_ascii_alphabetic() || self.is_ascii_digit()
    }
    pub const fn is_ascii_hexdigit(&self) -> bool {
        (*self >= 48 && *self <= 57) || (*self >= 65 && *self <= 70) || (*self >= 97 && *self <= 102)
    }
    pub const fn is_ascii_whitespace(&self) -> bool {
        *self == 9 || *self == 10 || *self == 12 || *self == 13 || *self == 32
    }
    pub const fn is_ascii_control(&self) -> bool { *self <= 0x1F || *self == 0x7F }
    pub const fn is_ascii_graphic(&self) -> bool { *self >= 0x21 && *self <= 0x7E }
    pub const fn is_ascii_punctuation(&self) -> bool {
        self.is_ascii_graphic() && !self.is_ascii_alphanumeric()
    }
    pub const fn to_ascii_lowercase(&self) -> u8 {
        if self.is_ascii_uppercase() { *self + 32 } else { *self }
    }
    pub const fn to_ascii_uppercase(&self) -> u8 {
        if self.is_ascii_lowercase() { *self - 32 } else { *self }
    }
    pub fn make_ascii_lowercase(&mut self) {
        *self = self.to_ascii_lowercase();
    }
    pub fn make_ascii_uppercase(&mut self) {
        *self = self.to_ascii_uppercase();
    }
    pub const fn eq_ignore_ascii_case(&self, other: &u8) -> bool {
        self.to_ascii_lowercase() == other.to_ascii_lowercase()
    }
}

impl crate::fmt::Display for str {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        f.pad(self)
    }
}
impl crate::fmt::Debug for str {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        crate::fmt::__write_str_debug(f, self)
    }
}
impl crate::fmt::Display for &str {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        f.pad(*self)
    }
}
impl crate::fmt::Debug for &str {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        crate::fmt::__write_str_debug(f, *self)
    }
}
impl crate::fmt::Display for bool {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        crate::fmt::__write_bool(f, *self)
    }
}
impl crate::fmt::Debug for bool {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        crate::fmt::__write_bool(f, *self)
    }
}
impl crate::fmt::Display for char {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        crate::fmt::__write_char(f, *self)
    }
}
impl crate::fmt::Debug for char {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        crate::fmt::__write_char_debug(f, *self)
    }
}
impl crate::fmt::Display for i8 { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_i64_dec(f, *self as i64, f.__width, f.__zero_pad) } }
impl crate::fmt::Display for i16 { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_i64_dec(f, *self as i64, f.__width, f.__zero_pad) } }
impl crate::fmt::Display for i32 { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_i64_dec(f, *self as i64, f.__width, f.__zero_pad) } }
impl crate::fmt::Display for i64 { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_i64_dec(f, *self, f.__width, f.__zero_pad) } }
impl crate::fmt::Display for isize { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_i64_dec(f, *self as i64, f.__width, f.__zero_pad) } }
impl crate::fmt::Display for u8 { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_u64_dec(f, *self as u64, f.__width, f.__zero_pad) } }
impl crate::fmt::Display for u16 { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_u64_dec(f, *self as u64, f.__width, f.__zero_pad) } }
impl crate::fmt::Display for u32 { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_u64_dec(f, *self as u64, f.__width, f.__zero_pad) } }
impl crate::fmt::Display for u64 { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_u64_dec(f, *self, f.__width, f.__zero_pad) } }
impl crate::fmt::Display for usize { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_u64_dec(f, *self as u64, f.__width, f.__zero_pad) } }
impl crate::fmt::Display for f32 { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_f32(f, *self, -1) } }
impl crate::fmt::Display for f64 { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_f64(f, *self, -1) } }
impl crate::fmt::Display for i128 { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_i128_dec(f, *self, f.__width, f.__zero_pad) } }
impl crate::fmt::Display for u128 { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_u128_dec(f, *self, f.__width, f.__zero_pad) } }
impl crate::fmt::Debug for i8 { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_i64_dec(f, *self as i64, f.__width, f.__zero_pad) } }
impl crate::fmt::Debug for i16 { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_i64_dec(f, *self as i64, f.__width, f.__zero_pad) } }
impl crate::fmt::Debug for i32 { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_i64_dec(f, *self as i64, f.__width, f.__zero_pad) } }
impl crate::fmt::Debug for i64 { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_i64_dec(f, *self, f.__width, f.__zero_pad) } }
impl crate::fmt::Debug for i128 { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_i128_dec(f, *self, f.__width, f.__zero_pad) } }
impl crate::fmt::Debug for isize { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_i64_dec(f, *self as i64, f.__width, f.__zero_pad) } }
impl crate::fmt::Debug for u8 { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_u64_dec(f, *self as u64, f.__width, f.__zero_pad) } }
impl crate::fmt::Debug for u16 { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_u64_dec(f, *self as u64, f.__width, f.__zero_pad) } }
impl crate::fmt::Debug for u32 { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_u64_dec(f, *self as u64, f.__width, f.__zero_pad) } }
impl crate::fmt::Debug for u64 { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_u64_dec(f, *self, f.__width, f.__zero_pad) } }
impl crate::fmt::Debug for u128 { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_u128_dec(f, *self, f.__width, f.__zero_pad) } }
impl crate::fmt::Debug for usize { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_u64_dec(f, *self as u64, f.__width, f.__zero_pad) } }
impl crate::fmt::Debug for f32 { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_f32(f, *self, -1) } }
impl crate::fmt::Debug for f64 { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::__write_f64(f, *self, -1) } }
impl crate::fmt::Debug for () { fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::Write::write_str(f, "()") } }
impl<T: crate::fmt::Display + ?Sized> crate::fmt::Display for &T {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::Display::fmt(*self, f) }
}
impl<T: crate::fmt::Display + ?Sized> crate::fmt::Display for &mut T {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::Display::fmt(&**self, f) }
}
impl<T: crate::fmt::Debug + ?Sized> crate::fmt::Debug for &T {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::Debug::fmt(*self, f) }
}
impl<T: crate::fmt::Debug + ?Sized> crate::fmt::Debug for &mut T {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::Debug::fmt(&**self, f) }
}
impl<T: crate::fmt::Display + ?Sized> crate::fmt::Display for crate::boxed::Box<T> {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::Display::fmt(&**self, f) }
}
impl<T: crate::fmt::Debug + ?Sized> crate::fmt::Debug for crate::boxed::Box<T> {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::Debug::fmt(&**self, f) }
}
impl<T: crate::fmt::Display + ?Sized> crate::fmt::Display for crate::rc::Rc<T> {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::Display::fmt(&**self, f) }
}
impl<T: crate::fmt::Debug + ?Sized> crate::fmt::Debug for crate::rc::Rc<T> {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::Debug::fmt(&**self, f) }
}
impl<T: crate::fmt::Display + ?Sized> crate::fmt::Display for crate::sync::Arc<T> {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::Display::fmt(&**self, f) }
}
impl<T: crate::fmt::Debug + ?Sized> crate::fmt::Debug for crate::sync::Arc<T> {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { crate::fmt::Debug::fmt(&**self, f) }
}
impl<T: crate::fmt::Debug> crate::fmt::Debug for crate::vec::Vec<T> {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        let mut list = f.debug_list();
        let s = self.as_slice();
        let mut i: usize = 0;
        while i < s.len() {
            list.entry(&s[i]);
            i += 1;
        }
        list.finish()
    }
}
impl<T> crate::fmt::Debug for crate::marker::PhantomData<T> {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        crate::fmt::Write::write_str(f, "PhantomData")
    }
}
impl<T: ?Sized> crate::fmt::Debug for *const T {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        crate::fmt::__write_u64_hex(f, (*self as *const u8) as usize as u64, true, false, 0, false)
    }
}
impl<T: ?Sized> crate::fmt::Debug for *mut T {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        crate::fmt::__write_u64_hex(f, (*self as *const u8) as usize as u64, true, false, 0, false)
    }
}
impl<T: ?Sized> crate::cmp::PartialEq for *const T {
    fn eq(&self, other: &*const T) -> bool { (*self as *const u8 as usize) == (*other as *const u8 as usize) }
}
impl<T: ?Sized> crate::cmp::Eq for *const T {}
impl<T: ?Sized> crate::cmp::PartialOrd for *const T {
    fn partial_cmp(&self, other: &*const T) -> crate::option::Option<crate::cmp::Ordering> {
        crate::option::Option::Some(crate::cmp::Ord::cmp(self, other))
    }
}
impl<T: ?Sized> crate::cmp::Ord for *const T {
    fn cmp(&self, other: &*const T) -> crate::cmp::Ordering {
        let a = *self as *const u8 as usize;
        let b = *other as *const u8 as usize;
        if a < b { crate::cmp::Ordering::Less }
        else if a > b { crate::cmp::Ordering::Greater }
        else { crate::cmp::Ordering::Equal }
    }
}
impl<T: ?Sized> crate::hash::Hash for *const T {
    fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
        state.write_usize(*self as *const u8 as usize);
    }
}
impl<T: ?Sized> crate::cmp::PartialEq for *mut T {
    fn eq(&self, other: &*mut T) -> bool { (*self as *const u8 as usize) == (*other as *const u8 as usize) }
}
impl<T: ?Sized> crate::cmp::Eq for *mut T {}
impl<T: ?Sized> crate::cmp::PartialOrd for *mut T {
    fn partial_cmp(&self, other: &*mut T) -> crate::option::Option<crate::cmp::Ordering> {
        crate::option::Option::Some(crate::cmp::Ord::cmp(self, other))
    }
}
impl<T: ?Sized> crate::cmp::Ord for *mut T {
    fn cmp(&self, other: &*mut T) -> crate::cmp::Ordering {
        let a = *self as *const u8 as usize;
        let b = *other as *const u8 as usize;
        if a < b { crate::cmp::Ordering::Less }
        else if a > b { crate::cmp::Ordering::Greater }
        else { crate::cmp::Ordering::Equal }
    }
}
impl<T: ?Sized> crate::hash::Hash for *mut T {
    fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
        state.write_usize(*self as *const u8 as usize);
    }
}
#[doc(hidden)]
pub struct __FnPtrImpl<F>(crate::marker::PhantomData<F>);
impl<__F> crate::cmp::PartialEq for __FnPtrImpl<__F> {
    fn eq(&self, other: &Self) -> bool {
        (*self as usize) == (*other as usize)
    }
}
impl<__F> crate::cmp::Eq for __FnPtrImpl<__F> {}
impl<__F> crate::cmp::PartialOrd for __FnPtrImpl<__F> {
    fn partial_cmp(&self, other: &Self) -> crate::option::Option<crate::cmp::Ordering> {
        crate::option::Option::Some(crate::cmp::Ord::cmp(self, other))
    }
}
impl<__F> crate::cmp::Ord for __FnPtrImpl<__F> {
    fn cmp(&self, other: &Self) -> crate::cmp::Ordering {
        let a = *self as usize;
        let b = *other as usize;
        if a < b { crate::cmp::Ordering::Less }
        else if a > b { crate::cmp::Ordering::Greater }
        else { crate::cmp::Ordering::Equal }
    }
}
impl<__F> crate::hash::Hash for __FnPtrImpl<__F> {
    fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
        state.write_usize(*self as usize);
    }
}
impl<__F> crate::fmt::Debug for __FnPtrImpl<__F> {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        crate::fmt::__write_u64_hex(f, (*self as usize) as u64, true, false, 0, false)
    }
}
impl<__F> crate::fmt::Pointer for __FnPtrImpl<__F> {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        crate::fmt::__write_u64_hex(f, (*self as usize) as u64, true, false, 0, false)
    }
}
impl<A: crate::fmt::Debug> crate::fmt::Debug for (A,) {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        let _ = crate::fmt::Write::write_str(f, "(");
        let _ = crate::fmt::Debug::fmt(&self.0, f);
        crate::fmt::Write::write_str(f, ",)")
    }
}
impl<A: crate::fmt::Debug, B: crate::fmt::Debug> crate::fmt::Debug for (A, B) {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        let _ = crate::fmt::Write::write_str(f, "(");
        let _ = crate::fmt::Debug::fmt(&self.0, f);
        let _ = crate::fmt::Write::write_str(f, ", ");
        let _ = crate::fmt::Debug::fmt(&self.1, f);
        crate::fmt::Write::write_str(f, ")")
    }
}
impl<A: crate::fmt::Debug, B: crate::fmt::Debug, C: crate::fmt::Debug> crate::fmt::Debug for (A, B, C) {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        let _ = crate::fmt::Write::write_str(f, "(");
        let _ = crate::fmt::Debug::fmt(&self.0, f);
        let _ = crate::fmt::Write::write_str(f, ", ");
        let _ = crate::fmt::Debug::fmt(&self.1, f);
        let _ = crate::fmt::Write::write_str(f, ", ");
        let _ = crate::fmt::Debug::fmt(&self.2, f);
        crate::fmt::Write::write_str(f, ")")
    }
}
impl<A: crate::fmt::Debug, B: crate::fmt::Debug, C: crate::fmt::Debug, D: crate::fmt::Debug> crate::fmt::Debug for (A, B, C, D) {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        let _ = crate::fmt::Write::write_str(f, "(");
        let _ = crate::fmt::Debug::fmt(&self.0, f);
        let _ = crate::fmt::Write::write_str(f, ", ");
        let _ = crate::fmt::Debug::fmt(&self.1, f);
        let _ = crate::fmt::Write::write_str(f, ", ");
        let _ = crate::fmt::Debug::fmt(&self.2, f);
        let _ = crate::fmt::Write::write_str(f, ", ");
        let _ = crate::fmt::Debug::fmt(&self.3, f);
        crate::fmt::Write::write_str(f, ")")
    }
}
impl<A: crate::fmt::Debug, B: crate::fmt::Debug, C: crate::fmt::Debug, D: crate::fmt::Debug, E: crate::fmt::Debug> crate::fmt::Debug for (A, B, C, D, E) {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        let _ = crate::fmt::Write::write_str(f, "(");
        let _ = crate::fmt::Debug::fmt(&self.0, f);
        let _ = crate::fmt::Write::write_str(f, ", ");
        let _ = crate::fmt::Debug::fmt(&self.1, f);
        let _ = crate::fmt::Write::write_str(f, ", ");
        let _ = crate::fmt::Debug::fmt(&self.2, f);
        let _ = crate::fmt::Write::write_str(f, ", ");
        let _ = crate::fmt::Debug::fmt(&self.3, f);
        let _ = crate::fmt::Write::write_str(f, ", ");
        let _ = crate::fmt::Debug::fmt(&self.4, f);
        crate::fmt::Write::write_str(f, ")")
    }
}
impl<A: crate::fmt::Debug, B: crate::fmt::Debug, C: crate::fmt::Debug, D: crate::fmt::Debug, E: crate::fmt::Debug, F: crate::fmt::Debug> crate::fmt::Debug for (A, B, C, D, E, F) {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        let _ = crate::fmt::Write::write_str(f, "(");
        let _ = crate::fmt::Debug::fmt(&self.0, f);
        let _ = crate::fmt::Write::write_str(f, ", ");
        let _ = crate::fmt::Debug::fmt(&self.1, f);
        let _ = crate::fmt::Write::write_str(f, ", ");
        let _ = crate::fmt::Debug::fmt(&self.2, f);
        let _ = crate::fmt::Write::write_str(f, ", ");
        let _ = crate::fmt::Debug::fmt(&self.3, f);
        let _ = crate::fmt::Write::write_str(f, ", ");
        let _ = crate::fmt::Debug::fmt(&self.4, f);
        let _ = crate::fmt::Write::write_str(f, ", ");
        let _ = crate::fmt::Debug::fmt(&self.5, f);
        crate::fmt::Write::write_str(f, ")")
    }
}
macro_rules! __impl_tuple_debug {
    ($(($($t:ident : $idx:tt),+)),* $(,)?) => {$(
        impl<$($t: crate::fmt::Debug),+> crate::fmt::Debug for ($($t,)+) {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                let mut d = f.debug_tuple("");
                $(d.field(&self.$idx);)+
                d.finish()
            }
        }
    )*};
}
__impl_tuple_debug!(
    (T0: 0, T1: 1, T2: 2, T3: 3, T4: 4, T5: 5, T6: 6),
    (T0: 0, T1: 1, T2: 2, T3: 3, T4: 4, T5: 5, T6: 6, T7: 7),
    (T0: 0, T1: 1, T2: 2, T3: 3, T4: 4, T5: 5, T6: 6, T7: 7, T8: 8),
    (T0: 0, T1: 1, T2: 2, T3: 3, T4: 4, T5: 5, T6: 6, T7: 7, T8: 8, T9: 9),
    (T0: 0, T1: 1, T2: 2, T3: 3, T4: 4, T5: 5, T6: 6, T7: 7, T8: 8, T9: 9, T10: 10),
    (T0: 0, T1: 1, T2: 2, T3: 3, T4: 4, T5: 5, T6: 6, T7: 7, T8: 8, T9: 9, T10: 10, T11: 11),
);
impl<T: crate::fmt::Debug> crate::fmt::Debug for &[T] {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        let mut list = f.debug_list();
        let mut i: usize = 0;
        while i < self.len() {
            list.entry(&(*self)[i]);
            i += 1;
        }
        list.finish()
    }
}
impl<T: crate::fmt::Debug> crate::fmt::Debug for [T] {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        let mut list = f.debug_list();
        let mut i: usize = 0;
        while i < self.len() {
            list.entry(&self[i]);
            i += 1;
        }
        list.finish()
    }
}
impl<T: crate::fmt::Debug, const N: usize> crate::fmt::Debug for [T; N] {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        let mut list = f.debug_list();
        let mut i: usize = 0;
        while i < N {
            list.entry(&self[i]);
            i += 1;
        }
        list.finish()
    }
}
impl crate::fmt::Display for str {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        f.pad(self)
    }
}
impl crate::fmt::Debug for str {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        let s: &str = self;
        crate::fmt::Debug::fmt(&s, f)
    }
}

