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
    use crate::num::NonZero;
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

    /// The `va_list` of C: AAPCS64 10.1.5 on Linux, the System V ABI 3.5.7 on x86-64, and
    /// elsewhere the address of the next argument.
    #[cfg(all(target_arch = "aarch64", target_os = "linux"))]
    #[repr(C)]
    #[derive(Debug, Clone, Copy)]
    struct VaListInner {
        stack: *const c_void,
        gr_top: *const c_void,
        vr_top: *const c_void,
        gr_offs: i32,
        vr_offs: i32,
    }
    #[cfg(all(target_arch = "x86_64", not(windows)))]
    #[repr(C)]
    #[derive(Debug, Clone, Copy)]
    #[badc_pass_by_address]
    struct VaListInner {
        gp_offset: i32,
        fp_offset: i32,
        overflow_arg_area: *const c_void,
        reg_save_area: *const c_void,
    }
    #[cfg(not(any(
        all(target_arch = "aarch64", target_os = "linux"),
        all(target_arch = "x86_64", not(windows)),
    )))]
    #[repr(transparent)]
    #[derive(Debug, Clone, Copy)]
    struct VaListInner {
        ptr: *const c_void,
    }

    /// The variable arguments of a C-variadic function. The parameter `...` makes one.
    #[repr(transparent)]
    pub struct VaList<'a> {
        inner: VaListInner,
        _marker: crate::marker::PhantomData<&'a ()>,
    }
    impl<'f> VaList<'f> {
        /// Takes the next argument.
        ///
        /// # Safety
        /// There has to be one, of a type that is compatible with `T`.
        #[inline]
        pub unsafe fn next_arg<T: VaArgSafe>(&mut self) -> T {
            unsafe { crate::intrinsics::va_arg(self) }
        }
    }
    impl fmt::Debug for VaList<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("VaList").field(&self.inner).finish()
        }
    }
    impl Clone for VaList<'_> {
        #[inline]
        fn clone(&self) -> Self {
            Self { inner: self.inner, _marker: self._marker }
        }
    }
    impl Drop for VaList<'_> {
        #[inline]
        fn drop(&mut self) {}
    }

    /// The types that C passes as they are among variable arguments.
    #[unstable(feature = "c_variadic_va_arg_safe")]
    pub unsafe trait VaArgSafe: __Sealed {}
    trait __Sealed {}
    macro_rules! __va_arg_safe {
        ($($t:ty)*) => { $(
            impl __Sealed for $t {}
            unsafe impl VaArgSafe for $t {}
        )* };
    }
    __va_arg_safe! { i32 i64 isize u32 u64 usize f64 }
    impl<T> __Sealed for *mut T {}
    unsafe impl<T> VaArgSafe for *mut T {}
    impl<T> __Sealed for *const T {}
    unsafe impl<T> VaArgSafe for *const T {}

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
    #[cfg(any(windows, target_pointer_width = "32"))]
    pub type c_long = i32;
    #[cfg(not(any(windows, target_pointer_width = "32")))]
    pub type c_long = i64;
    #[cfg(any(windows, target_pointer_width = "32"))]
    pub type c_ulong = u32;
    #[cfg(not(any(windows, target_pointer_width = "32")))]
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
    impl From<Vec<NonZero<u8>>> for CString {
        fn from(bytes: Vec<NonZero<u8>>) -> CString {
            let (at, len, capacity) = bytes.into_raw_parts();
            unsafe { CString::from_vec_unchecked(Vec::from_raw_parts(at.cast(), len, capacity)) }
        }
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

    #[cfg(has_std)]
    pub use crate::__os_str::{OsStr, OsString, os_str};

    mod __string_impls {
        use super::{CStr, CString};
        use crate::borrow::{Cow, ToOwned};
        use crate::boxed::Box;
        use crate::rc::Rc;
        use crate::sync::Arc;

        __owner_conversions!(CStr, CString);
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
        __default_empty!(Box<CStr> Rc<CStr> Arc<CStr>);
    }
}
