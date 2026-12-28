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
        pub fn to_string_lossy(&self) -> Cow<'_, str> { String::from_utf8_lossy(&self.inner) }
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
            f.write_str("\"")?;
            for chunk in self.inner.utf8_chunks() {
                for c in chunk.valid().chars() {
                    // A single quote is escaped in a character literal only.
                    if c == '\'' {
                        f.write_str("'")?;
                    } else {
                        write!(f, "{}", c.escape_debug())?;
                    }
                }
                for byte in chunk.invalid() {
                    write!(f, "\\x{:02X}", *byte)?;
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
            unsafe { self.inner.as_mut_vec().extend_from_slice(&s.as_ref().inner) }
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
