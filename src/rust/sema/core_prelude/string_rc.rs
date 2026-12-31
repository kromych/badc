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
    impl<T, A: crate::alloc::Allocator> Borrow<[T]> for crate::vec::Vec<T, A> {
        #[inline]
        fn borrow(&self) -> &[T] { self.as_slice() }
    }
    impl<T: ?Sized, A: crate::alloc::Allocator> Borrow<T> for crate::boxed::Box<T, A> {
        #[inline]
        fn borrow(&self) -> &T { &**self }
    }

    impl BorrowMut<str> for crate::string::String {
        #[inline]
        fn borrow_mut(&mut self) -> &mut str { self.as_mut_str() }
    }
    impl<T, A: crate::alloc::Allocator> BorrowMut<[T]> for crate::vec::Vec<T, A> {
        #[inline]
        fn borrow_mut(&mut self) -> &mut [T] { self.as_mut_slice() }
    }
    impl<T: ?Sized, A: crate::alloc::Allocator> BorrowMut<T> for crate::boxed::Box<T, A> {
        #[inline]
        fn borrow_mut(&mut self) -> &mut T { &mut **self }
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

    impl<'a, T: crate::clone::Clone> crate::convert::From<&'a [T]> for Cow<'a, [T]> {
        fn from(s: &'a [T]) -> Cow<'a, [T]> { Cow::Borrowed(s) }
    }
    impl<'a, T: crate::clone::Clone> crate::convert::From<crate::vec::Vec<T>> for Cow<'a, [T]> {
        fn from(v: crate::vec::Vec<T>) -> Cow<'a, [T]> { Cow::Owned(v) }
    }
    impl<'a, T: crate::clone::Clone, const N: usize> crate::convert::From<&'a [T; N]> for Cow<'a, [T]> {
        fn from(s: &'a [T; N]) -> Cow<'a, [T]> { Cow::Borrowed(s) }
    }
    impl<'a, T: crate::clone::Clone> crate::convert::From<&'a crate::vec::Vec<T>> for Cow<'a, [T]> {
        fn from(v: &'a crate::vec::Vec<T>) -> Cow<'a, [T]> { Cow::Borrowed(v.as_slice()) }
    }
    impl<'a> crate::convert::From<&'a str> for Cow<'a, str> {
        fn from(s: &'a str) -> Cow<'a, str> { Cow::Borrowed(s) }
    }
    impl<'a> crate::convert::From<crate::string::String> for Cow<'a, str> {
        fn from(s: crate::string::String) -> Cow<'a, str> { Cow::Owned(s) }
    }
    impl<'a> crate::convert::From<&'a crate::string::String> for Cow<'a, str> {
        fn from(s: &'a crate::string::String) -> Cow<'a, str> { Cow::Borrowed(s.as_str()) }
    }
    impl<'a> crate::ops::Add<&'a str> for Cow<'a, str> {
        type Output = Cow<'a, str>;
        fn add(mut self, rhs: &'a str) -> Cow<'a, str> {
            self += rhs;
            self
        }
    }
    impl<'a> crate::ops::Add<Cow<'a, str>> for Cow<'a, str> {
        type Output = Cow<'a, str>;
        fn add(mut self, rhs: Cow<'a, str>) -> Cow<'a, str> {
            self += rhs;
            self
        }
    }
    impl<'a> crate::ops::AddAssign<&'a str> for Cow<'a, str> {
        fn add_assign(&mut self, rhs: &'a str) {
            if self.is_empty() {
                *self = Cow::Borrowed(rhs);
            } else if !rhs.is_empty() {
                self.to_mut().push_str(rhs);
            }
        }
    }
    impl<'a> crate::ops::AddAssign<Cow<'a, str>> for Cow<'a, str> {
        fn add_assign(&mut self, rhs: Cow<'a, str>) {
            if self.is_empty() {
                *self = rhs;
            } else if !rhs.is_empty() {
                self.to_mut().push_str(rhs.as_ref());
            }
        }
    }
    impl<'a, T: crate::clone::Clone> crate::iter::FromIterator<T> for Cow<'a, [T]> {
        fn from_iter<I: crate::iter::IntoIterator<Item = T>>(iter: I) -> Cow<'a, [T]> {
            let v: crate::vec::Vec<T> =
                <crate::vec::Vec<T> as crate::iter::FromIterator<T>>::from_iter(iter);
            Cow::Owned(v)
        }
    }
    impl<'a> crate::iter::FromIterator<char> for Cow<'a, str> {
        fn from_iter<I: crate::iter::IntoIterator<Item = char>>(iter: I) -> Cow<'a, str> {
            let s: crate::string::String =
                <crate::string::String as crate::iter::FromIterator<char>>::from_iter(iter);
            Cow::Owned(s)
        }
    }
    impl<'a, 'b> crate::iter::FromIterator<&'b str> for Cow<'a, str> {
        fn from_iter<I: crate::iter::IntoIterator<Item = &'b str>>(iter: I) -> Cow<'a, str> {
            let s: crate::string::String =
                <crate::string::String as crate::iter::FromIterator<&'b str>>::from_iter(iter);
            Cow::Owned(s)
        }
    }
    impl<'a> crate::iter::FromIterator<crate::string::String> for Cow<'a, str> {
        fn from_iter<I: crate::iter::IntoIterator<Item = crate::string::String>>(iter: I) -> Cow<'a, str> {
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
        vec: crate::vec::Vec<u8>,
    }

    pub trait ToString {
        fn to_string(&self) -> String;
    }

    impl<T: crate::fmt::Display + ?Sized> ToString for T {
        #[inline]
        fn to_string(&self) -> String {
            DisplayedAlone::displayed(self)
        }
    }

    /// The output of `Display` without options. Impls for common types make it directly.
    pub(crate) trait DisplayedAlone {
        fn displayed(&self) -> String;
    }
    impl<T: crate::fmt::Display + ?Sized> DisplayedAlone for T {
        default fn displayed(&self) -> String {
            let mut s = String::new();
            let mut f = crate::fmt::FormattingOptions::new().create_formatter(&mut s);
            crate::fmt::Display::fmt(self, &mut f)
                .expect("a Display implementation returned an error unexpectedly");
            s
        }
    }
    macro_rules! displayed {
        ($($t:ty: $value:ident => $string:expr;)*) => { $(
            impl DisplayedAlone for $t {
                #[inline]
                fn displayed(&self) -> String {
                    let $value = self;
                    $string
                }
            }
        )* };
    }
    displayed! {
        str: s => String::from(s);
        &str: s => String::from(*s);
        String: s => s.clone();
        char: c => String::from(*c);
        bool: b => String::from(if *b { "true" } else { "false" });
    }

    impl String {
        pub const fn new() -> String {
            String {
                vec: crate::vec::Vec::new(),
            }
        }

        #[badc_checked]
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
        ) -> crate::result::Result<(), crate::collections::TryReserveError> {
            self.vec.try_reserve(additional)
        }

        pub fn try_reserve_exact(
            &mut self,
            additional: usize,
        ) -> crate::result::Result<(), crate::collections::TryReserveError> {
            self.vec.try_reserve_exact(additional)
        }

        pub fn shrink_to_fit(&mut self) {
            self.vec.shrink_to_fit();
        }

        pub fn shrink_to(&mut self, min_capacity: usize) {
            self.vec.shrink_to(min_capacity);
        }

        #[track_caller]
        pub fn insert(&mut self, idx: usize, ch: char) {
            self.insert_str(idx, ch.encode_utf8(&mut [0u8; 4]));
        }

        #[track_caller]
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

        #[track_caller]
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

        #[track_caller]
        pub fn extend_from_within<R: crate::ops::RangeBounds<usize>>(&mut self, src: R) {
            let src = crate::slice::range(src, ..self.len());
            assert!(self.is_char_boundary(src.start));
            assert!(self.is_char_boundary(src.end));
            self.vec.extend_from_within(src);
        }

        #[inline]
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
            // The text stays as it is up to the first character that goes.
            let Some((first, ch)) = self.char_indices().find(|&(_, ch)| !f(ch)) else {
                return;
            };
            let (len, del_bytes) = (self.len(), ch.len_utf8());
            let mut guard = SetLenOnDrop { s: self, idx: first + del_bytes, del_bytes };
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

        #[track_caller]
        pub fn truncate(&mut self, new_len: usize) {
            if new_len <= self.len() {
                assert!(self.is_char_boundary(new_len));
                self.vec.truncate(new_len);
            }
        }

        #[track_caller]
        pub fn replace_range<R: crate::ops::RangeBounds<usize>>(&mut self, range: R, replace_with: &str) {
            let range = crate::slice::range(range, ..self.len());
            assert!(
                self.is_char_boundary(range.start),
                "start of range should be a character boundary"
            );
            assert!(
                self.is_char_boundary(range.end),
                "end of range should be a character boundary"
            );
            let tail = self.split_off(range.end);
            self.vec.truncate(range.start);
            self.push_str(replace_with);
            self.push_str(&tail);
        }

        #[track_caller]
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
                        let kind = __FromUtf16ErrorKind::LoneSurrogate;
                        return crate::result::Result::Err(FromUtf16Error::__new(kind));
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

        pub fn leak<'a>(mut self) -> &'a mut str {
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
        #[inline]
        fn write_str(&mut self, s: &str) -> crate::fmt::Result {
            self.push_str(s);
            crate::result::Result::Ok(())
        }
        #[inline]
        fn write_char(&mut self, c: char) -> crate::fmt::Result {
            self.push(c);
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

    /// Adds the items, which have `least` bytes or more, by `push`.
    #[inline]
    fn push_all<T>(
        to: &mut String,
        items: impl crate::iter::Iterator<Item = T>,
        least: usize,
        push: impl Fn(&mut String, T),
    ) {
        to.reserve(items.size_hint().0 * least);
        items.for_each(|item| push(to, item));
    }

    /// The items of which an iterator makes a string, their least length, and how one is added.
    macro_rules! collected {
        ($([$($params:tt)*] $item:ty, $least:literal, $push:expr;)*) => { $(
            impl<$($params)*> crate::iter::Extend<$item> for String {
                fn extend<I: crate::iter::IntoIterator<Item = $item>>(&mut self, iter: I) {
                    push_all(self, iter.into_iter(), $least, $push);
                }
            }
            impl<$($params)*> crate::iter::FromIterator<$item> for String {
                fn from_iter<I: crate::iter::IntoIterator<Item = $item>>(iter: I) -> String {
                    let mut text = String::new();
                    text.extend(iter);
                    text
                }
            }
            impl<$($params)*> crate::iter::FromIterator<$item> for crate::boxed::Box<str> {
                fn from_iter<I: crate::iter::IntoIterator<Item = $item>>(iter: I) -> Self {
                    String::from_iter(iter).into_boxed_str()
                }
            }
        )* };
    }
    collected! {
        [] char, 1, |to, c| to.push(c);
        ['a] &'a char, 1, |to, c| to.push(*c);
        ['a] &'a str, 0, |to, s| to.push_str(s);
        [] String, 0, |to, s| to.push_str(&s);
        [A: crate::alloc::Allocator] crate::boxed::Box<str, A>, 0, |to, s| to.push_str(&s);
        ['a] crate::borrow::Cow<'a, str>, 0, |to, s| to.push_str(&s);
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

    /// The characters of a range, which leave the string when this is dropped.
    pub struct Drain<'a> {
        string: *mut String,
        start: usize,
        end: usize,
        chars: crate::str::Chars<'a>,
    }

    impl Drain<'_> {
        pub fn as_str(&self) -> &str { self.chars.as_str() }
    }

    impl crate::iter::Iterator for Drain<'_> {
        type Item = char;
        fn next(&mut self) -> Option<char> { self.chars.next() }
        fn size_hint(&self) -> (usize, Option<usize>) { self.chars.size_hint() }
        fn last(mut self) -> Option<char> { self.chars.next_back() }
    }

    impl crate::iter::DoubleEndedIterator for Drain<'_> {
        fn next_back(&mut self) -> Option<char> { self.chars.next_back() }
    }

    impl crate::iter::FusedIterator for Drain<'_> {}

    impl crate::ops::Drop for Drain<'_> {
        fn drop(&mut self) {
            unsafe { (*self.string).as_mut_vec().drain(self.start..self.end); }
        }
    }

    impl String {
        #[track_caller]
        pub fn drain<R: crate::ops::RangeBounds<usize>>(&mut self, range: R) -> Drain<'_> {
            let crate::ops::Range { start, end } = crate::slice::range(range, ..self.len());
            assert!(self.is_char_boundary(start));
            assert!(self.is_char_boundary(end));
            let string = self as *mut String;
            // Nothing changes the string before the iterator is dropped.
            let chars = unsafe { (&*string).get_unchecked(start..end) }.chars();
            Drain { string, start, end, chars }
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
            crate::fmt::Display::fmt(&self.error, f)
        }
    }
    impl crate::error::Error for FromUtf8Error {}

    #[derive(Debug)]
    pub struct FromUtf16Error {
        kind: __FromUtf16ErrorKind,
    }
    #[derive(Debug)]
    pub(crate) enum __FromUtf16ErrorKind {
        LoneSurrogate,
        OddBytes,
    }
    impl FromUtf16Error {
        pub(crate) const fn __new(kind: __FromUtf16ErrorKind) -> Self { FromUtf16Error { kind } }
    }
    impl crate::fmt::Display for FromUtf16Error {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Display::fmt(match self.kind {
                __FromUtf16ErrorKind::LoneSurrogate => "invalid utf-16: lone surrogate found",
                __FromUtf16ErrorKind::OddBytes => "invalid utf-16: odd number of bytes",
            }, f)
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
        #[inline]
        fn cmp(&self, other: &String) -> crate::cmp::Ordering {
            crate::cmp::Ord::cmp(self.as_str(), other.as_str())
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
                crate::intrinsics::abort();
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

    __shared_pointer!(Rc, RcInner, __rc_ptr, __RcCount, crate::any::Any);
}

impl bool {
    pub const fn toggle(&mut self) {
        *self = !*self;
    }
    #[rustc_const_unstable(feature = "const_bool")]
    pub const fn then_some<T>(self, t: T) -> crate::option::Option<T> {
        if self {
            crate::option::Option::Some(t)
        } else {
            crate::option::Option::None
        }
    }
    #[rustc_const_unstable(feature = "const_bool")]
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

