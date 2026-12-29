/// The strings of the system.
mod __os_str {
    use crate::borrow::{Borrow, Cow, ToOwned};
    use crate::boxed::Box;
    use crate::clone::CloneToUninit;
    use crate::cmp::Ordering;
    use crate::collections::TryReserveError;
    use crate::fmt;
    use crate::hash::{Hash, Hasher};
    use crate::ops::{Deref, DerefMut, Index, IndexMut, RangeFrom, RangeFull};
    use crate::str::Utf8Error;
    use crate::string::String;
    use crate::vec::Vec;

    /// A string of the platform: bytes on Unix, WTF-8 on Windows.
    #[repr(transparent)]
    pub struct OsStr {
        inner: [u8],
    }

    pub mod os_str {
        pub use super::{OsStr, OsString};
        use crate::fmt;

        pub struct Display<'a> {
            pub(super) inner: &'a super::OsStr,
        }
        impl fmt::Display for Display<'_> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.inner.to_string_lossy(), f)
            }
        }
        impl fmt::Debug for Display<'_> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Debug::fmt(self.inner, f)
            }
        }
    }

    /// UTF-8 in which half a pair of surrogates has three bytes, too.
    #[cfg(windows)]
    pub mod __wtf8 {
        use crate::fmt;
        use crate::vec::Vec;

        const LEN: usize = 3;

        fn surrogate(text: &[u8]) -> Option<u32> {
            match text {
                [0xed, a @ 0xa0..=0xbf, b, ..] => {
                    Some(0xd000 | (u32::from(*a) & 0x3f) << 6 | u32::from(*b) & 0x3f)
                }
                _ => None,
            }
        }

        /// The text before the first surrogate, that, and what follows it.
        pub fn split(text: &[u8]) -> (&str, Option<(u32, &[u8])>) {
            let at = text.windows(LEN).position(|part| surrogate(part).is_some());
            let (valid, rest) = text.split_at(at.unwrap_or(text.len()));
            // SAFETY: only surrogates are no UTF-8.
            let valid = unsafe { crate::str::from_utf8_unchecked(valid) };
            (valid, surrogate(rest).map(|unit| (unit, &rest[LEN..])))
        }

        pub fn push(text: &mut Vec<u8>, other: &[u8]) {
            let last = text.len().saturating_sub(LEN);
            if let Some(lead @ ..0xdc00) = surrogate(&text[last..])
                && let Some(trail @ 0xdc00..) = surrogate(other)
                && let Some(c) = char::from_u32(0x1_0000 + ((lead - 0xd800) << 10 | trail - 0xdc00))
            {
                text.truncate(last);
                text.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
                return text.extend_from_slice(&other[LEN..]);
            }
            text.extend_from_slice(other);
        }

        pub fn from_wide(units: &[u16]) -> Vec<u8> {
            let mut text = Vec::with_capacity(units.len());
            for c in char::decode_utf16(units.iter().copied()) {
                match c {
                    Ok(c) => text.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
                    Err(e) => {
                        let unit = e.unpaired_surrogate();
                        let six = |bits: u16| 0x80 | (bits & 0x3f) as u8;
                        text.extend_from_slice(&[0xed, six(unit >> 6), six(unit)]);
                    }
                }
            }
            text
        }

        /// The code units in UTF-16.
        #[derive(Clone)]
        pub struct EncodeWide<'a> {
            rest: &'a [u8],
            /// The second half of a pair.
            trail: Option<u16>,
        }
        impl<'a> EncodeWide<'a> {
            pub(crate) fn new(rest: &'a [u8]) -> Self { Self { rest, trail: None } }
        }
        impl Iterator for EncodeWide<'_> {
            type Item = u16;
            fn next(&mut self) -> Option<u16> {
                if let Some(trail) = self.trail.take() {
                    return Some(trail);
                }
                let (first, len) = match *self.rest.first()? {
                    first @ ..0x80 => (first, 1),
                    first @ ..0xe0 => (first & 0x1f, 2),
                    first @ ..0xf0 => (first & 0x0f, 3),
                    first => (first & 0x07, 4),
                };
                let (c, rest) = self.rest.split_at(len);
                self.rest = rest;
                let add = |c: u32, byte: &u8| c << 6 | u32::from(byte & 0x3f);
                let c = c[1..].iter().fold(u32::from(first), add);
                if c < 0x1_0000 {
                    return Some(c as u16);
                }
                self.trail = Some(0xdc00 | (c & 0x3ff) as u16);
                Some((0xd7c0 + (c >> 10)) as u16)
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                let (len, more) = (self.rest.len(), usize::from(self.trail.is_some()));
                (len.div_ceil(4) + more, Some(2 * len + more))
            }
        }
        impl crate::iter::FusedIterator for EncodeWide<'_> {}
        impl fmt::Debug for EncodeWide<'_> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let show = |unit: u16| {
                    fmt::from_fn(move |f| match char::from_u32(unit.into()) {
                        Some(c) => write!(f, "{c:?}"),
                        None => write!(f, "0x{unit:04X}"),
                    })
                };
                f.write_str("EncodeWide(")?;
                f.debug_list().entries(self.clone().map(show)).finish()?;
                f.write_str(")")
            }
        }
    }

    impl OsStr {
        #[rustc_const_unstable(feature = "const_convert")]
        pub const fn new<S: AsRef<OsStr> + ?Sized>(s: &S) -> &OsStr { s.as_ref() }
        pub fn as_encoded_bytes(&self) -> &[u8] { &self.inner }
        #[inline]
        pub unsafe fn from_encoded_bytes_unchecked(bytes: &[u8]) -> &OsStr {
            unsafe { &*(bytes as *const [u8] as *const OsStr) }
        }
        #[unstable(feature = "os_str_slice")]
        pub fn slice_encoded_bytes<R: crate::ops::RangeBounds<usize>>(&self, range: R) -> &OsStr {
            let range = crate::slice::range(range, ..self.len());
            let (before, rest) = self.inner.split_at(range.start);
            let (slice, after) = rest.split_at(range.end - range.start);
            // A cut lies next to a character or at the end of a valid part.
            let ends_valid = |part: &[u8]| part.is_empty() || crate::str::from_utf8(part).is_ok();
            assert!(
                (ends_valid(before) || crate::str::from_utf8(rest).is_ok())
                    && (ends_valid(after) || crate::str::from_utf8(slice).is_ok()),
                "byte index is not on an `OsStr` boundary"
            );
            unsafe { OsStr::from_encoded_bytes_unchecked(slice) }
        }
        pub fn to_str(&self) -> Option<&str> { crate::str::from_utf8(&self.inner).ok() }
        #[cfg(not(windows))]
        pub fn to_string_lossy(&self) -> Cow<'_, str> { String::from_utf8_lossy(&self.inner) }
        #[cfg(windows)]
        pub fn to_string_lossy(&self) -> Cow<'_, str> {
            let (valid, mut rest) = __wtf8::split(&self.inner);
            if rest.is_none() {
                return Cow::Borrowed(valid);
            }
            let mut all = String::from(valid);
            while let Some((_, text)) = rest {
                let (valid, more) = __wtf8::split(text);
                all.push(char::REPLACEMENT_CHARACTER);
                all.push_str(valid);
                rest = more;
            }
            Cow::Owned(all)
        }
        pub fn display(&self) -> os_str::Display<'_> { os_str::Display { inner: self } }
        pub fn to_os_string(&self) -> OsString {
            unsafe { OsString::from_encoded_bytes_unchecked(self.inner.to_vec()) }
        }
        pub fn into_os_string(self: Box<OsStr>) -> OsString { OsString::from(self) }
        #[unstable(feature = "str_as_str")]
        pub const fn as_os_str(&self) -> &OsStr { self }
        pub fn len(&self) -> usize { self.inner.len() }
        pub fn is_empty(&self) -> bool { self.inner.is_empty() }
        pub fn eq_ignore_ascii_case<S: AsRef<OsStr>>(&self, other: S) -> bool {
            self.inner.eq_ignore_ascii_case(&other.as_ref().inner)
        }
        pub fn is_ascii(&self) -> bool { self.inner.is_ascii() }
        pub fn to_ascii_lowercase(&self) -> OsString {
            unsafe { OsString::from_encoded_bytes_unchecked(self.inner.to_ascii_lowercase()) }
        }
        pub fn to_ascii_uppercase(&self) -> OsString {
            unsafe { OsString::from_encoded_bytes_unchecked(self.inner.to_ascii_uppercase()) }
        }
        pub fn make_ascii_lowercase(&mut self) { self.inner.make_ascii_lowercase() }
        pub fn make_ascii_uppercase(&mut self) { self.inner.make_ascii_uppercase() }
    }
    impl PartialEq for OsStr {
        fn eq(&self, other: &OsStr) -> bool { self.inner == other.inner }
    }
    impl Eq for OsStr {}
    impl PartialOrd for OsStr {
        fn partial_cmp(&self, other: &OsStr) -> Option<Ordering> { Some(self.cmp(other)) }
    }
    impl PartialOrd<str> for OsStr {
        fn partial_cmp(&self, other: &str) -> Option<Ordering> {
            self.partial_cmp(OsStr::new(other))
        }
    }
    impl Ord for OsStr {
        fn cmp(&self, other: &OsStr) -> Ordering { self.inner.cmp(&other.inner) }
    }
    impl Hash for OsStr {
        fn hash<H: Hasher>(&self, state: &mut H) { self.inner.hash(state) }
    }
    impl Default for &OsStr {
        fn default() -> Self { OsStr::new("") }
    }
    impl fmt::Debug for OsStr {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fn escaped(f: &mut fmt::Formatter<'_>, text: &str) -> fmt::Result {
                for c in text.chars() {
                    // A single quote is escaped in a character literal only.
                    if c == '\'' {
                        f.write_str("'")?;
                    } else {
                        write!(f, "{}", c.escape_debug())?;
                    }
                }
                Ok(())
            }
            f.write_str("\"")?;
            #[cfg(not(windows))]
            for chunk in self.inner.utf8_chunks() {
                escaped(f, chunk.valid())?;
                for byte in chunk.invalid() {
                    write!(f, "\\x{:02X}", *byte)?;
                }
            }
            #[cfg(windows)]
            {
                let (valid, mut rest) = __wtf8::split(&self.inner);
                escaped(f, valid)?;
                while let Some((unit, text)) = rest {
                    let (valid, more) = __wtf8::split(text);
                    write!(f, "\\u{{{unit:x}}}")?;
                    escaped(f, valid)?;
                    rest = more;
                }
            }
            f.write_str("\"")
        }
    }
    impl ToOwned for OsStr {
        type Owned = OsString;
        fn to_owned(&self) -> OsString { self.to_os_string() }
    }
    const impl AsRef<OsStr> for OsStr {
        fn as_ref(&self) -> &OsStr { self }
    }
    impl AsRef<OsStr> for str {
        fn as_ref(&self) -> &OsStr {
            unsafe { OsStr::from_encoded_bytes_unchecked(self.as_bytes()) }
        }
    }
    impl AsRef<OsStr> for String {
        fn as_ref(&self) -> &OsStr { OsStr::new(self.as_str()) }
    }
    impl<'a> TryFrom<&'a OsStr> for &'a str {
        type Error = Utf8Error;
        fn try_from(value: &'a OsStr) -> Result<&'a str, Utf8Error> {
            crate::str::from_utf8(&value.inner)
        }
    }

    /// An owned `OsStr`. `inner` need not be UTF-8 and is only used through its bytes.
    #[repr(transparent)]
    #[derive(Clone, Default)]
    pub struct OsString {
        pub(crate) inner: String,
    }
    impl OsString {
        pub const fn new() -> OsString { OsString { inner: String::new() } }
        pub unsafe fn from_encoded_bytes_unchecked(bytes: Vec<u8>) -> OsString {
            OsString { inner: unsafe { String::from_utf8_unchecked(bytes) } }
        }
        pub fn as_os_str(&self) -> &OsStr {
            unsafe { OsStr::from_encoded_bytes_unchecked(self.inner.as_bytes()) }
        }
        pub fn into_encoded_bytes(self) -> Vec<u8> { self.inner.into_bytes() }
        pub fn into_string(self) -> Result<String, OsString> {
            if self.to_str().is_some() { Ok(self.inner) } else { Err(self) }
        }
        pub fn push<T: AsRef<OsStr>>(&mut self, s: T) {
            let (text, s) = (unsafe { self.inner.as_mut_vec() }, &s.as_ref().inner);
            #[cfg(not(windows))]
            text.extend_from_slice(s);
            #[cfg(windows)]
            __wtf8::push(text, s);
        }
        pub fn with_capacity(capacity: usize) -> OsString {
            OsString { inner: String::with_capacity(capacity) }
        }
        pub fn clear(&mut self) { self.inner.clear() }
        pub fn capacity(&self) -> usize { self.inner.capacity() }
        pub fn reserve(&mut self, additional: usize) { self.inner.reserve(additional) }
        pub fn reserve_exact(&mut self, additional: usize) { self.inner.reserve_exact(additional) }
        pub fn try_reserve(&mut self, additional: usize) -> Result<(), TryReserveError> {
            self.inner.try_reserve(additional)
        }
        pub fn try_reserve_exact(&mut self, additional: usize) -> Result<(), TryReserveError> {
            self.inner.try_reserve_exact(additional)
        }
        pub fn shrink_to_fit(&mut self) { self.inner.shrink_to_fit() }
        pub fn shrink_to(&mut self, min_capacity: usize) { self.inner.shrink_to(min_capacity) }
        pub fn leak<'a>(self) -> &'a mut OsStr {
            unsafe { &mut *(self.into_encoded_bytes().leak() as *mut [u8] as *mut OsStr) }
        }
        pub fn into_boxed_os_str(self) -> Box<OsStr> {
            let bytes = self.into_encoded_bytes().into_boxed_slice();
            unsafe { Box::from_raw(Box::into_raw(bytes) as *mut OsStr) }
        }
    }
    impl Deref for OsString {
        type Target = OsStr;
        fn deref(&self) -> &OsStr { self.as_os_str() }
    }
    impl DerefMut for OsString {
        fn deref_mut(&mut self) -> &mut OsStr {
            unsafe { &mut *(self.inner.as_mut_vec().as_mut_slice() as *mut [u8] as *mut OsStr) }
        }
    }
    impl Index<RangeFull> for OsString {
        type Output = OsStr;
        fn index(&self, _index: RangeFull) -> &OsStr { self.as_os_str() }
    }
    impl IndexMut<RangeFull> for OsString {
        fn index_mut(&mut self, _index: RangeFull) -> &mut OsStr { self }
    }
    impl PartialEq for OsString {
        fn eq(&self, other: &OsString) -> bool { **self == **other }
    }
    impl Eq for OsString {}
    impl PartialOrd for OsString {
        fn partial_cmp(&self, other: &OsString) -> Option<Ordering> { (**self).partial_cmp(&**other) }
    }
    impl PartialOrd<str> for OsString {
        fn partial_cmp(&self, other: &str) -> Option<Ordering> { (**self).partial_cmp(other) }
    }
    impl Ord for OsString {
        fn cmp(&self, other: &OsString) -> Ordering { (**self).cmp(&**other) }
    }
    impl Hash for OsString {
        fn hash<H: Hasher>(&self, state: &mut H) { (**self).hash(state) }
    }
    impl fmt::Debug for OsString {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { fmt::Debug::fmt(&**self, f) }
    }
    impl fmt::Write for OsString {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            self.push(s);
            Ok(())
        }
    }
    impl AsRef<OsStr> for OsString {
        fn as_ref(&self) -> &OsStr { self.as_os_str() }
    }
    impl Borrow<OsStr> for OsString {
        fn borrow(&self) -> &OsStr { self.as_os_str() }
    }
    impl From<String> for OsString {
        fn from(s: String) -> OsString { OsString { inner: s } }
    }
    impl<T: ?Sized + AsRef<OsStr>> From<&T> for OsString {
        fn from(s: &T) -> OsString { s.as_ref().to_os_string() }
    }
    impl crate::str::FromStr for OsString {
        type Err = crate::convert::Infallible;
        fn from_str(s: &str) -> Result<OsString, crate::convert::Infallible> { Ok(OsString::from(s)) }
    }
    macro_rules! __collect_os_strings {
        ($($item:ty)*) => { $(
            impl<'a> crate::iter::Extend<$item> for OsString {
                fn extend<T: IntoIterator<Item = $item>>(&mut self, iter: T) {
                    for s in iter {
                        self.push(&*s);
                    }
                }
            }
            impl<'a> crate::iter::FromIterator<$item> for OsString {
                fn from_iter<T: IntoIterator<Item = $item>>(iter: T) -> OsString {
                    let mut all = OsString::new();
                    all.extend(iter);
                    all
                }
            }
        )* };
    }
    __collect_os_strings!(OsString &'a OsStr Cow<'a, OsStr>);

    impl<S: Borrow<OsStr>> crate::slice::Join<&OsStr> for [S] {
        type Output = OsString;
        fn join(slice: &Self, sep: &OsStr) -> OsString {
            let mut all = OsString::new();
            for (i, part) in slice.iter().enumerate() {
                if i > 0 {
                    all.push(sep);
                }
                all.push::<&OsStr>(part.borrow());
            }
            all
        }
    }

    mod __string_impls {
        use super::{OsStr, OsString};
        use crate::borrow::{Cow, ToOwned};
        use crate::boxed::Box;
        use crate::path::{Path, PathBuf};
        use crate::rc::Rc;
        use crate::string::String;
        use crate::sync::Arc;
        use crate::{__compare_as, __default_empty, __owner_conversions};

        __owner_conversions!(OsStr, OsString);
        __owner_conversions!(Path, PathBuf);
        __compare_as! { eq OsStr:
            OsStr, str;
            OsString, str;
            OsString, &str;
        }
        __compare_as! { ord OsStr:
            OsString, OsStr;
            OsString, &OsStr;
            Cow<'_, OsStr>, OsStr;
            Cow<'_, OsStr>, &OsStr;
            Cow<'_, OsStr>, OsString;
        }
        __compare_as! { eq Path:
            Path, str;
            Path, String;
            PathBuf, str;
            PathBuf, String;
        }
        __compare_as! { ord Path:
            PathBuf, Path;
            PathBuf, &Path;
            Cow<'_, Path>, Path;
            Cow<'_, Path>, &Path;
            Cow<'_, Path>, PathBuf;
            PathBuf, OsStr;
            PathBuf, &OsStr;
            PathBuf, Cow<'_, OsStr>;
            PathBuf, OsString;
            Path, OsStr;
            Path, &OsStr;
            Path, Cow<'_, OsStr>;
            Path, OsString;
            &Path, OsStr;
            &Path, Cow<'_, OsStr>;
            &Path, OsString;
            Cow<'_, Path>, OsStr;
            Cow<'_, Path>, &OsStr;
            Cow<'_, Path>, OsString;
        }
        __default_empty!(Box<OsStr>);
    }
}
