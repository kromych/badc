pub mod borrow {
    pub trait Borrow<Borrowed: ?Sized> {
        fn borrow(&self) -> &Borrowed;
    }

    pub trait BorrowMut<Borrowed: ?Sized>: Borrow<Borrowed> {
        fn borrow_mut(&mut self) -> &mut Borrowed;
    }

    const impl<T: ?Sized> Borrow<T> for T {
        #[inline]
        fn borrow(&self) -> &T { self }
    }
    const impl<T: ?Sized> Borrow<T> for &T {
        #[inline]
        fn borrow(&self) -> &T { &**self }
    }
    const impl<T: ?Sized> Borrow<T> for &mut T {
        #[inline]
        fn borrow(&self) -> &T { &**self }
    }
    const impl<T: ?Sized> BorrowMut<T> for T {
        #[inline]
        fn borrow_mut(&mut self) -> &mut T { self }
    }
    const impl<T: ?Sized> BorrowMut<T> for &mut T {
        #[inline]
        fn borrow_mut(&mut self) -> &mut T { &mut **self }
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

    impl BorrowMut<str> for crate::string::String {
        #[inline]
        fn borrow_mut(&mut self) -> &mut str { self.as_mut_str() }
    }
    impl<T> BorrowMut<[T]> for crate::vec::Vec<T> {
        #[inline]
        fn borrow_mut(&mut self) -> &mut [T] { self.as_mut_slice() }
    }
    impl<T: ?Sized> BorrowMut<T> for crate::boxed::Box<T> {
        #[inline]
        fn borrow_mut(&mut self) -> &mut T { unsafe { &mut *self.__ptr } }
    }

    pub trait ToOwned {
        type Owned: Borrow<Self>;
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

    pub enum Cow<'a, B: ToOwned + ?Sized + 'a> {
        Borrowed(&'a B),
        Owned(<B as ToOwned>::Owned),
    }

    impl<B: ToOwned + ?Sized> Cow<'_, B> {
        #[unstable(feature = "cow_is_borrowed")]
        pub const fn is_borrowed(&self) -> bool { matches!(self, Cow::Borrowed(_)) }
        #[unstable(feature = "cow_is_borrowed")]
        pub const fn is_owned(&self) -> bool { matches!(self, Cow::Owned(_)) }
        pub fn into_owned(self) -> <B as ToOwned>::Owned {
            match self {
                Cow::Borrowed(borrowed) => borrowed.to_owned(),
                Cow::Owned(owned) => owned,
            }
        }
        pub fn to_mut(&mut self) -> &mut <B as ToOwned>::Owned {
            if let Cow::Borrowed(borrowed) = *self {
                *self = Cow::Owned(borrowed.to_owned());
            }
            match self {
                Cow::Owned(owned) => owned,
                Cow::Borrowed(_) => unreachable!(),
            }
        }
    }

    // Only for types whose `Owned` implements `Borrow` in this library.
    unsafe impl<T: Clone> crate::ops::DerefPure for Cow<'_, T> {}
    unsafe impl crate::ops::DerefPure for Cow<'_, str> {}
    unsafe impl<T: Clone> crate::ops::DerefPure for Cow<'_, [T]> {}

    impl<B: ToOwned + ?Sized> crate::ops::Deref for Cow<'_, B> {
        type Target = B;
        #[inline]
        fn deref(&self) -> &B {
            match self {
                Cow::Borrowed(borrowed) => borrowed,
                Cow::Owned(owned) => Borrow::borrow(owned),
            }
        }
    }
    impl<B: ToOwned + ?Sized> crate::convert::AsRef<B> for Cow<'_, B> {
        fn as_ref(&self) -> &B { &**self }
    }
    impl<'a, B: ToOwned + ?Sized> Borrow<B> for Cow<'a, B> {
        fn borrow(&self) -> &B { &**self }
    }
    impl<B: ToOwned + ?Sized> crate::clone::Clone for Cow<'_, B> {
        fn clone(&self) -> Self {
            match self {
                Cow::Borrowed(borrowed) => Cow::Borrowed(borrowed),
                Cow::Owned(owned) => {
                    let borrowed: &B = Borrow::borrow(owned);
                    Cow::Owned(borrowed.to_owned())
                }
            }
        }
    }
    impl<B: ToOwned + ?Sized> crate::default::Default for Cow<'_, B>
    where
        <B as ToOwned>::Owned: crate::default::Default,
    {
        fn default() -> Self { Cow::Owned(crate::default::Default::default()) }
    }
    impl<'a, 'b, B: ToOwned + ?Sized, C: ToOwned + ?Sized> crate::cmp::PartialEq<Cow<'b, C>> for Cow<'a, B>
    where
        B: crate::cmp::PartialEq<C>,
    {
        #[inline]
        fn eq(&self, other: &Cow<'b, C>) -> bool { crate::cmp::PartialEq::eq(&**self, &**other) }
    }
    impl<B: crate::cmp::Eq + ToOwned + ?Sized> crate::cmp::Eq for Cow<'_, B> {}
    impl<'a, B: crate::cmp::PartialOrd + ToOwned + ?Sized> crate::cmp::PartialOrd for Cow<'a, B> {
        #[inline]
        fn partial_cmp(&self, other: &Cow<'a, B>) -> crate::option::Option<crate::cmp::Ordering> {
            crate::cmp::PartialOrd::partial_cmp(&**self, &**other)
        }
    }
    impl<B: crate::cmp::Ord + ToOwned + ?Sized> crate::cmp::Ord for Cow<'_, B> {
        #[inline]
        fn cmp(&self, other: &Self) -> crate::cmp::Ordering { crate::cmp::Ord::cmp(&**self, &**other) }
    }
    impl<B: crate::hash::Hash + ToOwned + ?Sized> crate::hash::Hash for Cow<'_, B> {
        #[inline]
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) { crate::hash::Hash::hash(&**self, state) }
    }
    macro_rules! __format_cow {
        ($($trait:ident)*) => { $(
            impl<B: crate::fmt::$trait + ToOwned + ?Sized> crate::fmt::$trait for Cow<'_, B>
            where
                <B as ToOwned>::Owned: crate::fmt::$trait,
            {
                fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
                    match self {
                        Cow::Borrowed(borrowed) => crate::fmt::$trait::fmt(borrowed, f),
                        Cow::Owned(owned) => crate::fmt::$trait::fmt(owned, f),
                    }
                }
            }
        )* };
    }
    __format_cow!(Debug Display);

    impl<T: crate::clone::Clone> crate::convert::From<&[T]> for Cow<[T]> {
        fn from(s: &[T]) -> Cow<[T]> { Cow::Borrowed(s) }
    }
    impl<T: crate::clone::Clone> crate::convert::From<crate::vec::Vec<T>> for Cow<[T]> {
        fn from(v: crate::vec::Vec<T>) -> Cow<[T]> { Cow::Owned(v) }
    }
    impl<T: crate::clone::Clone, const N: usize> crate::convert::From<&[T; N]> for Cow<[T]> {
        fn from(s: &[T; N]) -> Cow<[T]> { Cow::Borrowed(s) }
    }
    impl<T: crate::clone::Clone> crate::convert::From<&crate::vec::Vec<T>> for Cow<[T]> {
        fn from(v: &crate::vec::Vec<T>) -> Cow<[T]> { Cow::Borrowed(v.as_slice()) }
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
        #[cfg(not(badc_next))]
        fn to_string(&self) -> String {
            let mut s = String::new();
            let mut f = crate::fmt::__make_formatter(&mut s);
            let _ = crate::fmt::Display::fmt(self, &mut f);
            s
        }
        #[cfg(badc_next)]
        fn to_string(&self) -> String {
            let mut s = String::new();
            let mut f = crate::fmt::FormattingOptions::new().create_formatter(&mut s);
            crate::fmt::Display::fmt(self, &mut f)
                .expect("a Display implementation returned an error unexpectedly");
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
            self.vec.into_raw_parts()
        }

        pub fn with_capacity(capacity: usize) -> String {
            String {
                vec: crate::vec::Vec::with_capacity(capacity),
            }
        }

        #[inline]
        pub const fn len(&self) -> usize {
            self.vec.len()
        }

        #[inline]
        pub const fn is_empty(&self) -> bool {
            self.vec.is_empty()
        }

        #[inline]
        pub const fn capacity(&self) -> usize {
            self.vec.capacity()
        }

        pub fn reserve(&mut self, additional: usize) {
            self.vec.reserve(additional);
        }

        pub fn reserve_exact(&mut self, additional: usize) {
            self.vec.reserve_exact(additional);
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

        pub fn shrink_to_fit(&mut self) {
            self.vec.shrink_to_fit();
        }

        pub fn shrink_to(&mut self, min_capacity: usize) {
            self.vec.shrink_to(min_capacity);
        }

        pub fn insert(&mut self, idx: usize, ch: char) {
            self.insert_str(idx, ch.encode_utf8(&mut [0u8; 4]));
        }

        pub fn insert_str(&mut self, idx: usize, string: &str) {
            assert!(self.is_char_boundary(idx));
            let (len, n) = (self.len(), string.len());
            self.vec.reserve(n);
            unsafe {
                let p = self.vec.as_mut_ptr().add(idx);
                crate::ptr::copy(p as *const u8, p.add(n), len - idx);
                crate::ptr::copy_nonoverlapping(string.as_ptr(), p, n);
                self.vec.set_len(len + n);
            }
        }

        pub fn remove(&mut self, idx: usize) -> char {
            let Option::Some(ch) = self.as_str()[idx..].chars().next() else {
                panic!("cannot remove a char from the end of a string");
            };
            let (len, next) = (self.len(), idx + ch.len_utf8());
            unsafe {
                let p = self.vec.as_mut_ptr();
                crate::ptr::copy(p.add(next) as *const u8, p.add(idx), len - next);
                self.vec.set_len(len - (next - idx));
            }
            ch
        }

        #[inline]
        pub const fn as_bytes(&self) -> &[u8] {
            self.vec.as_slice()
        }

        #[inline]
        pub const unsafe fn as_mut_vec(&mut self) -> &mut crate::vec::Vec<u8> {
            &mut self.vec
        }

        #[inline]
        pub fn as_ptr(&self) -> *const u8 {
            self.vec.as_ptr()
        }

        #[inline]
        pub const fn as_str(&self) -> &str {
            unsafe { crate::str::from_utf8_unchecked(self.vec.as_slice()) }
        }

        #[inline]
        pub const fn as_mut_str(&mut self) -> &mut str {
            unsafe { crate::str::from_utf8_unchecked_mut(self.vec.as_mut_slice()) }
        }

        #[inline]
        pub fn push_str(&mut self, string: &str) {
            let (len, n) = (self.len(), string.len());
            self.vec.reserve(n);
            unsafe {
                crate::ptr::copy_nonoverlapping(string.as_ptr(), self.vec.as_mut_ptr().add(len), n);
                self.vec.set_len(len + n);
            }
        }

        pub fn extend_from_within<R: crate::ops::RangeBounds<usize>>(&mut self, src: R) {
            let src = crate::slice::range(src, ..self.len());
            assert!(self.is_char_boundary(src.start));
            assert!(self.is_char_boundary(src.end));
            self.vec.extend_from_within(src);
        }

        pub fn push(&mut self, ch: char) {
            if ch.is_ascii() {
                self.vec.push(ch as u8);
            } else {
                self.push_str(ch.encode_utf8(&mut [0u8; 4]));
            }
        }

        pub fn clear(&mut self) {
            self.vec.clear();
        }

        pub fn retain<F: FnMut(char) -> bool>(&mut self, mut f: F) {
            /// Closes the gap of removed characters, also when `f` panics.
            struct SetLenOnDrop<'a> {
                s: &'a mut String,
                idx: usize,
                del_bytes: usize,
            }
            impl crate::ops::Drop for SetLenOnDrop<'_> {
                fn drop(&mut self) {
                    let new_len = self.idx - self.del_bytes;
                    unsafe { self.s.vec.set_len(new_len) };
                }
            }
            let len = self.len();
            let mut guard = SetLenOnDrop { s: self, idx: 0, del_bytes: 0 };
            while guard.idx < len {
                let rest = unsafe { guard.s.as_str().get_unchecked(guard.idx..len) };
                let ch = rest.chars().next().unwrap();
                let ch_len = ch.len_utf8();
                if !f(ch) {
                    guard.del_bytes += ch_len;
                } else if guard.del_bytes > 0 {
                    unsafe {
                        let p = guard.s.vec.as_mut_ptr().add(guard.idx);
                        crate::ptr::copy(p as *const u8, p.sub(guard.del_bytes), ch_len);
                    }
                }
                guard.idx += ch_len;
            }
        }

        pub fn truncate(&mut self, new_len: usize) {
            if new_len <= self.len() {
                assert!(self.is_char_boundary(new_len));
                self.vec.truncate(new_len);
            }
        }

        pub fn replace_range<R: crate::ops::RangeBounds<usize>>(&mut self, range: R, replace_with: &str) {
            let range = crate::slice::range(range, ..self.len());
            assert!(self.is_char_boundary(range.start));
            assert!(self.is_char_boundary(range.end));
            let tail = self.split_off(range.end);
            self.vec.truncate(range.start);
            self.push_str(replace_with);
            self.push_str(&tail);
        }

        pub fn split_off(&mut self, at: usize) -> String {
            assert!(self.is_char_boundary(at));
            String {
                vec: self.vec.split_off(at),
            }
        }

        pub const fn into_bytes(self) -> crate::vec::Vec<u8> {
            self.vec
        }

        pub fn into_boxed_str(self) -> crate::boxed::Box<str> {
            let bytes = crate::boxed::Box::into_raw(self.vec.into_boxed_slice());
            unsafe { crate::boxed::Box::from_raw(bytes as *mut str) }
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
                        return crate::result::Result::Err(FromUtf16Error::__new());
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
        pub fn from_utf8_lossy(v: &[u8]) -> crate::borrow::Cow<'_, str> {
            let mut chunks = v.utf8_chunks();
            let Option::Some(first) = chunks.next() else {
                return crate::borrow::Cow::Borrowed("");
            };
            if first.invalid().is_empty() {
                return crate::borrow::Cow::Borrowed(first.valid());
            }
            let mut out = String::with_capacity(v.len());
            out.push_str(first.valid());
            out.push('\u{FFFD}');
            for chunk in chunks {
                out.push_str(chunk.valid());
                if !chunk.invalid().is_empty() {
                    out.push('\u{FFFD}');
                }
            }
            crate::borrow::Cow::Owned(out)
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
            let ch = self.as_str().chars().next_back()?;
            let new_len = self.len() - ch.len_utf8();
            unsafe { self.vec.set_len(new_len) };
            Option::Some(ch)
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

    const impl crate::default::Default for String {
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
            crate::fmt::Debug::fmt(self.as_str(), f)
        }
    }

    unsafe impl crate::ops::DerefPure for String {}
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
            let crate::ops::Range { start, end } = crate::slice::range(range, ..len);
            assert!(self.is_char_boundary(start));
            assert!(self.is_char_boundary(end));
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
            let len = s.len();
            let ptr = crate::boxed::Box::into_raw(s) as *mut u8;
            unsafe { String::from_raw_parts(ptr, len, len) }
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
    impl FromUtf16Error {
        pub(crate) const fn __new() -> Self { FromUtf16Error(()) }
    }
    impl crate::fmt::Display for FromUtf16Error {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "invalid utf-16: lone surrogate found")
        }
    }
    impl crate::error::Error for FromUtf16Error {}

    impl crate::cmp::PartialEq for String {
        #[inline]
        fn eq(&self, other: &String) -> bool { self.as_str() == other.as_str() }
    }
    impl crate::cmp::Eq for String {}
    /// Compares string types as `str`, in both orders.
    macro_rules! __str_eq {
        ($($a:ty, $b:ty;)*) => { $(
            impl PartialEq<$b> for $a {
                #[inline]
                fn eq(&self, other: &$b) -> bool { self[..] == other[..] }
            }
            impl PartialEq<$a> for $b {
                #[inline]
                fn eq(&self, other: &$a) -> bool { self[..] == other[..] }
            }
        )* };
    }
    __str_eq! {
        String, str;
        String, &str;
        crate::borrow::Cow<'_, str>, str;
        crate::borrow::Cow<'_, str>, &str;
        crate::borrow::Cow<'_, str>, String;
    }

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
    /// A reference count of `Rc`.
    pub struct __RcCount(crate::cell::Cell<usize>);
    impl __RcCount {
        const fn new(count: usize) -> __RcCount { __RcCount(crate::cell::Cell::new(count)) }
        #[inline]
        fn get(&self) -> usize { self.0.get() }
        #[inline]
        fn set(&self, count: usize) { self.0.set(count) }
        #[inline]
        fn increment(&self) {
            let count = self.0.get();
            if count == usize::MAX {
                crate::process::abort();
            }
            self.0.set(count + 1);
        }
        #[inline]
        fn increment_when_unlocked(&self) { self.increment() }
        fn increment_if_nonzero(&self) -> bool {
            if self.0.get() == 0 {
                return false;
            }
            self.increment();
            true
        }
        /// Whether the count is 0 now.
        #[inline]
        fn decrement(&self) -> bool {
            self.0.set(self.0.get() - 1);
            self.0.get() == 0
        }
        /// Replaces the count 1 by `count`; `false` for another count.
        #[inline]
        fn swap_if_one(&self, count: usize) -> bool {
            let one = self.0.get() == 1;
            if one {
                self.0.set(count);
            }
            one
        }
    }

    __shared_pointer!(Rc, RcInner, __rc_ptr, __RcCount, dyn crate::any::Any);
}

#[cfg(not(badc_next))]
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
    pub const fn make_ascii_lowercase(&mut self) {
        *self = self.to_ascii_lowercase();
    }
    pub const fn make_ascii_uppercase(&mut self) {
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
    pub const fn encode_utf16(self, dst: &mut [u16]) -> &mut [u16] {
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
        assert!(
            radix >= 2 && radix <= 36,
            "to_digit: invalid radix -- radix must be in the range 2 to 36 inclusive"
        );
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
    pub const fn encode_utf8(self, dst: &mut [u8]) -> &mut str {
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
    pub const fn toggle(&mut self) {
        *self = !*self;
    }
    pub const fn then_some<T>(self, t: T) -> crate::option::Option<T> {
        if self {
            crate::option::Option::Some(t)
        } else {
            crate::option::Option::None
        }
    }
    pub const fn then<T, F: FnOnce() -> T>(self, f: F) -> crate::option::Option<T> {
        if self {
            crate::option::Option::Some(f())
        } else {
            crate::option::Option::None
        }
    }
}

impl u8 {
    pub fn escape_ascii(self) -> crate::ascii::EscapeDefault {
        crate::ascii::escape_default(self)
    }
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
    pub const fn make_ascii_lowercase(&mut self) {
        *self = self.to_ascii_lowercase();
    }
    pub const fn make_ascii_uppercase(&mut self) {
        *self = self.to_ascii_uppercase();
    }
    pub const fn eq_ignore_ascii_case(&self, other: &u8) -> bool {
        self.to_ascii_lowercase() == other.to_ascii_lowercase()
    }
}

macro_rules! __raw_pointer {
    ($($ptr:ty)*) => { $(
        impl<T: ?Sized> crate::cmp::PartialEq for $ptr {
            #[inline]
            fn eq(&self, other: &$ptr) -> bool { *self == *other }
        }
        impl<T: ?Sized> crate::cmp::Eq for $ptr {}
        impl<T: ?Sized> crate::cmp::PartialOrd for $ptr {
            #[inline]
            fn partial_cmp(&self, other: &$ptr) -> Option<crate::cmp::Ordering> {
                Some(crate::cmp::Ord::cmp(self, other))
            }
        }
        impl<T: ?Sized> crate::cmp::Ord for $ptr {
            #[inline]
            fn cmp(&self, other: &$ptr) -> crate::cmp::Ordering {
                if *self < *other {
                    crate::cmp::Ordering::Less
                } else if *self == *other {
                    crate::cmp::Ordering::Equal
                } else {
                    crate::cmp::Ordering::Greater
                }
            }
        }
        impl<T: ?Sized> crate::hash::Hash for $ptr {
            fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
                // The address, and the metadata if there is any.
                let words = self as *const $ptr as *const usize;
                let mut i = 0;
                while i < crate::mem::size_of::<$ptr>() / crate::mem::size_of::<usize>() {
                    state.write_usize(unsafe { *words.add(i) });
                    i += 1;
                }
            }
        }
    )* };
}
__raw_pointer!(*const T *mut T);
impl<F: crate::ops::FnPtr> crate::cmp::PartialEq for F {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.addr() == other.addr()
    }
}
impl<F: crate::ops::FnPtr> crate::cmp::Eq for F {}
impl<F: crate::ops::FnPtr> crate::cmp::PartialOrd for F {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> crate::option::Option<crate::cmp::Ordering> {
        crate::cmp::PartialOrd::partial_cmp(&self.addr(), &other.addr())
    }
}
impl<F: crate::ops::FnPtr> crate::cmp::Ord for F {
    #[inline]
    fn cmp(&self, other: &Self) -> crate::cmp::Ordering {
        crate::cmp::Ord::cmp(&self.addr(), &other.addr())
    }
}
impl<F: crate::ops::FnPtr> crate::hash::Hash for F {
    fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
        state.write_usize(self.addr());
    }
}
#[cfg(not(badc_next))]
mod __fmt_impls {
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
/// Formats what the pointers refer to.
macro_rules! __format_pointee {
    ($($trait:ident)* for $refs:tt) => { $(__format_pointee!(@each $trait $refs);)* };
    (@each $trait:ident ($($ptr:ty)*)) => { $(
        impl<T: crate::fmt::$trait + ?Sized> crate::fmt::$trait for $ptr {
            fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
                crate::fmt::$trait::fmt(&**self, f)
            }
        }
    )* };
}
__format_pointee!(Display Debug for (&T &mut T crate::boxed::Box<T>));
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
impl<F: crate::ops::FnPtr> crate::fmt::Debug for F {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        crate::fmt::__write_u64_hex(f, self.addr() as u64, true, false, 0, false)
    }
}
impl<F: crate::ops::FnPtr> crate::fmt::Pointer for F {
    fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
        crate::fmt::__write_u64_hex(f, self.addr() as u64, true, false, 0, false)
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
    (T0: 0),
    (T0: 0, T1: 1),
    (T0: 0, T1: 1, T2: 2),
    (T0: 0, T1: 1, T2: 2, T3: 3),
    (T0: 0, T1: 1, T2: 2, T3: 3, T4: 4),
    (T0: 0, T1: 1, T2: 2, T3: 3, T4: 4, T5: 5),
    (T0: 0, T1: 1, T2: 2, T3: 3, T4: 4, T5: 5, T6: 6),
    (T0: 0, T1: 1, T2: 2, T3: 3, T4: 4, T5: 5, T6: 6, T7: 7),
    (T0: 0, T1: 1, T2: 2, T3: 3, T4: 4, T5: 5, T6: 6, T7: 7, T8: 8),
    (T0: 0, T1: 1, T2: 2, T3: 3, T4: 4, T5: 5, T6: 6, T7: 7, T8: 8, T9: 9),
    (T0: 0, T1: 1, T2: 2, T3: 3, T4: 4, T5: 5, T6: 6, T7: 7, T8: 8, T9: 9, T10: 10),
    (T0: 0, T1: 1, T2: 2, T3: 3, T4: 4, T5: 5, T6: 6, T7: 7, T8: 8, T9: 9, T10: 10, T11: 11),
);
impl<T: crate::fmt::Debug> crate::fmt::Debug for [T] {
    fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}
impl<T: crate::fmt::Debug, const N: usize> crate::fmt::Debug for [T; N] {
    fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
        crate::fmt::Debug::fmt(&self[..], f)
    }
}
}

