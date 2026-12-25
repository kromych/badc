pub mod ffi {
    /// Strings that end with a zero byte.
    pub mod c_str {
        pub use super::{CStr, CString, FromBytesUntilNulError, FromBytesWithNulError, FromVecWithNulError, IntoStringError, NulError};
    }

    use crate::borrow::{Borrow, Cow, ToOwned};
    use crate::boxed::Box;
    use crate::clone::CloneToUninit;
    use crate::cmp::Ordering;
    use crate::collections::TryReserveError;
    use crate::fmt;
    use crate::hash::{Hash, Hasher};
    use crate::mem::ManuallyDrop;
    use crate::ops::{Deref, DerefMut, Index, RangeFrom, RangeFull};
    use crate::str::Utf8Error;
    use crate::string::String;
    use crate::vec::Vec;

    #[repr(u8)]
    pub enum c_void {
        #[doc(hidden)]
        __variant1,
        #[doc(hidden)]
        __variant2,
    }
    impl fmt::Debug for c_void {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.debug_struct("c_void").finish() }
    }

    #[cfg(all(target_arch = "aarch64", target_os = "linux"))]
    pub type c_char = u8;
    #[cfg(not(all(target_arch = "aarch64", target_os = "linux")))]
    pub type c_char = i8;
    pub type c_schar = i8;
    pub type c_uchar = u8;
    pub type c_short = i16;
    pub type c_ushort = u16;
    pub type c_int = i32;
    pub type c_uint = u32;
    #[cfg(target_os = "windows")]
    pub type c_long = i32;
    #[cfg(not(target_os = "windows"))]
    pub type c_long = i64;
    #[cfg(target_os = "windows")]
    pub type c_ulong = u32;
    #[cfg(not(target_os = "windows"))]
    pub type c_ulong = u64;
    pub type c_longlong = i64;
    pub type c_ulonglong = u64;
    pub type c_float = f32;
    pub type c_double = f64;

    /// The position of the first nul byte.
    const fn __find_nul(bytes: &[u8]) -> Option<usize> {
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == 0 {
                return Some(i);
            }
            i += 1;
        }
        None
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub enum FromBytesWithNulError {
        InteriorNul { position: usize },
        NotNulTerminated,
    }
    impl fmt::Display for FromBytesWithNulError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                FromBytesWithNulError::InteriorNul { position } => {
                    write!(f, "data provided contains an interior nul byte at byte position {}", position)
                }
                FromBytesWithNulError::NotNulTerminated => {
                    f.write_str("data provided is not nul terminated")
                }
            }
        }
    }
    impl crate::error::Error for FromBytesWithNulError {}

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct FromBytesUntilNulError(());
    impl fmt::Display for FromBytesUntilNulError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("data provided does not contain a nul")
        }
    }
    impl crate::error::Error for FromBytesUntilNulError {}

    #[derive(Clone, PartialEq, Eq, Debug)]
    pub struct NulError(usize, Vec<u8>);
    impl NulError {
        pub fn nul_position(&self) -> usize { self.0 }
        pub fn into_vec(self) -> Vec<u8> { self.1 }
    }
    impl fmt::Display for NulError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "nul byte found in provided data at position: {}", self.0)
        }
    }
    impl crate::error::Error for NulError {}

    #[derive(Clone, PartialEq, Eq, Debug)]
    enum FromBytesWithNulErrorKind {
        InteriorNul(usize),
        NotNulTerminated,
    }
    #[derive(Clone, PartialEq, Eq, Debug)]
    pub struct FromVecWithNulError {
        error_kind: FromBytesWithNulErrorKind,
        bytes: Vec<u8>,
    }
    impl FromVecWithNulError {
        pub fn into_bytes(self) -> Vec<u8> { self.bytes }
        pub fn as_bytes(&self) -> &[u8] { self.bytes.as_slice() }
    }
    impl fmt::Display for FromVecWithNulError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self.error_kind {
                FromBytesWithNulErrorKind::InteriorNul(pos) => {
                    write!(f, "data provided contains an interior nul byte at pos {}", pos)
                }
                FromBytesWithNulErrorKind::NotNulTerminated => {
                    f.write_str("data provided is not nul terminated")
                }
            }
        }
    }
    impl crate::error::Error for FromVecWithNulError {}

    /// Bytes up to and including the first nul byte.
    #[repr(transparent)]
    pub struct CStr {
        inner: [c_char],
    }

    impl CStr {
        pub const unsafe fn from_ptr<'a>(ptr: *const c_char) -> &'a CStr {
            unsafe {
                let mut len = 0;
                while *ptr.add(len) != 0 {
                    len += 1;
                }
                let bytes = crate::slice::from_raw_parts(ptr as *const u8, len + 1);
                CStr::from_bytes_with_nul_unchecked(bytes)
            }
        }
        pub const fn from_bytes_until_nul(bytes: &[u8]) -> Result<&CStr, FromBytesUntilNulError> {
            match __find_nul(bytes) {
                Some(position) => unsafe {
                    let bytes = crate::slice::from_raw_parts(bytes.as_ptr(), position + 1);
                    Ok(CStr::from_bytes_with_nul_unchecked(bytes))
                },
                None => Err(FromBytesUntilNulError(())),
            }
        }
        pub const fn from_bytes_with_nul(bytes: &[u8]) -> Result<&CStr, FromBytesWithNulError> {
            match __find_nul(bytes) {
                Some(position) if position + 1 == bytes.len() => {
                    Ok(unsafe { CStr::from_bytes_with_nul_unchecked(bytes) })
                }
                Some(position) => Err(FromBytesWithNulError::InteriorNul { position }),
                None => Err(FromBytesWithNulError::NotNulTerminated),
            }
        }
        #[inline]
        pub const unsafe fn from_bytes_with_nul_unchecked(bytes: &[u8]) -> &CStr {
            unsafe { &*(bytes as *const [u8] as *const CStr) }
        }
        #[inline]
        pub const fn as_ptr(&self) -> *const c_char { self.inner.as_ptr() }
        pub const fn count_bytes(&self) -> usize { self.inner.len() - 1 }
        pub const fn is_empty(&self) -> bool { self.count_bytes() == 0 }
        pub const fn to_bytes(&self) -> &[u8] {
            unsafe { crate::slice::from_raw_parts(self.as_ptr() as *const u8, self.count_bytes()) }
        }
        pub const fn to_bytes_with_nul(&self) -> &[u8] {
            unsafe { &*(self as *const CStr as *const [u8]) }
        }
        #[unstable(feature = "cstr_bytes")]
        pub fn bytes(&self) -> crate::iter::Copied<crate::slice::Iter<'_, u8>> {
            self.to_bytes().iter().copied()
        }
        pub const fn to_str(&self) -> Result<&str, Utf8Error> {
            crate::str::from_utf8(self.to_bytes())
        }
        pub fn to_string_lossy(&self) -> Cow<'_, str> { String::from_utf8_lossy(self.to_bytes()) }
        pub fn into_c_string(self: Box<CStr>) -> CString { CString::from(self) }
        #[unstable(feature = "str_as_str")]
        pub const fn as_c_str(&self) -> &CStr { self }
    }
    impl PartialEq for CStr {
        fn eq(&self, other: &CStr) -> bool { self.to_bytes() == other.to_bytes() }
    }
    impl PartialEq<&CStr> for CStr {
        fn eq(&self, other: &&CStr) -> bool { *self == **other }
    }
    impl Eq for CStr {}
    const impl PartialOrd for CStr {
        fn partial_cmp(&self, other: &CStr) -> Option<Ordering> { Some(self.cmp(other)) }
    }
    const impl Ord for CStr {
        fn cmp(&self, other: &CStr) -> Ordering { self.to_bytes().cmp(other.to_bytes()) }
    }
    impl Hash for CStr {
        fn hash<H: Hasher>(&self, state: &mut H) { self.inner.hash(state) }
    }
    const impl Default for &CStr {
        fn default() -> Self { c"" }
    }
    impl fmt::Debug for CStr {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("\"")?;
            for chunk in self.to_bytes().utf8_chunks() {
                for c in chunk.valid().chars() {
                    if c.is_ascii() {
                        write!(f, "{}", (c as u8).escape_ascii())?;
                    } else {
                        write!(f, "{}", c.escape_debug())?;
                    }
                }
                write!(f, "{}", chunk.invalid().escape_ascii())?;
            }
            f.write_str("\"")
        }
    }
    impl ToOwned for CStr {
        type Owned = CString;
        fn to_owned(&self) -> CString { CString { inner: Box::from(self.to_bytes_with_nul()) } }
    }
    const impl AsRef<CStr> for CStr {
        fn as_ref(&self) -> &CStr { self }
    }
    impl Index<RangeFrom<usize>> for CStr {
        type Output = CStr;
        fn index(&self, index: RangeFrom<usize>) -> &CStr {
            let bytes = self.to_bytes_with_nul();
            if index.start >= bytes.len() {
                panic!(
                    "index out of bounds: the len is {} but the index is {}",
                    bytes.len(),
                    index.start
                );
            }
            unsafe { CStr::from_bytes_with_nul_unchecked(&bytes[index.start..]) }
        }
    }

    /// An owned C string: the bytes with the terminating nul byte.
    #[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct CString {
        inner: Box<[u8]>,
    }
    impl CString {
        pub fn new<T: Into<Vec<u8>>>(t: T) -> Result<CString, NulError> {
            let bytes: Vec<u8> = t.into();
            match __find_nul(&bytes) {
                Some(position) => Err(NulError(position, bytes)),
                None => Ok(unsafe { CString::from_vec_unchecked(bytes) }),
            }
        }
        pub unsafe fn from_vec_unchecked(mut v: Vec<u8>) -> CString {
            v.reserve_exact(1);
            v.push(0);
            CString { inner: v.into_boxed_slice() }
        }
        pub fn from_vec_with_nul(v: Vec<u8>) -> Result<CString, FromVecWithNulError> {
            let error_kind = match __find_nul(&v) {
                Some(position) if position + 1 == v.len() => {
                    return Ok(unsafe { CString::from_vec_with_nul_unchecked(v) });
                }
                Some(position) => FromBytesWithNulErrorKind::InteriorNul(position),
                None => FromBytesWithNulErrorKind::NotNulTerminated,
            };
            Err(FromVecWithNulError { error_kind, bytes: v })
        }
        pub unsafe fn from_vec_with_nul_unchecked(v: Vec<u8>) -> CString {
            CString { inner: v.into_boxed_slice() }
        }
        pub fn as_c_str(&self) -> &CStr {
            unsafe { CStr::from_bytes_with_nul_unchecked(&self.inner) }
        }
        pub fn as_bytes(&self) -> &[u8] { self.as_c_str().to_bytes() }
        pub fn as_bytes_with_nul(&self) -> &[u8] { &self.inner }
        fn into_inner(self) -> Box<[u8]> {
            let this = ManuallyDrop::new(self);
            unsafe { crate::ptr::read(&this.inner) }
        }
        pub fn into_bytes(self) -> Vec<u8> {
            let mut bytes = self.into_bytes_with_nul();
            bytes.pop();
            bytes
        }
        pub fn into_bytes_with_nul(self) -> Vec<u8> { self.into_inner().into_vec() }
        pub fn into_boxed_c_str(self) -> Box<CStr> {
            unsafe { Box::from_raw(Box::into_raw(self.into_inner()) as *mut CStr) }
        }
        pub fn into_string(self) -> Result<String, IntoStringError> {
            match String::from_utf8(self.into_bytes()) {
                Ok(s) => Ok(s),
                Err(e) => {
                    let error = e.utf8_error();
                    let inner = unsafe { CString::from_vec_unchecked(e.into_bytes()) };
                    Err(IntoStringError { inner, error })
                }
            }
        }
        pub fn into_raw(self) -> *mut c_char { Box::into_raw(self.into_inner()) as *mut c_char }
        pub unsafe fn from_raw(ptr: *mut c_char) -> CString {
            unsafe {
                let len = CStr::from_ptr(ptr).to_bytes_with_nul().len();
                let bytes = crate::ptr::slice_from_raw_parts_mut(ptr as *mut u8, len);
                CString { inner: Box::from_raw(bytes) }
            }
        }
    }
    impl Drop for CString {
        /// A use of the freed string finds it empty.
        fn drop(&mut self) {
            self.inner[0] = 0;
        }
    }
    impl Default for CString {
        fn default() -> CString { c"".to_owned() }
    }
    impl Deref for CString {
        type Target = CStr;
        fn deref(&self) -> &CStr { self.as_c_str() }
    }
    impl Index<RangeFull> for CString {
        type Output = CStr;
        fn index(&self, _index: RangeFull) -> &CStr { self.as_c_str() }
    }
    impl AsRef<CStr> for CString {
        fn as_ref(&self) -> &CStr { self.as_c_str() }
    }
    impl Borrow<CStr> for CString {
        fn borrow(&self) -> &CStr { self.as_c_str() }
    }
    impl fmt::Debug for CString {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Debug::fmt(self.as_c_str(), f)
        }
    }
    impl From<CString> for Vec<u8> {
        fn from(s: CString) -> Vec<u8> { s.into_bytes() }
    }
    impl From<&CStr> for CString {
        fn from(s: &CStr) -> CString { s.to_owned() }
    }

    #[derive(Clone, PartialEq, Eq, Debug)]
    pub struct IntoStringError {
        inner: CString,
        error: Utf8Error,
    }
    impl IntoStringError {
        pub fn into_cstring(self) -> CString { self.inner }
        pub fn utf8_error(&self) -> Utf8Error { self.error }
    }
    impl fmt::Display for IntoStringError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("C string contained non-utf8 bytes")
        }
    }
    impl crate::error::Error for IntoStringError {
        fn source(&self) -> Option<&(dyn crate::error::Error + 'static)> { Some(&self.error) }
    }

    /// A string of the platform: bytes on Unix, WTF-8 on Windows.
    #[repr(transparent)]
    pub struct OsStr {
        inner: [u8],
    }

    pub mod os_str {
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
        pub const fn new<S: AsRef<OsStr> + ?Sized>(s: &S) -> &OsStr { s.as_ref() }
        pub const fn as_encoded_bytes(&self) -> &[u8] { &self.inner }
        #[inline]
        pub const unsafe fn from_encoded_bytes_unchecked(bytes: &[u8]) -> &OsStr {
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

    /// The impls that `CStr`, `OsStr`, and `Path` have in common.
    mod __string_impls {
        use super::{CStr, CString, OsStr, OsString};
        use crate::borrow::{Cow, ToOwned};
        use crate::boxed::Box;
        use crate::clone::CloneToUninit;
        use crate::cmp::Ordering;
        use crate::path::{Path, PathBuf};
        use crate::rc::Rc;
        use crate::string::String;
        use crate::sync::Arc;

        /// Clones and conversions among the unsized string `$slice`, its owner, and pointers to it.
        macro_rules! __owner_conversions {
            ($slice:ident, $owned:ident) => {
                unsafe impl CloneToUninit for $slice {
                    unsafe fn clone_to_uninit(&self, dest: *mut u8) {
                        let size = crate::mem::size_of_val(self);
                        let src = self as *const $slice as *const u8;
                        unsafe { crate::ptr::copy_nonoverlapping(src, dest, size) }
                    }
                }
                impl Clone for Box<$slice> {
                    fn clone(&self) -> Box<$slice> { Box::clone_from_ref(&**self) }
                }
                __owner_conversions!(@pointers $slice $owned Box Rc Arc);
                impl From<Cow<'_, $slice>> for Box<$slice> {
                    fn from(s: Cow<'_, $slice>) -> Box<$slice> { Box::clone_from_ref(&*s) }
                }
                impl From<Box<$slice>> for $owned {
                    fn from(s: Box<$slice>) -> $owned { (*s).to_owned() }
                }
                impl<'a> From<&'a $slice> for Cow<'a, $slice> {
                    fn from(s: &'a $slice) -> Cow<'a, $slice> { Cow::Borrowed(s) }
                }
                impl<'a> From<&'a $owned> for Cow<'a, $slice> {
                    fn from(s: &'a $owned) -> Cow<'a, $slice> { Cow::Borrowed(&**s) }
                }
                impl<'a> From<$owned> for Cow<'a, $slice> {
                    fn from(s: $owned) -> Cow<'a, $slice> { Cow::Owned(s) }
                }
                impl<'a> From<Cow<'a, $slice>> for $owned {
                    fn from(s: Cow<'a, $slice>) -> $owned { s.into_owned() }
                }
            };
            (@pointers $slice:ident $owned:ident $($Ptr:ident)*) => { $(
                impl From<&$slice> for $Ptr<$slice> {
                    fn from(s: &$slice) -> $Ptr<$slice> { $Ptr::clone_from_ref(s) }
                }
                impl From<&mut $slice> for $Ptr<$slice> {
                    fn from(s: &mut $slice) -> $Ptr<$slice> { $Ptr::clone_from_ref(&*s) }
                }
                impl From<$owned> for $Ptr<$slice> {
                    fn from(s: $owned) -> $Ptr<$slice> { $Ptr::clone_from_ref(&*s) }
                }
            )* };
        }
        __owner_conversions!(CStr, CString);
        __owner_conversions!(OsStr, OsString);
        __owner_conversions!(Path, PathBuf);

        /// Compares each pair of types, in both orders, as `$common`.
        macro_rules! __compare_as {
            (eq $common:ty: $($a:ty, $b:ty;)*) => { $(
                __compare_as!(@eq $common, $a, $b);
                __compare_as!(@eq $common, $b, $a);
            )* };
            (ord $common:ty: $($a:ty, $b:ty;)*) => { $(
                __compare_as!(@eq $common, $a, $b);
                __compare_as!(@eq $common, $b, $a);
                __compare_as!(@ord $common, $a, $b);
                __compare_as!(@ord $common, $b, $a);
            )* };
            (@eq $common:ty, $a:ty, $b:ty) => {
                impl PartialEq<$b> for $a {
                    fn eq(&self, other: &$b) -> bool {
                        let (a, b): (&$common, &$common) = (self.as_ref(), other.as_ref());
                        a == b
                    }
                }
            };
            (@ord $common:ty, $a:ty, $b:ty) => {
                impl PartialOrd<$b> for $a {
                    fn partial_cmp(&self, other: &$b) -> Option<Ordering> {
                        let (a, b): (&$common, &$common) = (self.as_ref(), other.as_ref());
                        a.partial_cmp(b)
                    }
                }
            };
        }
        __compare_as! { eq CStr:
            CString, CStr;
            Cow<'_, CStr>, CStr;
            Cow<'_, CStr>, CString;
        }
        impl PartialEq<&CStr> for CString {
            fn eq(&self, other: &&CStr) -> bool { **self == **other }
        }
        impl PartialEq<&CStr> for Cow<'_, CStr> {
            fn eq(&self, other: &&CStr) -> bool { **self == **other }
        }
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

        macro_rules! __default_empty {
            ($($Ptr:ident<$slice:ty>)*) => { $(
                impl Default for $Ptr<$slice> {
                    fn default() -> $Ptr<$slice> { $Ptr::clone_from_ref(<&$slice>::default()) }
                }
            )* };
        }
        __default_empty!(Box<CStr> Rc<CStr> Arc<CStr> Box<OsStr>);
    }
}

pub mod os {
    pub mod raw {
        pub use crate::ffi::*;
    }

    #[cfg(unix)]
    pub mod fd {
        unsafe extern "C" {
            fn close(fd: i32) -> i32;
            fn fcntl(fd: i32, command: i32, ...) -> i32;
        }

        pub type RawFd = i32;

        #[derive(Copy, Clone)]
        #[repr(transparent)]
        #[rustc_layout_scalar_valid_range_end(0xFFFF_FFFE)]
        pub struct BorrowedFd<'fd> {
            fd: RawFd,
            _marker: crate::marker::PhantomData<&'fd ()>,
        }

        impl<'fd> BorrowedFd<'fd> {
            pub const unsafe fn borrow_raw(fd: RawFd) -> BorrowedFd<'fd> {
                BorrowedFd {
                    fd,
                    _marker: crate::marker::PhantomData,
                }
            }
            pub const fn __raw(&self) -> RawFd {
                self.fd
            }
            pub fn try_clone_to_owned(&self) -> crate::io::Result<OwnedFd> {
                const F_DUPFD_CLOEXEC: i32 = if cfg!(target_os = "linux") { 1030 } else { 67 };
                // The first three numbers are for the standard streams.
                let n = unsafe { fcntl(self.fd, F_DUPFD_CLOEXEC, 3) };
                if n < 0 {
                    crate::result::Result::Err(crate::io::Error::last_os_error())
                } else {
                    crate::result::Result::Ok(OwnedFd { fd: n })
                }
            }
        }

        impl<'fd> crate::fmt::Debug for BorrowedFd<'fd> {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                f.debug_struct("BorrowedFd").field("fd", &self.fd).finish()
            }
        }

        #[repr(transparent)]
        #[rustc_layout_scalar_valid_range_end(0xFFFF_FFFE)]
        pub struct OwnedFd {
            fd: RawFd,
        }

        impl OwnedFd {
            pub fn try_clone(&self) -> crate::io::Result<OwnedFd> {
                self.as_fd().try_clone_to_owned()
            }
        }

        impl crate::fmt::Debug for OwnedFd {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                f.debug_struct("OwnedFd").field("fd", &self.fd).finish()
            }
        }

        impl crate::ops::Drop for OwnedFd {
            fn drop(&mut self) {
                if self.fd >= 0 {
                    unsafe { let _ = close(self.fd); }
                }
            }
        }

        pub trait AsRawFd {
            fn as_raw_fd(&self) -> RawFd;
        }
        pub trait IntoRawFd {
            fn into_raw_fd(self) -> RawFd;
        }
        pub trait FromRawFd {
            unsafe fn from_raw_fd(fd: RawFd) -> Self;
        }
        pub trait AsFd {
            fn as_fd(&self) -> BorrowedFd<'_>;
        }

        impl AsRawFd for RawFd {
            fn as_raw_fd(&self) -> RawFd { *self }
        }
        impl IntoRawFd for RawFd {
            fn into_raw_fd(self) -> RawFd { self }
        }
        impl FromRawFd for RawFd {
            unsafe fn from_raw_fd(fd: RawFd) -> RawFd { fd }
        }
        impl<'fd> AsRawFd for BorrowedFd<'fd> {
            fn as_raw_fd(&self) -> RawFd { self.fd }
        }
        impl<'fd> AsFd for BorrowedFd<'fd> {
            fn as_fd(&self) -> BorrowedFd<'_> { *self }
        }
        impl AsRawFd for OwnedFd {
            fn as_raw_fd(&self) -> RawFd { self.fd }
        }
        impl IntoRawFd for OwnedFd {
            fn into_raw_fd(self) -> RawFd {
                let fd = self.fd;
                crate::mem::forget(self);
                fd
            }
        }
        impl FromRawFd for OwnedFd {
            unsafe fn from_raw_fd(fd: RawFd) -> OwnedFd { OwnedFd { fd } }
        }
        impl AsFd for OwnedFd {
            fn as_fd(&self) -> BorrowedFd<'_> {
                unsafe { BorrowedFd::borrow_raw(self.fd) }
            }
        }
        impl<T: AsFd> AsFd for &T {
            fn as_fd(&self) -> BorrowedFd<'_> { (**self).as_fd() }
        }
        impl<T: AsFd> AsFd for &mut T {
            fn as_fd(&self) -> BorrowedFd<'_> { (**self).as_fd() }
        }
        impl<T: AsFd> AsFd for crate::boxed::Box<T> {
            fn as_fd(&self) -> BorrowedFd<'_> { (**self).as_fd() }
        }
        impl<T: AsRawFd> AsRawFd for &T {
            fn as_raw_fd(&self) -> RawFd { (**self).as_raw_fd() }
        }
        impl<T: AsRawFd> AsRawFd for &mut T {
            fn as_raw_fd(&self) -> RawFd { (**self).as_raw_fd() }
        }
    }

    #[cfg(unix)]
    pub mod unix {
        pub mod io {
            pub use crate::os::fd::*;
        }

        pub mod fs {
            use crate::ffi::{c_char, c_int};
            use crate::fs;
            use crate::io::{self, __cvt, Error, ErrorKind};
            use crate::os::fd::{AsFd, AsRawFd};
            use crate::path::Path;

            unsafe extern "C" {
                #[link_name = "chown"]
                fn c_chown(path: *const c_char, owner: u32, group: u32) -> c_int;
                #[link_name = "fchown"]
                fn c_fchown(fd: c_int, owner: u32, group: u32) -> c_int;
                #[link_name = "lchown"]
                fn c_lchown(path: *const c_char, owner: u32, group: u32) -> c_int;
                #[link_name = "chroot"]
                fn c_chroot(path: *const c_char) -> c_int;
            }

            pub trait FileExt {
                fn read_at(&self, buf: &mut [u8], offset: u64) -> io::Result<usize>;
                fn write_at(&self, buf: &[u8], offset: u64) -> io::Result<usize>;
                fn read_exact_at(&self, mut buf: &mut [u8], mut offset: u64) -> io::Result<()> {
                    while !buf.is_empty() {
                        match self.read_at(buf, offset) {
                            Ok(0) => return Err(Error::READ_EXACT_EOF),
                            Ok(n) => {
                                buf = &mut buf[n..];
                                offset += n as u64;
                            }
                            Err(e) if e.kind() == ErrorKind::Interrupted => {}
                            Err(e) => return Err(e),
                        }
                    }
                    Ok(())
                }
                fn write_all_at(&self, mut buf: &[u8], mut offset: u64) -> io::Result<()> {
                    while !buf.is_empty() {
                        match self.write_at(buf, offset) {
                            Ok(0) => return Err(Error::WRITE_ALL_EOF),
                            Ok(n) => {
                                buf = &buf[n..];
                                offset += n as u64;
                            }
                            Err(e) if e.kind() == ErrorKind::Interrupted => {}
                            Err(e) => return Err(e),
                        }
                    }
                    Ok(())
                }
            }
            pub trait PermissionsExt {
                fn mode(&self) -> u32;
                fn set_mode(&mut self, mode: u32);
                fn from_mode(mode: u32) -> Self;
            }
            pub trait OpenOptionsExt {
                fn mode(&mut self, mode: u32) -> &mut Self;
                fn custom_flags(&mut self, flags: i32) -> &mut Self;
            }
            pub trait MetadataExt {
                fn dev(&self) -> u64;
                fn ino(&self) -> u64;
                fn mode(&self) -> u32;
                fn nlink(&self) -> u64;
                fn uid(&self) -> u32;
                fn gid(&self) -> u32;
                fn rdev(&self) -> u64;
                fn size(&self) -> u64;
                fn atime(&self) -> i64;
                fn atime_nsec(&self) -> i64;
                fn mtime(&self) -> i64;
                fn mtime_nsec(&self) -> i64;
                fn ctime(&self) -> i64;
                fn ctime_nsec(&self) -> i64;
                fn blksize(&self) -> u64;
                fn blocks(&self) -> u64;
            }
            pub trait FileTypeExt {
                fn is_block_device(&self) -> bool;
                fn is_char_device(&self) -> bool;
                fn is_fifo(&self) -> bool;
                fn is_socket(&self) -> bool;
            }
            pub trait DirEntryExt {
                fn ino(&self) -> u64;
            }
            pub trait DirBuilderExt {
                fn mode(&mut self, mode: u32) -> &mut Self;
            }

            pub fn symlink<P: AsRef<Path>, Q: AsRef<Path>>(original: P, link: Q) -> io::Result<()> {
                fs::soft_link(original, link)
            }
            /// An id that is not given stays unchanged.
            fn id(id: Option<u32>) -> u32 { id.unwrap_or(u32::MAX) }
            pub fn chown<P: AsRef<Path>>(dir: P, uid: Option<u32>, gid: Option<u32>) -> io::Result<()> {
                let dir = fs::__c_path(&dir)?;
                __cvt(unsafe { c_chown(dir.as_ptr(), id(uid), id(gid)) }).map(drop)
            }
            pub fn lchown<P: AsRef<Path>>(dir: P, uid: Option<u32>, gid: Option<u32>) -> io::Result<()> {
                let dir = fs::__c_path(&dir)?;
                __cvt(unsafe { c_lchown(dir.as_ptr(), id(uid), id(gid)) }).map(drop)
            }
            pub fn fchown<F: AsFd>(fd: F, uid: Option<u32>, gid: Option<u32>) -> io::Result<()> {
                __cvt(unsafe { c_fchown(fd.as_fd().as_raw_fd(), id(uid), id(gid)) }).map(drop)
            }
            pub fn chroot<P: AsRef<Path>>(dir: P) -> io::Result<()> {
                let dir = fs::__c_path(&dir)?;
                __cvt(unsafe { c_chroot(dir.as_ptr()) }).map(drop)
            }
        }

        #[cfg(badc_next)]
        pub mod process {
            use crate::ffi::OsStr;
            use crate::io;
            use crate::path::Path;
            use crate::process::Command;

            pub use crate::__process_unix::parent_id;

            pub trait CommandExt {
                fn uid(&mut self, id: u32) -> &mut Command;
                fn gid(&mut self, id: u32) -> &mut Command;
                #[unstable(feature = "setgroups")]
                fn groups(&mut self, groups: &[u32]) -> &mut Command;
                unsafe fn pre_exec<F>(&mut self, f: F) -> &mut Command
                where
                    F: FnMut() -> io::Result<()> + Send + Sync + 'static;
                #[deprecated(note = "should be unsafe, use `pre_exec` instead")]
                fn before_exec<F>(&mut self, f: F) -> &mut Command
                where
                    F: FnMut() -> io::Result<()> + Send + Sync + 'static,
                {
                    unsafe { self.pre_exec(f) }
                }
                fn exec(&mut self) -> io::Error;
                fn arg0<S: AsRef<OsStr>>(&mut self, arg: S) -> &mut Command;
                fn process_group(&mut self, pgroup: i32) -> &mut Command;
                #[unstable(feature = "process_chroot")]
                fn chroot<P: AsRef<Path>>(&mut self, dir: P) -> &mut Command;
                #[unstable(feature = "process_setsid")]
                fn setsid(&mut self, setsid: bool) -> &mut Command;
            }
            pub trait ExitStatusExt {
                fn from_raw(raw: i32) -> Self;
                fn signal(&self) -> Option<i32>;
                fn core_dumped(&self) -> bool;
                fn stopped_signal(&self) -> Option<i32>;
                fn continued(&self) -> bool;
                fn into_raw(self) -> i32;
            }
            #[unstable(feature = "unix_send_signal")]
            pub trait ChildExt {
                #[unstable(feature = "unix_send_signal")]
                fn send_signal(&self, signal: i32) -> io::Result<()>;
            }
        }
        #[cfg(not(badc_next))]
        pub mod process {
            pub fn parent_id() -> u32 {
                {
                    unsafe extern "C" {
                        fn getppid() -> i32;
                    }
                    unsafe { getppid() as u32 }
                }
            }
            pub trait CommandExt {
                fn uid(&mut self, id: u32) -> &mut crate::process::Command;
                fn gid(&mut self, id: u32) -> &mut crate::process::Command;
                fn arg0<S: crate::convert::AsRef<crate::ffi::OsStr>>(&mut self, arg: S) -> &mut crate::process::Command;
                fn process_group(&mut self, pgroup: i32) -> &mut crate::process::Command;
                unsafe fn pre_exec<F>(&mut self, f: F) -> &mut crate::process::Command
                where
                    F: crate::ops::FnMut() -> crate::io::Result<()> + crate::marker::Send + crate::marker::Sync + 'static;
                fn exec(&mut self) -> crate::io::Error;
            }
            impl CommandExt for crate::process::Command {
                fn uid(&mut self, id: u32) -> &mut crate::process::Command { self.__set_uid(id) }
                fn gid(&mut self, id: u32) -> &mut crate::process::Command { self.__set_gid(id) }
                fn arg0<S: crate::convert::AsRef<crate::ffi::OsStr>>(&mut self, _arg: S) -> &mut crate::process::Command { self }
                fn process_group(&mut self, _pgroup: i32) -> &mut crate::process::Command { self }
                unsafe fn pre_exec<F>(&mut self, _f: F) -> &mut crate::process::Command
                where
                    F: crate::ops::FnMut() -> crate::io::Result<()> + crate::marker::Send + crate::marker::Sync + 'static,
                {
                    self
                }
                fn exec(&mut self) -> crate::io::Error { self.__exec() }
            }
            pub trait ExitStatusExt {
                fn from_raw(raw: i32) -> Self;
                fn signal(&self) -> crate::option::Option<i32>;
                fn core_dumped(&self) -> bool;
                fn stopped_signal(&self) -> crate::option::Option<i32>;
                fn continued(&self) -> bool;
                fn into_raw(self) -> i32;
            }
            impl ExitStatusExt for crate::process::ExitStatus {
                fn from_raw(raw: i32) -> crate::process::ExitStatus {
                    crate::process::ExitStatus::__from_raw(raw)
                }
                fn signal(&self) -> crate::option::Option<i32> {
                    let s = self.__raw() & 0x7f;
                    if s != 0 && s != 0x7f {
                        crate::option::Option::Some(s)
                    } else {
                        crate::option::Option::None
                    }
                }
                fn core_dumped(&self) -> bool { (self.__raw() & 0x80) != 0 }
                fn stopped_signal(&self) -> crate::option::Option<i32> {
                    if (self.__raw() & 0x7f) == 0x7f {
                        crate::option::Option::Some((self.__raw() >> 8) & 0xff)
                    } else {
                        crate::option::Option::None
                    }
                }
                fn continued(&self) -> bool { false }
                fn into_raw(self) -> i32 { self.__raw() }
            }
        }

        pub mod ffi {
            pub trait OsStrExt {
                fn from_bytes(slice: &[u8]) -> &Self;
                fn as_bytes(&self) -> &[u8];
            }
            impl OsStrExt for crate::ffi::OsStr {
                fn from_bytes(slice: &[u8]) -> &crate::ffi::OsStr {
                    unsafe {
                        let s = crate::str::from_utf8_unchecked(slice);
                        crate::ffi::OsStr::new(s)
                    }
                }
                fn as_bytes(&self) -> &[u8] {
                    self.as_encoded_bytes()
                }
            }
            pub trait OsStringExt {
                fn from_vec(vec: crate::vec::Vec<u8>) -> Self;
                fn into_vec(self) -> crate::vec::Vec<u8>;
            }
            impl OsStringExt for crate::ffi::OsString {
                fn from_vec(vec: crate::vec::Vec<u8>) -> crate::ffi::OsString {
                    crate::ffi::OsString {
                        inner: unsafe { crate::string::String::from_utf8_unchecked(vec) },
                    }
                }
                fn into_vec(self) -> crate::vec::Vec<u8> {
                    self.inner.into_bytes()
                }
            }
        }

        #[cfg(badc_next)]
        pub use crate::__unix_net as net;
        #[cfg(not(badc_next))]
        pub mod net {
            unsafe extern "C" {
                fn socket(domain: i32, ty: i32, protocol: i32) -> i32;
                fn socketpair(domain: i32, ty: i32, protocol: i32, sv: *mut i32) -> i32;
                fn bind(fd: i32, addr: *const u8, addrlen: u32) -> i32;
                fn listen(fd: i32, backlog: i32) -> i32;
                fn accept(fd: i32, addr: *mut u8, addrlen: *mut u32) -> i32;
                fn connect(fd: i32, addr: *const u8, addrlen: u32) -> i32;
                fn read(fd: i32, buf: *mut u8, count: usize) -> isize;
                fn write(fd: i32, buf: *const u8, count: usize) -> isize;
                fn recv(fd: i32, buf: *mut u8, len: usize, flags: i32) -> isize;
                fn send(fd: i32, buf: *const u8, len: usize, flags: i32) -> isize;
                fn recvfrom(fd: i32, buf: *mut u8, len: usize, flags: i32, addr: *mut u8, addrlen: *mut u32) -> isize;
                fn sendto(fd: i32, buf: *const u8, len: usize, flags: i32, addr: *const u8, addrlen: u32) -> isize;
                fn shutdown(fd: i32, how: i32) -> i32;
                fn close(fd: i32) -> i32;
                fn dup(fd: i32) -> i32;
                fn fcntl(fd: i32, cmd: i32, ...) -> i32;
            }

            #[cfg(target_os = "macos")]
            const O_NONBLOCK_FLAG: i32 = 0x0004;
            #[cfg(not(target_os = "macos"))]
            const O_NONBLOCK_FLAG: i32 = 0x0800;

            fn set_fd_nonblocking(fd: i32, nonblocking: bool) -> crate::io::Result<()> {
                let flags = unsafe { fcntl(fd, 3, 0) };
                if flags < 0 {
                    return crate::result::Result::Err(crate::io::Error::last_os_error());
                }
                let next = if nonblocking { flags | O_NONBLOCK_FLAG } else { flags & !O_NONBLOCK_FLAG };
                if unsafe { fcntl(fd, 4, next) } < 0 {
                    crate::result::Result::Err(crate::io::Error::last_os_error())
                } else {
                    crate::result::Result::Ok(())
                }
            }

            /// `struct sockaddr_un`: a header of two bytes and the path.
            type SockaddrUn = [u8; 2 + SUN_PATH_MAX];
            #[cfg(target_os = "macos")]
            const SUN_PATH_MAX: usize = 104;
            #[cfg(not(target_os = "macos"))]
            const SUN_PATH_MAX: usize = 108;

            /// The socket address of `len` path bytes, and its size.
            fn sockaddr_un(path: &[u8], len: usize) -> (SockaddrUn, u32) {
                const AF_UNIX: u8 = 1;
                let mut addr = [0u8; 2 + SUN_PATH_MAX];
                #[cfg(target_os = "macos")]
                {
                    addr[0] = (2 + len) as u8;
                    addr[1] = AF_UNIX;
                }
                #[cfg(not(target_os = "macos"))]
                {
                    addr[0] = AF_UNIX;
                }
                addr[2..2 + path.len()].copy_from_slice(path);
                (addr, (2 + len) as u32)
            }

            fn build_sockaddr_un(path: &crate::path::Path) -> crate::io::Result<(SockaddrUn, u32)> {
                let bytes = path.as_os_str().as_encoded_bytes();
                let message = if bytes.contains(&0) {
                    "paths must not contain interior null bytes"
                } else if bytes.len() >= SUN_PATH_MAX {
                    "path must be shorter than SUN_LEN"
                } else {
                    return Ok(sockaddr_un(bytes, bytes.len() + 1));
                };
                Err(crate::io::Error::__const(crate::io::ErrorKind::InvalidInput, message))
            }

            fn build_sockaddr_from_addr(addr: &SocketAddr) -> crate::io::Result<(SockaddrUn, u32)> {
                use crate::io::{Error, ErrorKind};
                if let Some(path) = &addr.path {
                    return build_sockaddr_un(path);
                }
                let Some(name) = &addr.abstract_name else {
                    return Err(ErrorKind::InvalidInput.into());
                };
                if name.len() + 1 > SUN_PATH_MAX {
                    let message = "abstract socket name must be shorter than SUN_LEN";
                    return Err(Error::__const(ErrorKind::InvalidInput, message));
                }
                // An abstract name starts with a zero byte.
                let mut path = vec![0u8];
                path.extend_from_slice(name);
                Ok(sockaddr_un(&path, path.len()))
            }

            #[derive(Clone, Debug)]
            pub struct SocketAddr {
                path: crate::option::Option<crate::path::PathBuf>,
                abstract_name: crate::option::Option<crate::vec::Vec<u8>>,
            }
            impl SocketAddr {
                pub fn from_pathname<P: crate::convert::AsRef<crate::path::Path>>(
                    path: P,
                ) -> crate::io::Result<SocketAddr> {
                    crate::result::Result::Ok(SocketAddr {
                        path: crate::option::Option::Some(
                            path.as_ref().to_path_buf()
                        ),
                        abstract_name: crate::option::Option::None,
                    })
                }
                pub(crate) fn __unnamed() -> SocketAddr {
                    SocketAddr {
                        path: crate::option::Option::None,
                        abstract_name: crate::option::Option::None,
                    }
                }
                pub(crate) fn __from_abstract(bytes: &[u8]) -> SocketAddr {
                    let mut v = crate::vec::Vec::new();
                    let mut i = 0;
                    while i < bytes.len() {
                        v.push(bytes[i]);
                        i += 1;
                    }
                    SocketAddr {
                        path: crate::option::Option::None,
                        abstract_name: crate::option::Option::Some(v),
                    }
                }
                pub(crate) fn __as_abstract(&self) -> crate::option::Option<&[u8]> {
                    match &self.abstract_name {
                        crate::option::Option::Some(v) => crate::option::Option::Some(v.as_slice()),
                        crate::option::Option::None => crate::option::Option::None,
                    }
                }
                pub fn is_unnamed(&self) -> bool {
                    self.path.is_none() && self.abstract_name.is_none()
                }
                pub fn as_pathname(&self) -> crate::option::Option<&crate::path::Path> {
                    match &self.path {
                        crate::option::Option::Some(p) => crate::option::Option::Some(p.as_path()),
                        crate::option::Option::None => crate::option::Option::None,
                    }
                }
            }

            #[derive(Debug)]
            pub struct UnixStream {
                fd: i32,
            }
            impl UnixStream {
                pub fn connect<P: crate::convert::AsRef<crate::path::Path>>(path: P) -> crate::io::Result<UnixStream> {
                    let (addr, len) = build_sockaddr_un(<P as crate::convert::AsRef<crate::path::Path>>::as_ref(&path))?;
                    let fd = unsafe { socket(1, 1, 0) };
                    if fd < 0 {
                        return crate::result::Result::Err(crate::io::Error::last_os_error());
                    }
                    if unsafe { connect(fd, addr.as_ptr(), len) } < 0 {
                        let e = crate::io::Error::last_os_error();
                        unsafe { let _ = close(fd); }
                        return crate::result::Result::Err(e);
                    }
                    crate::result::Result::Ok(UnixStream { fd })
                }
                pub fn pair() -> crate::io::Result<(UnixStream, UnixStream)> {
                    let mut sv: [i32; 2] = [-1, -1];
                    if unsafe { socketpair(1, 1, 0, sv.as_mut_ptr()) } < 0 {
                        return crate::result::Result::Err(crate::io::Error::last_os_error());
                    }
                    crate::result::Result::Ok((UnixStream { fd: sv[0] }, UnixStream { fd: sv[1] }))
                }
                pub fn try_clone(&self) -> crate::io::Result<UnixStream> {
                    let n = unsafe { dup(self.fd) };
                    if n < 0 {
                        crate::result::Result::Err(crate::io::Error::last_os_error())
                    } else {
                        crate::result::Result::Ok(UnixStream { fd: n })
                    }
                }
                pub fn local_addr(&self) -> crate::io::Result<SocketAddr> {
                    crate::result::Result::Ok(SocketAddr::__unnamed())
                }
                pub fn peer_addr(&self) -> crate::io::Result<SocketAddr> {
                    crate::result::Result::Ok(SocketAddr::__unnamed())
                }
                pub fn set_nonblocking(&self, nonblocking: bool) -> crate::io::Result<()> {
                    set_fd_nonblocking(self.fd, nonblocking)
                }
                pub fn set_read_timeout(&self, _dur: crate::option::Option<crate::time::Duration>) -> crate::io::Result<()> {
                    crate::result::Result::Ok(())
                }
                pub fn set_write_timeout(&self, _dur: crate::option::Option<crate::time::Duration>) -> crate::io::Result<()> {
                    crate::result::Result::Ok(())
                }
                pub fn shutdown(&self, how: crate::net::Shutdown) -> crate::io::Result<()> {
                    let h = match how {
                        crate::net::Shutdown::Read => 0,
                        crate::net::Shutdown::Write => 1,
                        crate::net::Shutdown::Both => 2,
                    };
                    if unsafe { shutdown(self.fd, h) } < 0 {
                        crate::result::Result::Err(crate::io::Error::last_os_error())
                    } else {
                        crate::result::Result::Ok(())
                    }
                }
                pub fn take_error(&self) -> crate::io::Result<crate::option::Option<crate::io::Error>> {
                    crate::result::Result::Ok(crate::option::Option::None)
                }
            }
            impl crate::ops::Drop for UnixStream {
                fn drop(&mut self) {
                    if self.fd >= 0 {
                        unsafe { let _ = close(self.fd); }
                        self.fd = -1;
                    }
                }
            }
            impl crate::io::Read for UnixStream {
                fn read(&mut self, buf: &mut [u8]) -> crate::io::Result<usize> {
                    let n = unsafe { read(self.fd, buf.as_mut_ptr(), buf.len()) };
                    if n < 0 {
                        crate::result::Result::Err(crate::io::Error::last_os_error())
                    } else {
                        crate::result::Result::Ok(n as usize)
                    }
                }
            }
            impl crate::io::Read for &UnixStream {
                fn read(&mut self, buf: &mut [u8]) -> crate::io::Result<usize> {
                    let n = unsafe { read(self.fd, buf.as_mut_ptr(), buf.len()) };
                    if n < 0 {
                        crate::result::Result::Err(crate::io::Error::last_os_error())
                    } else {
                        crate::result::Result::Ok(n as usize)
                    }
                }
            }
            impl crate::io::Write for UnixStream {
                fn write(&mut self, buf: &[u8]) -> crate::io::Result<usize> {
                    let n = unsafe { write(self.fd, buf.as_ptr(), buf.len()) };
                    if n < 0 {
                        crate::result::Result::Err(crate::io::Error::last_os_error())
                    } else {
                        crate::result::Result::Ok(n as usize)
                    }
                }
                fn flush(&mut self) -> crate::io::Result<()> { crate::result::Result::Ok(()) }
            }
            impl crate::io::Write for &UnixStream {
                fn write(&mut self, buf: &[u8]) -> crate::io::Result<usize> {
                    let n = unsafe { write(self.fd, buf.as_ptr(), buf.len()) };
                    if n < 0 {
                        crate::result::Result::Err(crate::io::Error::last_os_error())
                    } else {
                        crate::result::Result::Ok(n as usize)
                    }
                }
                fn flush(&mut self) -> crate::io::Result<()> { crate::result::Result::Ok(()) }
            }
            impl crate::os::fd::AsRawFd for UnixStream {
                fn as_raw_fd(&self) -> crate::os::fd::RawFd { self.fd }
            }
            impl crate::os::fd::IntoRawFd for UnixStream {
                fn into_raw_fd(mut self) -> crate::os::fd::RawFd {
                    let fd = self.fd;
                    self.fd = -1;
                    fd
                }
            }
            impl crate::os::fd::FromRawFd for UnixStream {
                unsafe fn from_raw_fd(fd: crate::os::fd::RawFd) -> UnixStream { UnixStream { fd } }
            }
            impl crate::os::fd::AsFd for UnixStream {
                fn as_fd(&self) -> crate::os::fd::BorrowedFd<'_> {
                    unsafe { crate::os::fd::BorrowedFd::borrow_raw(self.fd) }
                }
            }
            impl crate::convert::From<crate::os::fd::OwnedFd> for UnixStream {
                fn from(fd: crate::os::fd::OwnedFd) -> UnixStream {
                    use crate::os::fd::IntoRawFd;
                    UnixStream { fd: fd.into_raw_fd() }
                }
            }
            impl crate::convert::From<UnixStream> for crate::os::fd::OwnedFd {
                fn from(s: UnixStream) -> crate::os::fd::OwnedFd {
                    use crate::os::fd::{FromRawFd, IntoRawFd};
                    unsafe { crate::os::fd::OwnedFd::from_raw_fd(s.into_raw_fd()) }
                }
            }

            #[derive(Debug)]
            pub struct UnixListener {
                fd: i32,
            }
            impl UnixListener {
                pub fn bind<P: crate::convert::AsRef<crate::path::Path>>(path: P) -> crate::io::Result<UnixListener> {
                    let (addr, len) = build_sockaddr_un(<P as crate::convert::AsRef<crate::path::Path>>::as_ref(&path))?;
                    let fd = unsafe { socket(1, 1, 0) };
                    if fd < 0 {
                        return crate::result::Result::Err(crate::io::Error::last_os_error());
                    }
                    if unsafe { bind(fd, addr.as_ptr(), len) } < 0 || unsafe { listen(fd, 128) } < 0 {
                        let e = crate::io::Error::last_os_error();
                        unsafe { let _ = close(fd); }
                        return crate::result::Result::Err(e);
                    }
                    crate::result::Result::Ok(UnixListener { fd })
                }
                pub fn accept(&self) -> crate::io::Result<(UnixStream, SocketAddr)> {
                    let mut addr_buf = [0u8; 128];
                    let mut len: u32 = 128;
                    let cfd = unsafe { accept(self.fd, addr_buf.as_mut_ptr(), &mut len as *mut u32) };
                    if cfd < 0 {
                        return crate::result::Result::Err(crate::io::Error::last_os_error());
                    }
                    crate::result::Result::Ok((UnixStream { fd: cfd }, SocketAddr::__unnamed()))
                }
                pub fn try_clone(&self) -> crate::io::Result<UnixListener> {
                    let n = unsafe { dup(self.fd) };
                    if n < 0 {
                        crate::result::Result::Err(crate::io::Error::last_os_error())
                    } else {
                        crate::result::Result::Ok(UnixListener { fd: n })
                    }
                }
                pub fn local_addr(&self) -> crate::io::Result<SocketAddr> {
                    crate::result::Result::Ok(SocketAddr::__unnamed())
                }
                pub fn set_nonblocking(&self, nonblocking: bool) -> crate::io::Result<()> {
                    set_fd_nonblocking(self.fd, nonblocking)
                }
                pub fn take_error(&self) -> crate::io::Result<crate::option::Option<crate::io::Error>> {
                    crate::result::Result::Ok(crate::option::Option::None)
                }
            }
            impl crate::ops::Drop for UnixListener {
                fn drop(&mut self) {
                    if self.fd >= 0 {
                        unsafe { let _ = close(self.fd); }
                        self.fd = -1;
                    }
                }
            }
            impl crate::os::fd::AsRawFd for UnixListener {
                fn as_raw_fd(&self) -> crate::os::fd::RawFd { self.fd }
            }
            impl crate::os::fd::IntoRawFd for UnixListener {
                fn into_raw_fd(mut self) -> crate::os::fd::RawFd {
                    let fd = self.fd;
                    self.fd = -1;
                    fd
                }
            }
            impl crate::os::fd::FromRawFd for UnixListener {
                unsafe fn from_raw_fd(fd: crate::os::fd::RawFd) -> UnixListener { UnixListener { fd } }
            }
            impl crate::os::fd::AsFd for UnixListener {
                fn as_fd(&self) -> crate::os::fd::BorrowedFd<'_> {
                    unsafe { crate::os::fd::BorrowedFd::borrow_raw(self.fd) }
                }
            }
            impl crate::convert::From<crate::os::fd::OwnedFd> for UnixListener {
                fn from(fd: crate::os::fd::OwnedFd) -> UnixListener {
                    use crate::os::fd::IntoRawFd;
                    UnixListener { fd: fd.into_raw_fd() }
                }
            }
            impl crate::convert::From<UnixListener> for crate::os::fd::OwnedFd {
                fn from(s: UnixListener) -> crate::os::fd::OwnedFd {
                    use crate::os::fd::{FromRawFd, IntoRawFd};
                    unsafe { crate::os::fd::OwnedFd::from_raw_fd(s.into_raw_fd()) }
                }
            }

            #[derive(Debug)]
            pub struct UnixDatagram {
                fd: i32,
            }
            impl UnixDatagram {
                pub fn unbound() -> crate::io::Result<UnixDatagram> {
                    let fd = unsafe { socket(1, 2, 0) };
                    if fd < 0 {
                        crate::result::Result::Err(crate::io::Error::last_os_error())
                    } else {
                        crate::result::Result::Ok(UnixDatagram { fd })
                    }
                }
                pub fn bind<P: crate::convert::AsRef<crate::path::Path>>(path: P) -> crate::io::Result<UnixDatagram> {
                    let (addr, len) = build_sockaddr_un(<P as crate::convert::AsRef<crate::path::Path>>::as_ref(&path))?;
                    let fd = unsafe { socket(1, 2, 0) };
                    if fd < 0 {
                        return crate::result::Result::Err(crate::io::Error::last_os_error());
                    }
                    if unsafe { bind(fd, addr.as_ptr(), len) } < 0 {
                        let e = crate::io::Error::last_os_error();
                        unsafe { let _ = close(fd); }
                        return crate::result::Result::Err(e);
                    }
                    crate::result::Result::Ok(UnixDatagram { fd })
                }
                pub fn bind_addr(socket_addr: &SocketAddr) -> crate::io::Result<UnixDatagram> {
                    let (addr, len) = build_sockaddr_from_addr(socket_addr)?;
                    let fd = unsafe { socket(1, 2, 0) };
                    if fd < 0 {
                        return crate::result::Result::Err(crate::io::Error::last_os_error());
                    }
                    if unsafe { bind(fd, addr.as_ptr(), len) } < 0 {
                        let e = crate::io::Error::last_os_error();
                        unsafe { let _ = close(fd); }
                        return crate::result::Result::Err(e);
                    }
                    crate::result::Result::Ok(UnixDatagram { fd })
                }
                pub fn pair() -> crate::io::Result<(UnixDatagram, UnixDatagram)> {
                    let mut sv: [i32; 2] = [-1, -1];
                    if unsafe { socketpair(1, 2, 0, sv.as_mut_ptr()) } < 0 {
                        return crate::result::Result::Err(crate::io::Error::last_os_error());
                    }
                    crate::result::Result::Ok((UnixDatagram { fd: sv[0] }, UnixDatagram { fd: sv[1] }))
                }
                pub fn connect<P: crate::convert::AsRef<crate::path::Path>>(&self, path: P) -> crate::io::Result<()> {
                    let (addr, len) = build_sockaddr_un(<P as crate::convert::AsRef<crate::path::Path>>::as_ref(&path))?;
                    if unsafe { connect(self.fd, addr.as_ptr(), len) } < 0 {
                        crate::result::Result::Err(crate::io::Error::last_os_error())
                    } else {
                        crate::result::Result::Ok(())
                    }
                }
                pub fn connect_addr(&self, socket_addr: &SocketAddr) -> crate::io::Result<()> {
                    let (addr, len) = build_sockaddr_from_addr(socket_addr)?;
                    if unsafe { connect(self.fd, addr.as_ptr(), len) } < 0 {
                        crate::result::Result::Err(crate::io::Error::last_os_error())
                    } else {
                        crate::result::Result::Ok(())
                    }
                }
                pub fn send(&self, buf: &[u8]) -> crate::io::Result<usize> {
                    let n = unsafe { send(self.fd, buf.as_ptr(), buf.len(), 0) };
                    if n < 0 {
                        crate::result::Result::Err(crate::io::Error::last_os_error())
                    } else {
                        crate::result::Result::Ok(n as usize)
                    }
                }
                pub fn recv(&self, buf: &mut [u8]) -> crate::io::Result<usize> {
                    let n = unsafe { recv(self.fd, buf.as_mut_ptr(), buf.len(), 0) };
                    if n < 0 {
                        crate::result::Result::Err(crate::io::Error::last_os_error())
                    } else {
                        crate::result::Result::Ok(n as usize)
                    }
                }
                pub fn send_to<P: crate::convert::AsRef<crate::path::Path>>(&self, buf: &[u8], path: P) -> crate::io::Result<usize> {
                    let (addr, len) = build_sockaddr_un(<P as crate::convert::AsRef<crate::path::Path>>::as_ref(&path))?;
                    let n = unsafe { sendto(self.fd, buf.as_ptr(), buf.len(), 0, addr.as_ptr(), len) };
                    if n < 0 {
                        crate::result::Result::Err(crate::io::Error::last_os_error())
                    } else {
                        crate::result::Result::Ok(n as usize)
                    }
                }
                pub fn recv_from(&self, buf: &mut [u8]) -> crate::io::Result<(usize, SocketAddr)> {
                    let mut abuf = [0u8; 128];
                    let mut alen: u32 = 128;
                    let n = unsafe { recvfrom(self.fd, buf.as_mut_ptr(), buf.len(), 0, abuf.as_mut_ptr(), &mut alen as *mut u32) };
                    if n < 0 {
                        crate::result::Result::Err(crate::io::Error::last_os_error())
                    } else {
                        crate::result::Result::Ok((n as usize, SocketAddr::__unnamed()))
                    }
                }
                #[unstable(feature = "unix_socket_peek")]
                pub fn peek(&self, buf: &mut [u8]) -> crate::io::Result<usize> {
                    let n = unsafe { recv(self.fd, buf.as_mut_ptr(), buf.len(), 2) };
                    if n < 0 {
                        crate::result::Result::Err(crate::io::Error::last_os_error())
                    } else {
                        crate::result::Result::Ok(n as usize)
                    }
                }
                #[unstable(feature = "unix_socket_peek")]
                pub fn peek_from(&self, buf: &mut [u8]) -> crate::io::Result<(usize, SocketAddr)> {
                    let mut abuf = [0u8; 128];
                    let mut alen: u32 = 128;
                    let n = unsafe { recvfrom(self.fd, buf.as_mut_ptr(), buf.len(), 2, abuf.as_mut_ptr(), &mut alen as *mut u32) };
                    if n < 0 {
                        crate::result::Result::Err(crate::io::Error::last_os_error())
                    } else {
                        crate::result::Result::Ok((n as usize, SocketAddr::__unnamed()))
                    }
                }
                pub fn set_read_timeout(&self, _dur: crate::option::Option<crate::time::Duration>) -> crate::io::Result<()> {
                    crate::result::Result::Ok(())
                }
                pub fn set_write_timeout(&self, _dur: crate::option::Option<crate::time::Duration>) -> crate::io::Result<()> {
                    crate::result::Result::Ok(())
                }
                pub fn read_timeout(&self) -> crate::io::Result<crate::option::Option<crate::time::Duration>> {
                    crate::result::Result::Ok(crate::option::Option::None)
                }
                pub fn write_timeout(&self) -> crate::io::Result<crate::option::Option<crate::time::Duration>> {
                    crate::result::Result::Ok(crate::option::Option::None)
                }
                pub fn set_nonblocking(&self, nonblocking: bool) -> crate::io::Result<()> {
                    set_fd_nonblocking(self.fd, nonblocking)
                }
                pub fn try_clone(&self) -> crate::io::Result<UnixDatagram> {
                    let n = unsafe { dup(self.fd) };
                    if n < 0 {
                        crate::result::Result::Err(crate::io::Error::last_os_error())
                    } else {
                        crate::result::Result::Ok(UnixDatagram { fd: n })
                    }
                }
                pub fn local_addr(&self) -> crate::io::Result<SocketAddr> {
                    crate::result::Result::Ok(SocketAddr::__unnamed())
                }
                pub fn peer_addr(&self) -> crate::io::Result<SocketAddr> {
                    crate::result::Result::Ok(SocketAddr::__unnamed())
                }
                pub fn shutdown(&self, how: crate::net::Shutdown) -> crate::io::Result<()> {
                    let h = match how {
                        crate::net::Shutdown::Read => 0,
                        crate::net::Shutdown::Write => 1,
                        crate::net::Shutdown::Both => 2,
                    };
                    if unsafe { shutdown(self.fd, h) } < 0 {
                        crate::result::Result::Err(crate::io::Error::last_os_error())
                    } else {
                        crate::result::Result::Ok(())
                    }
                }
                pub fn take_error(&self) -> crate::io::Result<crate::option::Option<crate::io::Error>> {
                    crate::result::Result::Ok(crate::option::Option::None)
                }
            }
            impl crate::ops::Drop for UnixDatagram {
                fn drop(&mut self) {
                    if self.fd >= 0 {
                        unsafe { let _ = close(self.fd); }
                        self.fd = -1;
                    }
                }
            }
            impl crate::os::fd::AsRawFd for UnixDatagram {
                fn as_raw_fd(&self) -> crate::os::fd::RawFd { self.fd }
            }
            impl crate::os::fd::IntoRawFd for UnixDatagram {
                fn into_raw_fd(mut self) -> crate::os::fd::RawFd {
                    let fd = self.fd;
                    self.fd = -1;
                    fd
                }
            }
            impl crate::os::fd::FromRawFd for UnixDatagram {
                unsafe fn from_raw_fd(fd: crate::os::fd::RawFd) -> UnixDatagram { UnixDatagram { fd } }
            }
            impl crate::os::fd::AsFd for UnixDatagram {
                fn as_fd(&self) -> crate::os::fd::BorrowedFd<'_> {
                    unsafe { crate::os::fd::BorrowedFd::borrow_raw(self.fd) }
                }
            }
            impl crate::convert::From<crate::os::fd::OwnedFd> for UnixDatagram {
                fn from(fd: crate::os::fd::OwnedFd) -> UnixDatagram {
                    use crate::os::fd::IntoRawFd;
                    UnixDatagram { fd: fd.into_raw_fd() }
                }
            }
            impl crate::convert::From<UnixDatagram> for crate::os::fd::OwnedFd {
                fn from(s: UnixDatagram) -> crate::os::fd::OwnedFd {
                    use crate::os::fd::{FromRawFd, IntoRawFd};
                    unsafe { crate::os::fd::OwnedFd::from_raw_fd(s.into_raw_fd()) }
                }
            }
        }

        pub mod thread {
            #[cfg(not(badc_next))]
            pub type RawPthread = u64;
            #[cfg(badc_next)]
            pub type RawPthread = crate::thread::__native::Id;
            pub trait JoinHandleExt {
                fn as_pthread_t(&self) -> RawPthread;
                fn into_pthread_t(self) -> RawPthread;
            }
            #[cfg(not(badc_next))]
            impl<T> JoinHandleExt for crate::thread::JoinHandle<T> {
                fn as_pthread_t(&self) -> RawPthread { 0 }
                fn into_pthread_t(self) -> RawPthread { 0 }
            }
            #[cfg(badc_next)]
            impl<T> JoinHandleExt for crate::thread::JoinHandle<T> {
                fn as_pthread_t(&self) -> RawPthread {
                    self.__id()
                }
                fn into_pthread_t(self) -> RawPthread {
                    self.__into_id()
                }
            }
        }

        pub mod prelude {
            pub use crate::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, IntoRawFd, OwnedFd, RawFd};
            pub use crate::os::unix::ffi::{OsStrExt, OsStringExt};
            pub use crate::os::unix::fs::{DirBuilderExt, DirEntryExt, FileExt, MetadataExt, OpenOptionsExt, PermissionsExt};
            pub use crate::os::unix::process::{CommandExt, ExitStatusExt};
            pub use crate::os::unix::thread::JoinHandleExt;
        }
    }

    #[cfg(target_os = "macos")]
    pub mod macos {
        pub mod fs {
            /// The fields of `struct stat`, which `os::unix::fs::MetadataExt` also has.
            pub trait MetadataExt: crate::os::unix::fs::MetadataExt {
                fn st_dev(&self) -> u64 { self.dev() }
                fn st_ino(&self) -> u64 { self.ino() }
                fn st_mode(&self) -> u32 { self.mode() }
                fn st_nlink(&self) -> u64 { self.nlink() }
                fn st_uid(&self) -> u32 { self.uid() }
                fn st_gid(&self) -> u32 { self.gid() }
                fn st_rdev(&self) -> u64 { self.rdev() }
                fn st_size(&self) -> u64 { self.size() }
                fn st_atime(&self) -> i64 { self.atime() }
                fn st_atime_nsec(&self) -> i64 { self.atime_nsec() }
                fn st_mtime(&self) -> i64 { self.mtime() }
                fn st_mtime_nsec(&self) -> i64 { self.mtime_nsec() }
                fn st_ctime(&self) -> i64 { self.ctime() }
                fn st_ctime_nsec(&self) -> i64 { self.ctime_nsec() }
                fn st_blksize(&self) -> u64 { self.blksize() }
                fn st_blocks(&self) -> u64 { self.blocks() }
                fn st_birthtime(&self) -> i64;
                fn st_birthtime_nsec(&self) -> i64;
                fn st_flags(&self) -> u32;
                fn st_gen(&self) -> u32;
            }
            pub trait FileTimesExt {
                fn set_created(self, t: crate::time::SystemTime) -> Self;
            }
        }
    }
    #[cfg(target_os = "linux")]
    pub mod linux {
        pub mod fs {
            /// The fields of `struct stat`, which `os::unix::fs::MetadataExt` also has.
            pub trait MetadataExt: crate::os::unix::fs::MetadataExt {
                fn st_dev(&self) -> u64 { self.dev() }
                fn st_ino(&self) -> u64 { self.ino() }
                fn st_mode(&self) -> u32 { self.mode() }
                fn st_nlink(&self) -> u64 { self.nlink() }
                fn st_uid(&self) -> u32 { self.uid() }
                fn st_gid(&self) -> u32 { self.gid() }
                fn st_rdev(&self) -> u64 { self.rdev() }
                fn st_size(&self) -> u64 { self.size() }
                fn st_atime(&self) -> i64 { self.atime() }
                fn st_atime_nsec(&self) -> i64 { self.atime_nsec() }
                fn st_mtime(&self) -> i64 { self.mtime() }
                fn st_mtime_nsec(&self) -> i64 { self.mtime_nsec() }
                fn st_ctime(&self) -> i64 { self.ctime() }
                fn st_ctime_nsec(&self) -> i64 { self.ctime_nsec() }
                fn st_blksize(&self) -> u64 { self.blksize() }
                fn st_blocks(&self) -> u64 { self.blocks() }
            }
            impl MetadataExt for crate::fs::Metadata {}
        }
        pub mod net {
            pub trait SocketAddrExt {
                fn from_abstract_name<N: crate::convert::AsRef<[u8]>>(
                    name: N,
                ) -> crate::io::Result<crate::os::unix::net::SocketAddr>;
                fn as_abstract_name(&self) -> crate::option::Option<&[u8]>;
            }
            #[cfg(badc_next)]
            pub trait TcpStreamExt {
                fn set_quickack(&self, quickack: bool) -> crate::io::Result<()>;
                fn quickack(&self) -> crate::io::Result<bool>;
                #[unstable(feature = "tcp_deferaccept")]
                fn set_deferaccept(&self, accept: crate::time::Duration) -> crate::io::Result<()>;
                #[unstable(feature = "tcp_deferaccept")]
                fn deferaccept(&self) -> crate::io::Result<crate::time::Duration>;
            }
            #[cfg(not(badc_next))]
            impl SocketAddrExt for crate::os::unix::net::SocketAddr {
                fn from_abstract_name<N: crate::convert::AsRef<[u8]>>(
                    name: N,
                ) -> crate::io::Result<crate::os::unix::net::SocketAddr> {
                    crate::result::Result::Ok(
                        crate::os::unix::net::SocketAddr::__from_abstract(
                            <N as crate::convert::AsRef<[u8]>>::as_ref(&name),
                        ),
                    )
                }
                fn as_abstract_name(&self) -> crate::option::Option<&[u8]> {
                    self.__as_abstract()
                }
            }
        }
    }
    #[cfg(target_os = "android")]
    pub mod android {
        pub mod net {
            pub use crate::os::linux::net::SocketAddrExt;
        }
    }

    #[cfg(windows)]
    pub mod windows {
        pub mod raw {
            pub use crate::ffi::c_void;
            pub type HANDLE = *mut crate::ffi::c_void;
            pub type SOCKET = usize;
        }

        pub mod ffi {
            #[derive(Clone, Debug)]
            pub struct EncodeWide<'a> {
                units: crate::vec::Vec<u16>,
                idx: usize,
                end: usize,
                _marker: crate::marker::PhantomData<&'a ()>,
            }
            impl<'a> crate::iter::Iterator for EncodeWide<'a> {
                type Item = u16;
                fn next(&mut self) -> crate::option::Option<u16> {
                    if self.idx < self.end {
                        let v = self.units[self.idx];
                        self.idx += 1;
                        crate::option::Option::Some(v)
                    } else {
                        crate::option::Option::None
                    }
                }
                fn size_hint(&self) -> (usize, crate::option::Option<usize>) {
                    let rem = self.end - self.idx;
                    (rem, crate::option::Option::Some(rem))
                }
            }
            impl<'a> crate::iter::DoubleEndedIterator for EncodeWide<'a> {
                fn next_back(&mut self) -> crate::option::Option<u16> {
                    if self.idx < self.end {
                        self.end -= 1;
                        crate::option::Option::Some(self.units[self.end])
                    } else {
                        crate::option::Option::None
                    }
                }
            }
            impl<'a> crate::iter::ExactSizeIterator for EncodeWide<'a> {
                fn len(&self) -> usize {
                    self.end - self.idx
                }
            }
            impl<'a> crate::iter::FusedIterator for EncodeWide<'a> {}

            pub trait OsStrExt {
                fn encode_wide(&self) -> EncodeWide<'_>;
            }
            impl OsStrExt for crate::ffi::OsStr {
                fn encode_wide(&self) -> EncodeWide<'_> {
                    let mut units = crate::vec::Vec::new();
                    let s = self.to_string_lossy();
                    let mut buf = [0u16; 2];
                    for ch in s.as_ref().chars() {
                        let enc = ch.encode_utf16(&mut buf);
                        let mut i = 0usize;
                        while i < enc.len() {
                            units.push(enc[i]);
                            i += 1;
                        }
                    }
                    let end = units.len();
                    EncodeWide {
                        units,
                        idx: 0,
                        end,
                        _marker: crate::marker::PhantomData,
                    }
                }
            }

            pub trait OsStringExt {
                fn from_wide(wide: &[u16]) -> Self;
            }
            impl OsStringExt for crate::ffi::OsString {
                fn from_wide(wide: &[u16]) -> crate::ffi::OsString {
                    let mut out = crate::string::String::new();
                    let mut i = 0usize;
                    while i < wide.len() {
                        let u = wide[i] as u32;
                        i += 1;
                        let cp = if u >= 0xD800 && u <= 0xDBFF {
                            if i < wide.len() {
                                let lo = wide[i] as u32;
                                if lo >= 0xDC00 && lo <= 0xDFFF {
                                    i += 1;
                                    0x10000 + (((u - 0xD800) << 10) | (lo - 0xDC00))
                                } else {
                                    0xFFFD
                                }
                            } else {
                                0xFFFD
                            }
                        } else if u >= 0xDC00 && u <= 0xDFFF {
                            0xFFFD
                        } else {
                            u
                        };
                        match crate::char::from_u32(cp) {
                            crate::option::Option::Some(ch) => out.push(ch),
                            crate::option::Option::None => out.push('\u{FFFD}'),
                        }
                    }
                    crate::ffi::OsString { inner: out }
                }
            }
        }

        pub mod io {
            pub type RawHandle = *mut crate::ffi::c_void;
            pub type RawSocket = usize;

            #[link(name = "kernel32")]
            unsafe extern "system" {
                #[link_name = "CloseHandle"]
                fn __win_close_handle(h: RawHandle) -> i32;
                #[link_name = "GetCurrentProcess"]
                fn __win_get_current_process() -> RawHandle;
                #[link_name = "DuplicateHandle"]
                fn __win_duplicate_handle(
                    src_proc: RawHandle,
                    src_h: RawHandle,
                    dst_proc: RawHandle,
                    dst_h: *mut RawHandle,
                    access: u32,
                    inherit: i32,
                    options: u32,
                ) -> i32;
                #[link_name = "GetStdHandle"]
                fn __win_get_std_handle(n: u32) -> RawHandle;
            }
            #[link(name = "ws2_32")]
            unsafe extern "system" {
                #[link_name = "closesocket"]
                fn __win_closesocket(s: RawSocket) -> i32;
                #[link_name = "WSADuplicateSocketW"]
                fn __win_duplicate_socket(s: RawSocket, process: u32, info: *mut u32) -> i32;
                #[link_name = "WSASocketW"]
                fn __win_socket(family: i32, kind: i32, protocol: i32, info: *mut u32, group: u32, flags: u32) -> RawSocket;
                #[link_name = "WSAGetLastError"]
                fn __win_socket_error() -> i32;
            }
            #[link(name = "kernel32")]
            unsafe extern "system" {
                #[link_name = "GetCurrentProcessId"]
                fn __win_process_id() -> u32;
            }

            pub trait AsRawHandle {
                fn as_raw_handle(&self) -> RawHandle;
            }
            pub trait IntoRawHandle {
                fn into_raw_handle(self) -> RawHandle;
            }
            pub trait FromRawHandle {
                unsafe fn from_raw_handle(handle: RawHandle) -> Self;
            }
            pub trait AsRawSocket {
                fn as_raw_socket(&self) -> RawSocket;
            }
            pub trait IntoRawSocket {
                fn into_raw_socket(self) -> RawSocket;
            }
            pub trait FromRawSocket {
                unsafe fn from_raw_socket(sock: RawSocket) -> Self;
            }

            #[derive(Copy, Clone, Debug)]
            #[repr(transparent)]
            pub struct BorrowedHandle<'handle> {
                handle: RawHandle,
                _marker: crate::marker::PhantomData<&'handle ()>,
            }
            impl<'handle> BorrowedHandle<'handle> {
                pub const unsafe fn borrow_raw(handle: RawHandle) -> BorrowedHandle<'handle> {
                    BorrowedHandle {
                        handle,
                        _marker: crate::marker::PhantomData,
                    }
                }
                pub fn try_clone_to_owned(&self) -> crate::io::Result<OwnedHandle> {
                    {
                        let mut out: RawHandle = 0 as RawHandle;
                        let cur = unsafe { __win_get_current_process() };
                        let ok = unsafe {
                            __win_duplicate_handle(cur, self.handle, cur, &mut out, 0, 0, 2)
                        };
                        if ok != 0 {
                            crate::result::Result::Ok(OwnedHandle { handle: out })
                        } else {
                            crate::result::Result::Err(crate::io::Error::last_os_error())
                        }
                    }
                }
            }

            #[derive(Debug)]
            #[repr(transparent)]
            pub struct OwnedHandle {
                handle: RawHandle,
            }
            impl OwnedHandle {
                pub fn try_clone(&self) -> crate::io::Result<OwnedHandle> {
                    self.as_handle().try_clone_to_owned()
                }
            }
            impl crate::ops::Drop for OwnedHandle {
                fn drop(&mut self) {
                    {
                        let p = self.handle as isize;
                        if p != 0 && p != -1 {
                            unsafe {
                                let _ = __win_close_handle(self.handle);
                            }
                        }
                    }
                }
            }

            #[derive(Copy, Clone, Debug)]
            #[repr(transparent)]
            pub struct BorrowedSocket<'socket> {
                socket: RawSocket,
                _marker: crate::marker::PhantomData<&'socket ()>,
            }
            impl<'socket> BorrowedSocket<'socket> {
                pub const unsafe fn borrow_raw(socket: RawSocket) -> BorrowedSocket<'socket> {
                    BorrowedSocket {
                        socket,
                        _marker: crate::marker::PhantomData,
                    }
                }
                pub fn try_clone_to_owned(&self) -> crate::io::Result<OwnedSocket> {
                    const OVERLAPPED: u32 = 1;
                    const NO_HANDLE_INHERIT: u32 = 0x80;
                    // `WSAPROTOCOL_INFOW`, with the family, the kind, and the protocol.
                    let mut info = [0u32; 157];
                    let fail = || crate::io::Error::from_raw_os_error(unsafe { __win_socket_error() });
                    let process = unsafe { __win_process_id() };
                    if unsafe { __win_duplicate_socket(self.socket, process, info.as_mut_ptr()) } != 0 {
                        return crate::result::Result::Err(fail());
                    }
                    let [family, kind, protocol] = [info[19] as i32, info[22] as i32, info[23] as i32];
                    let flags = OVERLAPPED | NO_HANDLE_INHERIT;
                    match unsafe { __win_socket(family, kind, protocol, info.as_mut_ptr(), 0, flags) } {
                        RawSocket::MAX => crate::result::Result::Err(fail()),
                        socket => crate::result::Result::Ok(OwnedSocket { socket }),
                    }
                }
            }

            #[derive(Debug)]
            #[repr(transparent)]
            pub struct OwnedSocket {
                socket: RawSocket,
            }
            impl OwnedSocket {
                pub fn try_clone(&self) -> crate::io::Result<OwnedSocket> {
                    self.as_socket().try_clone_to_owned()
                }
            }
            impl crate::ops::Drop for OwnedSocket {
                fn drop(&mut self) {
                    {
                        if self.socket != !0usize {
                            unsafe {
                                let _ = __win_closesocket(self.socket);
                            }
                        }
                    }
                }
            }

            #[derive(Debug, Copy, Clone, PartialEq, Eq)]
            pub struct InvalidHandleError;
            impl crate::fmt::Display for InvalidHandleError {
                fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                    f.write_str("invalid handle")
                }
            }
            impl crate::error::Error for InvalidHandleError {}

            #[derive(Debug, Copy, Clone, PartialEq, Eq)]
            pub struct NullHandleError;
            impl crate::fmt::Display for NullHandleError {
                fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                    f.write_str("null handle")
                }
            }
            impl crate::error::Error for NullHandleError {}

            #[derive(Debug)]
            #[repr(transparent)]
            pub struct HandleOrInvalid {
                handle: RawHandle,
            }
            impl FromRawHandle for HandleOrInvalid {
                unsafe fn from_raw_handle(handle: RawHandle) -> HandleOrInvalid {
                    HandleOrInvalid { handle }
                }
            }
            impl crate::convert::TryFrom<HandleOrInvalid> for OwnedHandle {
                type Error = InvalidHandleError;
                fn try_from(h: HandleOrInvalid) -> crate::result::Result<OwnedHandle, InvalidHandleError> {
                    let raw = h.handle;
                    crate::mem::forget(h);
                    if (raw as isize) == -1 {
                        crate::result::Result::Err(InvalidHandleError)
                    } else {
                        crate::result::Result::Ok(OwnedHandle { handle: raw })
                    }
                }
            }
            impl crate::convert::From<OwnedHandle> for HandleOrInvalid {
                fn from(h: OwnedHandle) -> HandleOrInvalid {
                    HandleOrInvalid { handle: h.into_raw_handle() }
                }
            }

            #[derive(Debug)]
            #[repr(transparent)]
            pub struct HandleOrNull {
                handle: RawHandle,
            }
            impl FromRawHandle for HandleOrNull {
                unsafe fn from_raw_handle(handle: RawHandle) -> HandleOrNull {
                    HandleOrNull { handle }
                }
            }
            impl crate::convert::TryFrom<HandleOrNull> for OwnedHandle {
                type Error = NullHandleError;
                fn try_from(h: HandleOrNull) -> crate::result::Result<OwnedHandle, NullHandleError> {
                    let raw = h.handle;
                    crate::mem::forget(h);
                    if (raw as usize) == 0 {
                        crate::result::Result::Err(NullHandleError)
                    } else {
                        crate::result::Result::Ok(OwnedHandle { handle: raw })
                    }
                }
            }
            impl crate::convert::From<OwnedHandle> for HandleOrNull {
                fn from(h: OwnedHandle) -> HandleOrNull {
                    HandleOrNull { handle: h.into_raw_handle() }
                }
            }

            pub trait AsHandle {
                fn as_handle(&self) -> BorrowedHandle<'_>;
            }
            pub trait AsSocket {
                fn as_socket(&self) -> BorrowedSocket<'_>;
            }

            impl<'handle> AsRawHandle for BorrowedHandle<'handle> {
                fn as_raw_handle(&self) -> RawHandle { self.handle }
            }
            impl<'handle> AsHandle for BorrowedHandle<'handle> {
                fn as_handle(&self) -> BorrowedHandle<'_> { *self }
            }
            impl AsRawHandle for OwnedHandle {
                fn as_raw_handle(&self) -> RawHandle { self.handle }
            }
            impl IntoRawHandle for OwnedHandle {
                fn into_raw_handle(self) -> RawHandle {
                    let h = self.handle;
                    crate::mem::forget(self);
                    h
                }
            }
            impl FromRawHandle for OwnedHandle {
                unsafe fn from_raw_handle(handle: RawHandle) -> OwnedHandle {
                    OwnedHandle { handle }
                }
            }
            impl AsHandle for OwnedHandle {
                fn as_handle(&self) -> BorrowedHandle<'_> {
                    unsafe { BorrowedHandle::borrow_raw(self.handle) }
                }
            }

            impl<'socket> AsRawSocket for BorrowedSocket<'socket> {
                fn as_raw_socket(&self) -> RawSocket { self.socket }
            }
            impl<'socket> AsSocket for BorrowedSocket<'socket> {
                fn as_socket(&self) -> BorrowedSocket<'_> { *self }
            }
            impl AsRawSocket for OwnedSocket {
                fn as_raw_socket(&self) -> RawSocket { self.socket }
            }
            impl IntoRawSocket for OwnedSocket {
                fn into_raw_socket(self) -> RawSocket {
                    let s = self.socket;
                    crate::mem::forget(self);
                    s
                }
            }
            impl FromRawSocket for OwnedSocket {
                unsafe fn from_raw_socket(sock: RawSocket) -> OwnedSocket {
                    OwnedSocket { socket: sock }
                }
            }
            impl AsSocket for OwnedSocket {
                fn as_socket(&self) -> BorrowedSocket<'_> {
                    unsafe { BorrowedSocket::borrow_raw(self.socket) }
                }
            }

            impl<T: AsHandle> AsHandle for &T {
                fn as_handle(&self) -> BorrowedHandle<'_> { (**self).as_handle() }
            }
            impl<T: AsHandle> AsHandle for &mut T {
                fn as_handle(&self) -> BorrowedHandle<'_> { (**self).as_handle() }
            }
            impl<T: AsHandle> AsHandle for crate::boxed::Box<T> {
                fn as_handle(&self) -> BorrowedHandle<'_> { (**self).as_handle() }
            }
            impl<T: AsRawHandle> AsRawHandle for &T {
                fn as_raw_handle(&self) -> RawHandle { (**self).as_raw_handle() }
            }
            impl<T: AsRawHandle> AsRawHandle for &mut T {
                fn as_raw_handle(&self) -> RawHandle { (**self).as_raw_handle() }
            }
            impl<T: AsSocket> AsSocket for &T {
                fn as_socket(&self) -> BorrowedSocket<'_> { (**self).as_socket() }
            }
            impl<T: AsSocket> AsSocket for &mut T {
                fn as_socket(&self) -> BorrowedSocket<'_> { (**self).as_socket() }
            }
            impl<T: AsSocket> AsSocket for crate::boxed::Box<T> {
                fn as_socket(&self) -> BorrowedSocket<'_> { (**self).as_socket() }
            }
            impl<T: AsRawSocket> AsRawSocket for &T {
                fn as_raw_socket(&self) -> RawSocket { (**self).as_raw_socket() }
            }
            impl<T: AsRawSocket> AsRawSocket for &mut T {
                fn as_raw_socket(&self) -> RawSocket { (**self).as_raw_socket() }
            }

            #[cfg(not(badc_next))]
            impl AsRawSocket for crate::net::TcpStream {
                fn as_raw_socket(&self) -> RawSocket {
                    self.__as_raw_socket()
                }
            }
            #[cfg(not(badc_next))]
            impl IntoRawSocket for crate::net::TcpStream {
                fn into_raw_socket(self) -> RawSocket {
                    self.__into_raw_socket()
                }
            }
            #[cfg(not(badc_next))]
            impl FromRawSocket for crate::net::TcpStream {
                unsafe fn from_raw_socket(sock: RawSocket) -> crate::net::TcpStream {
                    unsafe { crate::net::TcpStream::__from_raw_socket(sock) }
                }
            }
            #[cfg(not(badc_next))]
            impl AsSocket for crate::net::TcpStream {
                fn as_socket(&self) -> BorrowedSocket<'_> {
                    unsafe { BorrowedSocket::borrow_raw(self.as_raw_socket()) }
                }
            }
            #[cfg(not(badc_next))]
            impl crate::convert::From<OwnedSocket> for crate::net::TcpStream {
                fn from(s: OwnedSocket) -> crate::net::TcpStream {
                    unsafe { <crate::net::TcpStream as FromRawSocket>::from_raw_socket(s.into_raw_socket()) }
                }
            }
            #[cfg(not(badc_next))]
            impl crate::convert::From<crate::net::TcpStream> for OwnedSocket {
                fn from(s: crate::net::TcpStream) -> OwnedSocket {
                    unsafe { OwnedSocket::from_raw_socket(s.into_raw_socket()) }
                }
            }

            #[cfg(not(badc_next))]
            impl AsRawSocket for crate::net::TcpListener {
                fn as_raw_socket(&self) -> RawSocket {
                    self.__as_raw_socket()
                }
            }
            #[cfg(not(badc_next))]
            impl IntoRawSocket for crate::net::TcpListener {
                fn into_raw_socket(self) -> RawSocket {
                    self.__into_raw_socket()
                }
            }
            #[cfg(not(badc_next))]
            impl FromRawSocket for crate::net::TcpListener {
                unsafe fn from_raw_socket(sock: RawSocket) -> crate::net::TcpListener {
                    unsafe { crate::net::TcpListener::__from_raw_socket(sock) }
                }
            }
            #[cfg(not(badc_next))]
            impl AsSocket for crate::net::TcpListener {
                fn as_socket(&self) -> BorrowedSocket<'_> {
                    unsafe { BorrowedSocket::borrow_raw(self.as_raw_socket()) }
                }
            }
            #[cfg(not(badc_next))]
            impl crate::convert::From<OwnedSocket> for crate::net::TcpListener {
                fn from(s: OwnedSocket) -> crate::net::TcpListener {
                    unsafe { <crate::net::TcpListener as FromRawSocket>::from_raw_socket(s.into_raw_socket()) }
                }
            }
            #[cfg(not(badc_next))]
            impl crate::convert::From<crate::net::TcpListener> for OwnedSocket {
                fn from(s: crate::net::TcpListener) -> OwnedSocket {
                    unsafe { OwnedSocket::from_raw_socket(s.into_raw_socket()) }
                }
            }

            #[cfg(not(badc_next))]
            impl AsRawSocket for crate::net::UdpSocket {
                fn as_raw_socket(&self) -> RawSocket {
                    self.__as_raw_socket()
                }
            }
            #[cfg(not(badc_next))]
            impl IntoRawSocket for crate::net::UdpSocket {
                fn into_raw_socket(self) -> RawSocket {
                    self.__into_raw_socket()
                }
            }
            #[cfg(not(badc_next))]
            impl FromRawSocket for crate::net::UdpSocket {
                unsafe fn from_raw_socket(sock: RawSocket) -> crate::net::UdpSocket {
                    unsafe { crate::net::UdpSocket::__from_raw_socket(sock) }
                }
            }
            #[cfg(not(badc_next))]
            impl AsSocket for crate::net::UdpSocket {
                fn as_socket(&self) -> BorrowedSocket<'_> {
                    unsafe { BorrowedSocket::borrow_raw(self.as_raw_socket()) }
                }
            }
            #[cfg(not(badc_next))]
            impl crate::convert::From<OwnedSocket> for crate::net::UdpSocket {
                fn from(s: OwnedSocket) -> crate::net::UdpSocket {
                    unsafe { <crate::net::UdpSocket as FromRawSocket>::from_raw_socket(s.into_raw_socket()) }
                }
            }
            #[cfg(not(badc_next))]
            impl crate::convert::From<crate::net::UdpSocket> for OwnedSocket {
                fn from(s: crate::net::UdpSocket) -> OwnedSocket {
                    unsafe { OwnedSocket::from_raw_socket(s.into_raw_socket()) }
                }
            }
        }

        pub mod fs {
            use crate::fs::__symlink;
            use crate::io;
            use crate::path::Path;

            pub trait FileExt {
                fn seek_read(&self, buf: &mut [u8], offset: u64) -> io::Result<usize>;
                fn seek_write(&self, buf: &[u8], offset: u64) -> io::Result<usize>;
            }
            pub trait OpenOptionsExt {
                fn access_mode(&mut self, access: u32) -> &mut Self;
                fn share_mode(&mut self, share: u32) -> &mut Self;
                fn custom_flags(&mut self, flags: u32) -> &mut Self;
                fn attributes(&mut self, attributes: u32) -> &mut Self;
                fn security_qos_flags(&mut self, flags: u32) -> &mut Self;
            }
            pub trait MetadataExt {
                fn file_attributes(&self) -> u32;
                fn creation_time(&self) -> u64;
                fn last_access_time(&self) -> u64;
                fn last_write_time(&self) -> u64;
                fn file_size(&self) -> u64;
                #[unstable(feature = "windows_by_handle")]
                fn volume_serial_number(&self) -> Option<u32>;
                #[unstable(feature = "windows_by_handle")]
                fn number_of_links(&self) -> Option<u32>;
                #[unstable(feature = "windows_by_handle")]
                fn file_index(&self) -> Option<u64>;
            }
            pub trait FileTypeExt {
                fn is_symlink_dir(&self) -> bool;
                fn is_symlink_file(&self) -> bool;
            }
            pub trait FileTimesExt {
                fn set_created(self, t: crate::time::SystemTime) -> Self;
            }

            pub fn symlink_file<P: AsRef<Path>, Q: AsRef<Path>>(original: P, link: Q) -> io::Result<()> {
                __symlink(original.as_ref(), link.as_ref(), false)
            }
            pub fn symlink_dir<P: AsRef<Path>, Q: AsRef<Path>>(original: P, link: Q) -> io::Result<()> {
                __symlink(original.as_ref(), link.as_ref(), true)
            }
        }

        #[cfg(badc_next)]
        pub mod process {
            use crate::ffi::OsStr;
            use crate::os::windows::io::BorrowedHandle;
            use crate::process::Command;

            pub trait CommandExt {
                fn creation_flags(&mut self, flags: u32) -> &mut Command;
                fn show_window(&mut self, cmd_show: u16) -> &mut Command;
                #[unstable(feature = "windows_process_extensions_force_quotes")]
                fn force_quotes(&mut self, enabled: bool) -> &mut Command;
                fn raw_arg<S: AsRef<OsStr>>(&mut self, text_to_append_as_is: S) -> &mut Command;
                #[unstable(feature = "windows_process_extensions_async_pipes")]
                fn async_pipes(&mut self, always_async: bool) -> &mut Command;
                #[unstable(feature = "windows_process_extensions_inherit_handles")]
                fn inherit_handles(&mut self, inherit_handles: bool) -> &mut Command;
            }
            pub trait ChildExt {
                fn main_thread_handle(&self) -> BorrowedHandle<'_>;
            }
            pub trait ExitStatusExt {
                fn from_raw(raw: u32) -> Self;
            }
            pub trait ExitCodeExt {
                #[unstable(feature = "windows_process_exit_code_from")]
                fn from_raw(raw: u32) -> Self;
            }
        }

        #[cfg(not(badc_next))]
        pub mod process {
            pub trait CommandExt {
                fn creation_flags(&mut self, flags: u32) -> &mut Self;
                fn raw_arg<S: crate::convert::AsRef<crate::ffi::OsStr>>(&mut self, text_to_append_as_is: S) -> &mut Self;
                fn async_pipes(&mut self, always_async: bool) -> &mut Self;
            }
            impl CommandExt for crate::process::Command {
                fn creation_flags(&mut self, _flags: u32) -> &mut crate::process::Command { self }
                fn raw_arg<S: crate::convert::AsRef<crate::ffi::OsStr>>(
                    &mut self,
                    text_to_append_as_is: S,
                ) -> &mut crate::process::Command {
                    self.arg(text_to_append_as_is)
                }
                fn async_pipes(&mut self, _always_async: bool) -> &mut crate::process::Command { self }
            }
            pub trait ExitStatusExt {
                fn from_raw(raw: u32) -> Self;
            }
            impl ExitStatusExt for crate::process::ExitStatus {
                fn from_raw(raw: u32) -> crate::process::ExitStatus {
                    crate::process::ExitStatus::__from_raw(raw as i32)
                }
            }
        }

        pub mod prelude {
            pub use crate::os::windows::ffi::{OsStrExt, OsStringExt};
            pub use crate::os::windows::fs::{FileExt, MetadataExt, OpenOptionsExt};
            pub use crate::os::windows::io::{
                AsHandle, AsRawHandle, AsRawSocket, AsSocket, BorrowedHandle, BorrowedSocket,
                FromRawHandle, FromRawSocket, IntoRawHandle, IntoRawSocket, OwnedHandle,
                OwnedSocket, RawHandle, RawSocket,
            };
        }
    }
}

#[cfg(not(badc_next))]
pub mod range {
    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
    pub struct Range<Idx> {
        pub start: Idx,
        pub end: Idx,
    }
    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
    pub struct RangeInclusive<Idx> {
        pub start: Idx,
        pub last: Idx,
    }
    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
    pub struct RangeFrom<Idx> {
        pub start: Idx,
    }
    pub use crate::ops::RangeTo;
    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
    pub struct RangeToInclusive<Idx> {
        pub last: Idx,
    }
    impl<Idx: crate::cmp::PartialOrd> RangeToInclusive<Idx> {
        pub const fn contains<U: crate::cmp::PartialOrd<Idx>>(&self, item: &U) -> bool
        where
            Idx: crate::cmp::PartialOrd<U>,
        {
            *item <= self.last
        }
    }
    impl<Idx> crate::convert::From<crate::ops::RangeToInclusive<Idx>> for RangeToInclusive<Idx> {
        fn from(r: crate::ops::RangeToInclusive<Idx>) -> Self {
            Self { last: r.end }
        }
    }
    impl<Idx> crate::convert::From<RangeToInclusive<Idx>> for crate::ops::RangeToInclusive<Idx> {
        fn from(r: RangeToInclusive<Idx>) -> Self {
            Self { end: r.last }
        }
    }
    impl<Idx: crate::cmp::PartialOrd> Range<Idx> {
        pub const fn contains<U: crate::cmp::PartialOrd<Idx>>(&self, item: &U) -> bool
        where
            Idx: crate::cmp::PartialOrd<U>,
        {
            self.start <= *item && *item < self.end
        }
        pub const fn is_empty(&self) -> bool {
            !(self.start < self.end)
        }
    }
    impl<Idx: crate::cmp::PartialOrd> RangeInclusive<Idx> {
        pub const fn contains<U: crate::cmp::PartialOrd<Idx>>(&self, item: &U) -> bool
        where
            Idx: crate::cmp::PartialOrd<U>,
        {
            self.start <= *item && *item <= self.last
        }
        pub const fn is_empty(&self) -> bool {
            !(self.start <= self.last)
        }
    }
    impl<Idx> crate::convert::From<crate::ops::Range<Idx>> for Range<Idx> {
        fn from(r: crate::ops::Range<Idx>) -> Self {
            Range { start: r.start, end: r.end }
        }
    }
    impl<Idx> crate::convert::From<Range<Idx>> for crate::ops::Range<Idx> {
        fn from(r: Range<Idx>) -> Self {
            crate::ops::Range { start: r.start, end: r.end }
        }
    }
}

