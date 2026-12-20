pub mod ffi {
    pub type c_void = u8;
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

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct FromBytesWithNulError;
    impl crate::fmt::Display for FromBytesWithNulError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "data provided does not contain a nul terminator")
        }
    }
    impl crate::error::Error for FromBytesWithNulError {}

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct FromBytesUntilNulError;
    impl crate::fmt::Display for FromBytesUntilNulError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "data provided does not contain a nul")
        }
    }
    impl crate::error::Error for FromBytesUntilNulError {}

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct NulError {
        pos: usize,
    }
    impl NulError {
        pub fn nul_position(&self) -> usize { self.pos }
        pub fn into_vec(self) -> crate::vec::Vec<u8> { crate::vec::Vec::new() }
    }
    impl crate::fmt::Display for NulError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "nul byte found in provided data")
        }
    }
    impl crate::error::Error for NulError {}

    #[derive(Clone, PartialEq, Eq, Debug)]
    pub struct FromVecWithNulError {
        data: crate::vec::Vec<u8>,
    }
    impl FromVecWithNulError {
        pub fn into_bytes(self) -> crate::vec::Vec<u8> { self.data }
        pub fn as_bytes(&self) -> &[u8] { self.data.as_slice() }
    }
    impl crate::fmt::Display for FromVecWithNulError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, "data provided does not contain a trailing nul byte")
        }
    }
    impl crate::error::Error for FromVecWithNulError {}

    #[repr(transparent)]
    pub struct CStr {
        pub __first: u8,
    }

    impl CStr {
        pub unsafe fn from_ptr(ptr: *const c_char) -> &CStr {
            unsafe { &*(ptr as *const CStr) }
        }
        pub fn from_bytes_with_nul(bytes: &[u8]) -> crate::result::Result<&CStr, FromBytesWithNulError> {
            if bytes.is_empty() || bytes[bytes.len() - 1] != 0 {
                return crate::result::Result::Err(FromBytesWithNulError);
            }
            let mut i: usize = 0;
            while i + 1 < bytes.len() {
                if bytes[i] == 0 {
                    return crate::result::Result::Err(FromBytesWithNulError);
                }
                i += 1;
            }
            crate::result::Result::Ok(unsafe { CStr::from_ptr(bytes.as_ptr() as *const c_char) })
        }
        pub fn from_bytes_until_nul(bytes: &[u8]) -> crate::result::Result<&CStr, FromBytesUntilNulError> {
            let mut i: usize = 0;
            while i < bytes.len() {
                if bytes[i] == 0 {
                    return crate::result::Result::Ok(unsafe { CStr::from_ptr(bytes.as_ptr() as *const c_char) });
                }
                i += 1;
            }
            crate::result::Result::Err(FromBytesUntilNulError)
        }
        pub unsafe fn from_bytes_with_nul_unchecked(bytes: &[u8]) -> &CStr {
            unsafe { CStr::from_ptr(bytes.as_ptr() as *const c_char) }
        }
        pub const fn as_ptr(&self) -> *const c_char {
            (self as *const CStr) as *const c_char
        }
        pub fn count_bytes(&self) -> usize {
            let p = (self as *const CStr) as *const u8;
            let mut n: usize = 0;
            unsafe {
                while *p.add(n) != 0 {
                    n += 1;
                }
            }
            n
        }
        pub fn is_empty(&self) -> bool {
            self.count_bytes() == 0
        }
        pub fn to_bytes(&self) -> &[u8] {
            let len = self.count_bytes();
            unsafe { crate::slice::from_raw_parts(self.as_ptr() as *const u8, len) }
        }
        pub fn to_bytes_with_nul(&self) -> &[u8] {
            let len = self.count_bytes();
            unsafe { crate::slice::from_raw_parts(self.as_ptr() as *const u8, len + 1) }
        }
        pub fn to_str(&self) -> crate::result::Result<&str, crate::str::Utf8Error> {
            crate::str::from_utf8(self.to_bytes())
        }
        pub fn to_string_lossy(&self) -> crate::borrow::Cow<str> {
            crate::string::String::from_utf8_lossy(self.to_bytes())
        }
    }
    impl crate::cmp::PartialEq for CStr {
        fn eq(&self, other: &CStr) -> bool {
            self.to_bytes() == other.to_bytes()
        }
    }
    impl crate::cmp::Eq for CStr {}
    impl crate::hash::Hash for CStr {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            state.write(self.to_bytes_with_nul());
        }
    }
    impl crate::default::Default for &CStr {
        fn default() -> &CStr {
            unsafe { CStr::from_bytes_with_nul_unchecked(b"\0") }
        }
    }
    impl crate::fmt::Debug for CStr {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            match self.to_str() {
                crate::result::Result::Ok(s) => crate::fmt::Debug::fmt(&s, f),
                crate::result::Result::Err(_) => crate::fmt::Debug::fmt(&self.to_bytes(), f),
            }
        }
    }
    impl crate::borrow::ToOwned for CStr {
        type Owned = CString;
        fn to_owned(&self) -> CString {
            let bs = self.to_bytes_with_nul();
            let mut v: crate::vec::Vec<u8> = crate::vec::Vec::with_capacity(bs.len());
            let mut i: usize = 0;
            while i < bs.len() {
                v.push(bs[i]);
                i += 1;
            }
            CString { inner: v }
        }
    }

    #[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct CString {
        inner: crate::vec::Vec<u8>,
    }
    impl crate::default::Default for CString {
        fn default() -> CString {
            let mut v: crate::vec::Vec<u8> = crate::vec::Vec::with_capacity(1);
            v.push(0);
            CString { inner: v }
        }
    }
    impl<'a> crate::convert::From<&'a CStr> for crate::borrow::Cow<'a, CStr> {
        fn from(s: &'a CStr) -> crate::borrow::Cow<'a, CStr> {
            crate::borrow::Cow::Borrowed(s)
        }
    }
    impl<'a> crate::convert::From<CString> for crate::borrow::Cow<'a, CStr> {
        fn from(s: CString) -> crate::borrow::Cow<'a, CStr> {
            crate::borrow::Cow::Owned(s)
        }
    }
    impl<'a> crate::convert::From<&'a CString> for crate::borrow::Cow<'a, CStr> {
        fn from(s: &'a CString) -> crate::borrow::Cow<'a, CStr> {
            crate::borrow::Cow::Borrowed(s.as_c_str())
        }
    }
    impl CString {
        pub fn new<T: crate::convert::Into<crate::vec::Vec<u8>>>(t: T) -> crate::result::Result<CString, NulError> {
            let mut v: crate::vec::Vec<u8> = crate::convert::Into::into(t);
            let mut i: usize = 0;
            while i < v.len() {
                if v[i] == 0 {
                    return crate::result::Result::Err(NulError { pos: i });
                }
                i += 1;
            }
            v.push(0);
            crate::result::Result::Ok(CString { inner: v })
        }
        pub unsafe fn from_vec_unchecked(mut v: crate::vec::Vec<u8>) -> CString {
            v.push(0);
            CString { inner: v }
        }
        pub fn from_vec_with_nul(v: crate::vec::Vec<u8>) -> crate::result::Result<CString, FromVecWithNulError> {
            if v.is_empty() || v[v.len() - 1] != 0 {
                return crate::result::Result::Err(FromVecWithNulError { data: v });
            }
            let mut i: usize = 0;
            while i + 1 < v.len() {
                if v[i] == 0 {
                    return crate::result::Result::Err(FromVecWithNulError { data: v });
                }
                i += 1;
            }
            crate::result::Result::Ok(CString { inner: v })
        }
        pub unsafe fn from_vec_with_nul_unchecked(v: crate::vec::Vec<u8>) -> CString {
            CString { inner: v }
        }
        pub fn as_ptr(&self) -> *const c_char {
            self.inner.as_ptr() as *const c_char
        }
        pub fn as_c_str(&self) -> &CStr {
            unsafe { CStr::from_ptr(self.as_ptr()) }
        }
        pub fn as_bytes(&self) -> &[u8] {
            let s = self.inner.as_slice();
            if s.is_empty() { s } else { &s[..s.len() - 1] }
        }
        pub fn as_bytes_with_nul(&self) -> &[u8] {
            self.inner.as_slice()
        }
        pub fn into_bytes(mut self) -> crate::vec::Vec<u8> {
            let _ = self.inner.pop();
            self.inner
        }
        pub fn into_bytes_with_nul(self) -> crate::vec::Vec<u8> {
            self.inner
        }
        pub fn into_boxed_c_str(self) -> crate::boxed::Box<CStr> {
            <crate::boxed::Box<CStr> as crate::convert::From<&CStr>>::from(self.as_c_str())
        }
        pub fn into_string(self) -> crate::result::Result<crate::string::String, IntoStringError> {
            let bytes = self.into_bytes();
            match crate::string::String::from_utf8(bytes) {
                crate::result::Result::Ok(s) => crate::result::Result::Ok(s),
                crate::result::Result::Err(e) => {
                    let utf8_err = e.utf8_error();
                    let mut v = e.into_bytes();
                    v.push(0);
                    crate::result::Result::Err(IntoStringError {
                        inner: CString { inner: v },
                        error: utf8_err,
                    })
                }
            }
        }
        pub fn into_raw(self) -> *mut c_char {
            let len = self.inner.len();
            let raw = unsafe { crate::alloc::malloc(if len == 0 { 1 } else { len }) };
            if len > 0 {
                unsafe { crate::alloc::memcpy(raw, self.inner.as_ptr(), len); }
            }
            raw as *mut c_char
        }
        pub unsafe fn from_raw(ptr: *mut c_char) -> CString {
            let mut v: crate::vec::Vec<u8> = crate::vec::Vec::new();
            let mut i: usize = 0;
            loop {
                let b = unsafe { *((ptr as *const u8).add(i)) };
                v.push(b);
                if b == 0 {
                    break;
                }
                i += 1;
            }
            unsafe { crate::alloc::free(ptr as *mut u8); }
            CString { inner: v }
        }
    }
    impl crate::convert::From<CString> for crate::vec::Vec<u8> {
        fn from(s: CString) -> crate::vec::Vec<u8> {
            s.into_bytes()
        }
    }
    impl crate::ops::Deref for CString {
        type Target = CStr;
        fn deref(&self) -> &CStr { self.as_c_str() }
    }
    impl crate::fmt::Debug for CString {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(self.as_c_str(), f)
        }
    }
    #[derive(Clone, PartialEq, Eq, Debug)]
    pub struct IntoStringError {
        inner: CString,
        error: crate::str::Utf8Error,
    }
    impl IntoStringError {
        pub fn into_cstring(self) -> CString { self.inner }
        pub fn utf8_error(&self) -> crate::str::Utf8Error { self.error }
    }
    impl crate::fmt::Display for IntoStringError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("C string contained non-utf8 bytes")
        }
    }
    impl crate::error::Error for IntoStringError {}
    impl crate::convert::AsRef<CStr> for CStr {
        fn as_ref(&self) -> &CStr { self }
    }
    impl crate::convert::AsRef<CStr> for &CStr {
        fn as_ref(&self) -> &CStr { *self }
    }
    impl crate::convert::AsRef<CStr> for CString {
        fn as_ref(&self) -> &CStr { self.as_c_str() }
    }
    impl crate::borrow::Borrow<CStr> for CString {
        fn borrow(&self) -> &CStr { self.as_c_str() }
    }
    impl crate::convert::From<&CStr> for crate::boxed::Box<CStr> {
        fn from(s: &CStr) -> crate::boxed::Box<CStr> {
            let bs = s.to_bytes_with_nul();
            let len = bs.len();
            let raw = unsafe { crate::alloc::malloc(if len == 0 { 1 } else { len }) };
            unsafe {
                if len > 0 {
                    crate::alloc::memcpy(raw, bs.as_ptr(), len);
                } else {
                    *raw = 0;
                }
                crate::boxed::Box { __ptr: raw as *mut CStr }
            }
        }
    }
    impl crate::convert::From<CString> for crate::boxed::Box<CStr> {
        fn from(s: CString) -> crate::boxed::Box<CStr> {
            s.into_boxed_c_str()
        }
    }
    impl crate::convert::From<crate::boxed::Box<CStr>> for CString {
        fn from(s: crate::boxed::Box<CStr>) -> CString {
            (*s).to_owned()
        }
    }
    impl crate::convert::From<&CStr> for CString {
        fn from(s: &CStr) -> CString {
            s.to_owned()
        }
    }
    impl crate::convert::From<&CStr> for crate::sync::Arc<CStr> {
        fn from(s: &CStr) -> crate::sync::Arc<CStr> {
            let bs = s.to_bytes_with_nul();
            let len = bs.len();
            let hdr = 2 * crate::mem::size_of::<usize>();
            let raw = unsafe { crate::alloc::malloc(hdr + if len == 0 { 1 } else { len }) };
            unsafe {
                *(raw as *mut usize) = 1;
                *((raw as usize + crate::mem::size_of::<usize>()) as *mut usize) = 1;
                if len > 0 {
                    crate::alloc::memcpy(((raw as usize) + hdr) as *mut u8, bs.as_ptr(), len);
                } else {
                    *(((raw as usize) + hdr) as *mut u8) = 0;
                }
                crate::sync::Arc { __arc_ptr: raw as *mut crate::sync::ArcInner<CStr> }
            }
        }
    }
    impl crate::convert::From<CString> for crate::sync::Arc<CStr> {
        fn from(s: CString) -> crate::sync::Arc<CStr> {
            <crate::sync::Arc<CStr> as crate::convert::From<&CStr>>::from(s.as_c_str())
        }
    }
    impl crate::convert::From<crate::boxed::Box<CStr>> for crate::sync::Arc<CStr> {
        fn from(s: crate::boxed::Box<CStr>) -> crate::sync::Arc<CStr> {
            <crate::sync::Arc<CStr> as crate::convert::From<&CStr>>::from(&*s)
        }
    }
    impl crate::convert::From<&CStr> for crate::rc::Rc<CStr> {
        fn from(s: &CStr) -> crate::rc::Rc<CStr> {
            let bs = s.to_bytes_with_nul();
            let len = bs.len();
            let hdr = 2 * crate::mem::size_of::<usize>();
            let raw = unsafe { crate::alloc::malloc(hdr + if len == 0 { 1 } else { len }) };
            unsafe {
                *(raw as *mut usize) = 1;
                *((raw as usize + crate::mem::size_of::<usize>()) as *mut usize) = 1;
                if len > 0 {
                    crate::alloc::memcpy(((raw as usize) + hdr) as *mut u8, bs.as_ptr(), len);
                } else {
                    *(((raw as usize) + hdr) as *mut u8) = 0;
                }
                crate::rc::Rc { __rc_ptr: raw as *mut crate::rc::RcInner<CStr> }
            }
        }
    }
    impl crate::convert::From<CString> for crate::rc::Rc<CStr> {
        fn from(s: CString) -> crate::rc::Rc<CStr> {
            <crate::rc::Rc<CStr> as crate::convert::From<&CStr>>::from(s.as_c_str())
        }
    }
    impl crate::convert::From<crate::boxed::Box<CStr>> for crate::rc::Rc<CStr> {
        fn from(s: crate::boxed::Box<CStr>) -> crate::rc::Rc<CStr> {
            <crate::rc::Rc<CStr> as crate::convert::From<&CStr>>::from(&*s)
        }
    }

    #[repr(transparent)]
    pub struct OsStr {
        inner: [u8],
    }

    pub mod os_str {
        pub struct Display {
            pub(crate) inner: &super::OsStr,
        }
        impl crate::fmt::Display for Display {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                match self.inner.to_string_lossy() {
                    crate::borrow::Cow::Borrowed(s) => crate::fmt::Write::write_str(f, s),
                    crate::borrow::Cow::Owned(s) => crate::fmt::Write::write_str(f, s.as_str()),
                }
            }
        }
        impl crate::fmt::Debug for Display {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                match self.inner.to_string_lossy() {
                    crate::borrow::Cow::Borrowed(s) => crate::fmt::Debug::fmt(&s, f),
                    crate::borrow::Cow::Owned(s) => crate::fmt::Debug::fmt(&s.as_str(), f),
                }
            }
        }
    }

    impl OsStr {
        pub fn new<S: crate::convert::AsRef<OsStr>>(s: &S) -> &OsStr {
            <S as crate::convert::AsRef<OsStr>>::as_ref(s)
        }
        pub fn from_str(s: &str) -> &OsStr {
            unsafe { crate::mem::transmute::<&str, &OsStr>(s) }
        }
        pub fn as_encoded_bytes(&self) -> &[u8] {
            unsafe { crate::mem::transmute::<&OsStr, &[u8]>(self) }
        }
        pub unsafe fn from_encoded_bytes_unchecked(bytes: &[u8]) -> &OsStr {
            unsafe { crate::mem::transmute::<&[u8], &OsStr>(bytes) }
        }
        pub fn to_str(&self) -> crate::option::Option<&str> {
            crate::str::from_utf8(self.as_encoded_bytes()).ok()
        }
        pub fn to_string_lossy(&self) -> crate::borrow::Cow<str> {
            crate::string::String::from_utf8_lossy(self.as_encoded_bytes())
        }
        pub fn display(&self) -> os_str::Display {
            os_str::Display { inner: self }
        }
        pub fn to_os_string(&self) -> OsString {
            OsString {
                inner: unsafe {
                    crate::string::String::from_utf8_unchecked(self.as_encoded_bytes().to_vec())
                },
            }
        }
        pub fn len(&self) -> usize {
            self.as_encoded_bytes().len()
        }
        pub fn is_empty(&self) -> bool {
            self.len() == 0
        }
        pub fn eq_ignore_ascii_case<S: crate::convert::AsRef<OsStr>>(&self, other: S) -> bool {
            crate::slice::eq_ignore_ascii_case(
                self.as_encoded_bytes(),
                <S as crate::convert::AsRef<OsStr>>::as_ref(&other).as_encoded_bytes(),
            )
        }
        pub fn is_ascii(&self) -> bool {
            self.as_encoded_bytes().is_ascii()
        }
        pub fn to_ascii_lowercase(&self) -> OsString {
            let mut v = self.as_encoded_bytes().to_vec();
            let mut i: usize = 0;
            while i < v.len() {
                if v[i] >= b'A' && v[i] <= b'Z' {
                    v[i] = v[i] + 32;
                }
                i += 1;
            }
            OsString {
                inner: unsafe { crate::string::String::from_utf8_unchecked(v) },
            }
        }
        pub fn to_ascii_uppercase(&self) -> OsString {
            let mut v = self.as_encoded_bytes().to_vec();
            let mut i: usize = 0;
            while i < v.len() {
                if v[i] >= b'a' && v[i] <= b'z' {
                    v[i] = v[i] - 32;
                }
                i += 1;
            }
            OsString {
                inner: unsafe { crate::string::String::from_utf8_unchecked(v) },
            }
        }
        pub fn make_ascii_lowercase(&mut self) {
            let mut i: usize = 0;
            while i < self.inner.len() {
                if self.inner[i] >= b'A' && self.inner[i] <= b'Z' {
                    self.inner[i] = self.inner[i] + 32;
                }
                i += 1;
            }
        }
        pub fn make_ascii_uppercase(&mut self) {
            let mut i: usize = 0;
            while i < self.inner.len() {
                if self.inner[i] >= b'a' && self.inner[i] <= b'z' {
                    self.inner[i] = self.inner[i] - 32;
                }
                i += 1;
            }
        }
    }
    impl crate::cmp::PartialEq for OsStr {
        fn eq(&self, other: &OsStr) -> bool {
            self.as_encoded_bytes() == other.as_encoded_bytes()
        }
    }
    impl crate::cmp::PartialEq<str> for OsStr {
        fn eq(&self, other: &str) -> bool {
            self.as_encoded_bytes() == other.as_bytes()
        }
    }
    impl crate::cmp::PartialEq<&str> for OsStr {
        fn eq(&self, other: &&str) -> bool {
            self.as_encoded_bytes() == (*other).as_bytes()
        }
    }
    impl crate::cmp::PartialEq<str> for &OsStr {
        fn eq(&self, other: &str) -> bool {
            self.as_encoded_bytes() == other.as_bytes()
        }
    }
    impl crate::cmp::PartialEq<&str> for &OsStr {
        fn eq(&self, other: &&str) -> bool {
            self.as_encoded_bytes() == (*other).as_bytes()
        }
    }
    impl crate::hash::Hash for OsStr {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            crate::hash::Hash::hash(self.as_encoded_bytes(), state);
        }
    }
    impl crate::cmp::Eq for OsStr {}
    impl crate::cmp::PartialOrd for OsStr {
        fn partial_cmp(&self, other: &OsStr) -> crate::option::Option<crate::cmp::Ordering> {
            crate::option::Option::Some(crate::cmp::Ord::cmp(self, other))
        }
    }
    impl crate::cmp::Ord for OsStr {
        fn cmp(&self, other: &OsStr) -> crate::cmp::Ordering {
            let a = self.as_encoded_bytes();
            let b = other.as_encoded_bytes();
            let n = if a.len() < b.len() { a.len() } else { b.len() };
            let mut i: usize = 0;
            while i < n {
                if a[i] < b[i] { return crate::cmp::Ordering::Less; }
                if a[i] > b[i] { return crate::cmp::Ordering::Greater; }
                i += 1;
            }
            crate::cmp::Ord::cmp(&a.len(), &b.len())
        }
    }
    impl crate::hash::Hash for OsStr {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            state.write(self.as_encoded_bytes());
            state.write_u8(0xff);
        }
    }
    impl crate::fmt::Debug for OsStr {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            match self.to_str() {
                crate::option::Option::Some(s) => crate::fmt::Debug::fmt(&s, f),
                crate::option::Option::None => crate::fmt::Debug::fmt(&self.as_encoded_bytes(), f),
            }
        }
    }
    impl crate::borrow::ToOwned for OsStr {
        type Owned = OsString;
        fn to_owned(&self) -> OsString { self.to_os_string() }
    }
    impl crate::convert::AsRef<OsStr> for OsStr {
        fn as_ref(&self) -> &OsStr { self }
    }
    impl crate::convert::AsRef<OsStr> for &OsStr {
        fn as_ref(&self) -> &OsStr { *self }
    }
    impl crate::convert::AsRef<OsStr> for str {
        fn as_ref(&self) -> &OsStr { OsStr::from_str(self) }
    }
    impl crate::convert::AsRef<OsStr> for &str {
        fn as_ref(&self) -> &OsStr { OsStr::from_str(*self) }
    }
    impl crate::convert::AsRef<OsStr> for &&str {
        fn as_ref(&self) -> &OsStr { OsStr::from_str(**self) }
    }
    impl crate::convert::AsRef<OsStr> for crate::string::String {
        fn as_ref(&self) -> &OsStr { OsStr::from_str(crate::string::String::as_str(self)) }
    }
    impl crate::convert::AsRef<OsStr> for &crate::string::String {
        fn as_ref(&self) -> &OsStr { OsStr::from_str(crate::string::String::as_str(*self)) }
    }
    impl crate::convert::AsRef<OsStr> for &&crate::string::String {
        fn as_ref(&self) -> &OsStr { OsStr::from_str(crate::string::String::as_str(**self)) }
    }

    #[repr(transparent)]
    #[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub struct OsString {
        pub inner: crate::string::String,
    }

    impl OsString {
        pub fn new() -> OsString { OsString { inner: crate::string::String::new() } }
        pub fn with_capacity(capacity: usize) -> OsString {
            OsString { inner: crate::string::String::with_capacity(capacity) }
        }
        pub fn as_os_str(&self) -> &OsStr {
            unsafe { OsStr::from_encoded_bytes_unchecked(self.inner.as_bytes()) }
        }
        pub fn into_encoded_bytes(self) -> crate::vec::Vec<u8> {
            self.inner.into_bytes()
        }
        pub unsafe fn from_encoded_bytes_unchecked(bytes: crate::vec::Vec<u8>) -> OsString {
            OsString { inner: unsafe { crate::string::String::from_utf8_unchecked(bytes) } }
        }
        pub fn to_str(&self) -> crate::option::Option<&str> {
            crate::str::from_utf8(self.inner.as_bytes()).ok()
        }
        pub fn to_string_lossy(&self) -> crate::borrow::Cow<str> {
            crate::string::String::from_utf8_lossy(self.inner.as_bytes())
        }
        pub fn into_string(self) -> crate::result::Result<crate::string::String, OsString> {
            if crate::str::from_utf8(self.inner.as_bytes()).is_ok() {
                crate::result::Result::Ok(self.inner)
            } else {
                crate::result::Result::Err(self)
            }
        }
        pub fn into_boxed_os_str(self) -> crate::boxed::Box<OsStr> {
            <crate::boxed::Box<OsStr> as crate::convert::From<OsString>>::from(self)
        }
        pub fn push<P: crate::convert::AsRef<OsStr>>(&mut self, s: P) {
            let bytes = <P as crate::convert::AsRef<OsStr>>::as_ref(&s).as_encoded_bytes();
            unsafe {
                self.inner.as_mut_vec().extend_from_slice(bytes);
            }
        }
        pub fn len(&self) -> usize { self.inner.len() }
        pub fn is_empty(&self) -> bool { self.inner.is_empty() }
        pub fn clear(&mut self) { self.inner.clear(); }
        pub unsafe fn from_encoded_bytes_unchecked(bytes: crate::vec::Vec<u8>) -> OsString {
            OsString { inner: unsafe { crate::string::String::from_utf8_unchecked(bytes) } }
        }
    }
    impl<P: crate::convert::AsRef<OsStr>> crate::iter::Extend<P> for OsString {
        fn extend<T: crate::iter::IntoIterator<Item = P>>(&mut self, iter: T) {
            for s in iter {
                self.push(s);
            }
        }
    }
    impl<P: crate::convert::AsRef<OsStr>> crate::iter::FromIterator<P> for OsString {
        fn from_iter<T: crate::iter::IntoIterator<Item = P>>(iter: T) -> OsString {
            let mut out = OsString::new();
            out.extend(iter);
            out
        }
    }
    impl crate::convert::AsRef<OsStr> for OsString {
        fn as_ref(&self) -> &OsStr { self.as_os_str() }
    }
    impl crate::convert::AsRef<OsStr> for &OsString {
        fn as_ref(&self) -> &OsStr { self.as_os_str() }
    }
    impl crate::convert::AsRef<OsStr> for &&OsString {
        fn as_ref(&self) -> &OsStr { (*self).as_os_str() }
    }
    impl crate::ops::Deref for OsString {
        type Target = OsStr;
        fn deref(&self) -> &OsStr { self.as_os_str() }
    }
    impl crate::borrow::Borrow<OsStr> for OsString {
        fn borrow(&self) -> &OsStr { self.as_os_str() }
    }
    impl crate::cmp::PartialEq<OsStr> for OsString {
        fn eq(&self, other: &OsStr) -> bool {
            self.as_os_str() == other
        }
    }
    impl crate::cmp::PartialEq<&OsStr> for OsString {
        fn eq(&self, other: &&OsStr) -> bool {
            self.as_os_str() == *other
        }
    }
    impl crate::cmp::PartialEq<OsString> for OsStr {
        fn eq(&self, other: &OsString) -> bool {
            self == other.as_os_str()
        }
    }
    impl crate::cmp::PartialEq<OsString> for &OsStr {
        fn eq(&self, other: &OsString) -> bool {
            *self == other.as_os_str()
        }
    }
    impl crate::cmp::PartialEq<str> for OsString {
        fn eq(&self, other: &str) -> bool {
            self.inner.as_str() == other
        }
    }
    impl crate::cmp::PartialEq<&str> for OsString {
        fn eq(&self, other: &&str) -> bool {
            self.inner.as_str() == *other
        }
    }
    impl crate::cmp::PartialEq<str> for &OsString {
        fn eq(&self, other: &str) -> bool {
            self.inner.as_str() == other
        }
    }
    impl crate::cmp::PartialEq<&str> for &OsString {
        fn eq(&self, other: &&str) -> bool {
            self.inner.as_str() == *other
        }
    }
    impl crate::cmp::PartialEq<OsStr> for str {
        fn eq(&self, other: &OsStr) -> bool {
            other == self
        }
    }
    impl crate::cmp::PartialEq<&OsStr> for str {
        fn eq(&self, other: &&OsStr) -> bool {
            *other == self
        }
    }
    impl crate::cmp::PartialEq<OsStr> for &str {
        fn eq(&self, other: &OsStr) -> bool {
            other == *self
        }
    }
    impl crate::cmp::PartialEq<&OsStr> for &str {
        fn eq(&self, other: &&OsStr) -> bool {
            *other == *self
        }
    }
    impl crate::cmp::PartialEq<OsString> for str {
        fn eq(&self, other: &OsString) -> bool {
            other.inner.as_str() == self
        }
    }
    impl crate::cmp::PartialEq<OsString> for &str {
        fn eq(&self, other: &OsString) -> bool {
            other.inner.as_str() == *self
        }
    }
    impl crate::cmp::PartialEq<OsStr> for crate::string::String {
        fn eq(&self, other: &OsStr) -> bool {
            other == self.as_str()
        }
    }
    impl crate::cmp::PartialEq<&OsStr> for crate::string::String {
        fn eq(&self, other: &&OsStr) -> bool {
            *other == self.as_str()
        }
    }
    impl crate::cmp::PartialEq<OsString> for crate::string::String {
        fn eq(&self, other: &OsString) -> bool {
            self.as_str() == other.inner.as_str()
        }
    }
    impl crate::hash::Hash for OsString {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            crate::hash::Hash::hash(self.as_os_str(), state);
        }
    }
    impl crate::default::Default for &OsStr {
        fn default() -> &'static OsStr { OsStr::new("") }
    }
    impl crate::default::Default for crate::borrow::Cow<OsStr> {
        fn default() -> crate::borrow::Cow<OsStr> { crate::borrow::Cow::Borrowed(OsStr::new("")) }
    }
    impl crate::convert::From<crate::string::String> for OsString {
        fn from(s: crate::string::String) -> OsString { OsString { inner: s } }
    }
    impl crate::convert::From<&crate::string::String> for OsString {
        fn from(s: &crate::string::String) -> OsString { OsString { inner: s.clone() } }
    }
    impl crate::convert::From<&str> for OsString {
        fn from(s: &str) -> OsString { OsString { inner: crate::string::String::from(s) } }
    }
    impl crate::convert::From<&OsStr> for OsString {
        fn from(s: &OsStr) -> OsString { s.to_os_string() }
    }
    impl crate::convert::From<&OsString> for OsString {
        fn from(s: &OsString) -> OsString { s.clone() }
    }
    impl crate::convert::From<crate::borrow::Cow<OsStr>> for OsString {
        fn from(s: crate::borrow::Cow<OsStr>) -> OsString {
            match s {
                crate::borrow::Cow::Borrowed(b) => b.to_os_string(),
                crate::borrow::Cow::Owned(o) => o,
            }
        }
    }
    impl crate::convert::From<crate::boxed::Box<OsStr>> for OsString {
        fn from(s: crate::boxed::Box<OsStr>) -> OsString { (*s).to_os_string() }
    }
    impl crate::convert::From<&OsStr> for crate::boxed::Box<OsStr> {
        fn from(s: &OsStr) -> crate::boxed::Box<OsStr> {
            let bs = s.as_encoded_bytes();
            let len = bs.len();
            let raw = unsafe { crate::alloc::malloc(if len == 0 { 1 } else { len }) };
            unsafe {
                if len > 0 {
                    crate::alloc::memcpy(raw, bs.as_ptr(), len);
                }
                let fat = crate::ptr::slice_from_raw_parts_mut(raw, len);
                crate::boxed::Box { __ptr: crate::mem::transmute::<*mut [u8], *mut OsStr>(fat) }
            }
        }
    }
    impl crate::convert::From<OsString> for crate::boxed::Box<OsStr> {
        fn from(s: OsString) -> crate::boxed::Box<OsStr> {
            <crate::boxed::Box<OsStr> as crate::convert::From<&OsStr>>::from(s.as_os_str())
        }
    }
    impl crate::convert::From<crate::borrow::Cow<OsStr>> for crate::boxed::Box<OsStr> {
        fn from(s: crate::borrow::Cow<OsStr>) -> crate::boxed::Box<OsStr> {
            match s {
                crate::borrow::Cow::Borrowed(b) => <crate::boxed::Box<OsStr> as crate::convert::From<&OsStr>>::from(b),
                crate::borrow::Cow::Owned(o) => <crate::boxed::Box<OsStr> as crate::convert::From<OsString>>::from(o),
            }
        }
    }
    impl crate::convert::From<&str> for crate::boxed::Box<OsStr> {
        fn from(s: &str) -> crate::boxed::Box<OsStr> {
            <crate::boxed::Box<OsStr> as crate::convert::From<&OsStr>>::from(OsStr::new(s))
        }
    }
    impl crate::convert::From<crate::string::String> for crate::boxed::Box<OsStr> {
        fn from(s: crate::string::String) -> crate::boxed::Box<OsStr> {
            <crate::boxed::Box<OsStr> as crate::convert::From<&OsStr>>::from(OsStr::new(s.as_str()))
        }
    }
    impl crate::default::Default for crate::boxed::Box<OsStr> {
        fn default() -> crate::boxed::Box<OsStr> {
            <crate::boxed::Box<OsStr> as crate::convert::From<&OsStr>>::from(OsStr::new(""))
        }
    }
    impl crate::clone::Clone for crate::boxed::Box<OsStr> {
        fn clone(&self) -> crate::boxed::Box<OsStr> {
            <crate::boxed::Box<OsStr> as crate::convert::From<&OsStr>>::from(&**self)
        }
    }
    impl crate::convert::From<&OsStr> for crate::sync::Arc<OsStr> {
        fn from(s: &OsStr) -> crate::sync::Arc<OsStr> {
            let bs = s.as_encoded_bytes();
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
                crate::sync::Arc { __arc_ptr: crate::mem::transmute::<*const [u8], *mut crate::sync::ArcInner<OsStr>>(fat) }
            }
        }
    }
    impl crate::convert::From<OsString> for crate::sync::Arc<OsStr> {
        fn from(s: OsString) -> crate::sync::Arc<OsStr> {
            <crate::sync::Arc<OsStr> as crate::convert::From<&OsStr>>::from(s.as_os_str())
        }
    }
    impl crate::convert::From<crate::boxed::Box<OsStr>> for crate::sync::Arc<OsStr> {
        fn from(s: crate::boxed::Box<OsStr>) -> crate::sync::Arc<OsStr> {
            <crate::sync::Arc<OsStr> as crate::convert::From<&OsStr>>::from(&*s)
        }
    }
    impl crate::convert::From<&OsStr> for crate::rc::Rc<OsStr> {
        fn from(s: &OsStr) -> crate::rc::Rc<OsStr> {
            let bs = s.as_encoded_bytes();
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
                crate::rc::Rc { __rc_ptr: crate::mem::transmute::<*const [u8], *mut crate::rc::RcInner<OsStr>>(fat) }
            }
        }
    }
    impl crate::convert::From<OsString> for crate::rc::Rc<OsStr> {
        fn from(s: OsString) -> crate::rc::Rc<OsStr> {
            <crate::rc::Rc<OsStr> as crate::convert::From<&OsStr>>::from(s.as_os_str())
        }
    }
    impl crate::convert::From<crate::boxed::Box<OsStr>> for crate::rc::Rc<OsStr> {
        fn from(s: crate::boxed::Box<OsStr>) -> crate::rc::Rc<OsStr> {
            <crate::rc::Rc<OsStr> as crate::convert::From<&OsStr>>::from(&*s)
        }
    }
    impl crate::convert::From<crate::sync::Arc<OsStr>> for OsString {
        fn from(s: crate::sync::Arc<OsStr>) -> OsString { (*s).to_os_string() }
    }
    impl crate::convert::From<&crate::sync::Arc<OsStr>> for OsString {
        fn from(s: &crate::sync::Arc<OsStr>) -> OsString { (**s).to_os_string() }
    }
    impl crate::convert::From<crate::boxed::Box<str>> for OsString {
        fn from(s: crate::boxed::Box<str>) -> OsString { OsString::from(&*s) }
    }
    impl crate::convert::From<crate::borrow::Cow<str>> for OsString {
        fn from(s: crate::borrow::Cow<str>) -> OsString {
            match s {
                crate::borrow::Cow::Borrowed(b) => OsString::from(b),
                crate::borrow::Cow::Owned(o) => OsString::from(o),
            }
        }
    }
    impl<T: crate::convert::AsRef<OsStr> + ?Sized> crate::convert::From<&T> for OsString {
        fn from(s: &T) -> OsString {
            <T as crate::convert::AsRef<OsStr>>::as_ref(s).to_os_string()
        }
    }
    impl crate::fmt::Debug for OsString {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(&self.inner, f)
        }
    }
}

pub mod os {
    pub mod raw {
        pub use crate::ffi::*;
    }

    pub mod fd {
        extern "C" {
            fn close(fd: i32) -> i32;
            fn dup(fd: i32) -> i32;
        }

        pub type RawFd = i32;

        #[derive(Copy, Clone)]
        #[repr(transparent)]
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
                let n = unsafe { dup(self.fd) };
                if n < 0 {
                    crate::result::Result::Err(crate::io::Error::last_os_error())
                } else {
                    crate::result::Result::Ok(OwnedFd { fd: n })
                }
            }
        }

        impl<'fd> crate::fmt::Debug for BorrowedFd<'fd> {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                write!(f, "BorrowedFd({})", self.fd)
            }
        }

        #[repr(transparent)]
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
                write!(f, "OwnedFd({})", self.fd)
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
        impl crate::convert::From<OwnedFd> for crate::fs::File {
            fn from(fd: OwnedFd) -> crate::fs::File {
                unsafe { <crate::fs::File as FromRawFd>::from_raw_fd(fd.into_raw_fd()) }
            }
        }
        impl crate::convert::From<crate::fs::File> for OwnedFd {
            fn from(f: crate::fs::File) -> OwnedFd {
                unsafe { OwnedFd::from_raw_fd(<crate::fs::File as IntoRawFd>::into_raw_fd(f)) }
            }
        }
    }

    pub mod unix {
        pub mod io {
            pub use crate::os::fd::*;
        }

        pub mod fs {
            extern "C" {
                #[link_name = "symlink"]
                fn c_symlink(target: *const crate::ffi::c_char, linkpath: *const crate::ffi::c_char) -> i32;
                #[link_name = "chown"]
                fn c_chown(path: *const crate::ffi::c_char, owner: u32, group: u32) -> i32;
                #[link_name = "lchown"]
                fn c_lchown(path: *const crate::ffi::c_char, owner: u32, group: u32) -> i32;
                #[link_name = "chroot"]
                fn c_chroot(path: *const crate::ffi::c_char) -> i32;
            }

            pub fn symlink<P: crate::convert::AsRef<crate::path::Path>, Q: crate::convert::AsRef<crate::path::Path>>(
                original: P,
                link: Q,
            ) -> crate::io::Result<()> {
                let Ok(c_orig) = crate::ffi::CString::new(<P as crate::convert::AsRef<crate::path::Path>>::as_ref(&original).as_str().as_bytes()) else {
                    return crate::result::Result::Err(crate::io::Error::from(crate::io::ErrorKind::InvalidInput));
                };
                let Ok(c_link) = crate::ffi::CString::new(<Q as crate::convert::AsRef<crate::path::Path>>::as_ref(&link).as_str().as_bytes()) else {
                    return crate::result::Result::Err(crate::io::Error::from(crate::io::ErrorKind::InvalidInput));
                };
                if unsafe { c_symlink(c_orig.as_ptr(), c_link.as_ptr()) } == 0 {
                    crate::result::Result::Ok(())
                } else {
                    crate::result::Result::Err(crate::io::Error::last_os_error())
                }
            }

            pub fn chown<P: crate::convert::AsRef<crate::path::Path>>(
                path: P,
                uid: crate::option::Option<u32>,
                gid: crate::option::Option<u32>,
            ) -> crate::io::Result<()> {
                let Ok(c_path) = crate::ffi::CString::new(<P as crate::convert::AsRef<crate::path::Path>>::as_ref(&path).as_str().as_bytes()) else {
                    return crate::result::Result::Err(crate::io::Error::from(crate::io::ErrorKind::InvalidInput));
                };
                let u = uid.unwrap_or(u32::MAX);
                let g = gid.unwrap_or(u32::MAX);
                if unsafe { c_chown(c_path.as_ptr(), u, g) } == 0 {
                    crate::result::Result::Ok(())
                } else {
                    crate::result::Result::Err(crate::io::Error::last_os_error())
                }
            }

            pub fn lchown<P: crate::convert::AsRef<crate::path::Path>>(
                path: P,
                uid: crate::option::Option<u32>,
                gid: crate::option::Option<u32>,
            ) -> crate::io::Result<()> {
                let Ok(c_path) = crate::ffi::CString::new(<P as crate::convert::AsRef<crate::path::Path>>::as_ref(&path).as_str().as_bytes()) else {
                    return crate::result::Result::Err(crate::io::Error::from(crate::io::ErrorKind::InvalidInput));
                };
                let u = uid.unwrap_or(u32::MAX);
                let g = gid.unwrap_or(u32::MAX);
                if unsafe { c_lchown(c_path.as_ptr(), u, g) } == 0 {
                    crate::result::Result::Ok(())
                } else {
                    crate::result::Result::Err(crate::io::Error::last_os_error())
                }
            }

            pub fn chroot<P: crate::convert::AsRef<crate::path::Path>>(path: P) -> crate::io::Result<()> {
                let Ok(c_path) = crate::ffi::CString::new(<P as crate::convert::AsRef<crate::path::Path>>::as_ref(&path).as_str().as_bytes()) else {
                    return crate::result::Result::Err(crate::io::Error::from(crate::io::ErrorKind::InvalidInput));
                };
                if unsafe { c_chroot(c_path.as_ptr()) } == 0 {
                    crate::result::Result::Ok(())
                } else {
                    crate::result::Result::Err(crate::io::Error::last_os_error())
                }
            }

            pub trait FileTypeExt {
                fn is_block_device(&self) -> bool;
                fn is_char_device(&self) -> bool;
                fn is_fifo(&self) -> bool;
                fn is_socket(&self) -> bool;
            }
            impl FileTypeExt for crate::fs::FileType {
                fn is_block_device(&self) -> bool { self.is_block_device() }
                fn is_char_device(&self) -> bool { self.is_char_device() }
                fn is_fifo(&self) -> bool { self.is_fifo() }
                fn is_socket(&self) -> bool { self.is_socket() }
            }
            pub trait OpenOptionsExt {
                fn mode(&mut self, mode: u32) -> &mut Self;
                fn custom_flags(&mut self, flags: i32) -> &mut Self;
            }
            impl OpenOptionsExt for crate::fs::OpenOptions {
                fn mode(&mut self, mode: u32) -> &mut crate::fs::OpenOptions {
                    self.__set_mode(mode);
                    self
                }
                fn custom_flags(&mut self, flags: i32) -> &mut crate::fs::OpenOptions {
                    self.__set_custom_flags(flags);
                    self
                }
            }
            pub trait DirBuilderExt {
                fn mode(&mut self, mode: u32) -> &mut Self;
            }
            impl DirBuilderExt for crate::fs::DirBuilder {
                fn mode(&mut self, mode: u32) -> &mut crate::fs::DirBuilder {
                    self.__set_mode(mode);
                    self
                }
            }
            pub trait DirEntryExt {
                fn ino(&self) -> u64;
            }
            impl DirEntryExt for crate::fs::DirEntry {
                fn ino(&self) -> u64 { self.__ino() }
            }
            pub trait FileExt {
                fn read_at(&self, buf: &mut [u8], offset: u64) -> crate::io::Result<usize>;
                fn read_exact_at(&self, mut buf: &mut [u8], mut offset: u64) -> crate::io::Result<()> {
                    while !buf.is_empty() {
                        match self.read_at(buf, offset) {
                            crate::result::Result::Ok(0) => {
                                return crate::result::Result::Err(crate::io::Error::from(crate::io::ErrorKind::UnexpectedEof));
                            }
                            crate::result::Result::Ok(n) => {
                                let tmp = buf;
                                buf = &mut tmp[n..];
                                offset += n as u64;
                            }
                            crate::result::Result::Err(e) => return crate::result::Result::Err(e),
                        }
                    }
                    crate::result::Result::Ok(())
                }
                fn write_at(&self, buf: &[u8], offset: u64) -> crate::io::Result<usize>;
                fn write_all_at(&self, mut buf: &[u8], mut offset: u64) -> crate::io::Result<()> {
                    while !buf.is_empty() {
                        match self.write_at(buf, offset) {
                            crate::result::Result::Ok(0) => {
                                return crate::result::Result::Err(crate::io::Error::from(crate::io::ErrorKind::WriteZero));
                            }
                            crate::result::Result::Ok(n) => {
                                buf = &buf[n..];
                                offset += n as u64;
                            }
                            crate::result::Result::Err(e) => return crate::result::Result::Err(e),
                        }
                    }
                    crate::result::Result::Ok(())
                }
            }
            impl FileExt for crate::fs::File {
                fn read_at(&self, buf: &mut [u8], offset: u64) -> crate::io::Result<usize> {
                    self.__read_at(buf, offset)
                }
                fn write_at(&self, buf: &[u8], offset: u64) -> crate::io::Result<usize> {
                    self.__write_at(buf, offset)
                }
            }
            pub trait PermissionsExt {
                fn mode(&self) -> u32;
                fn set_mode(&mut self, mode: u32);
                fn from_mode(mode: u32) -> Self;
            }
            impl PermissionsExt for crate::fs::Permissions {
                fn mode(&self) -> u32 { self.__mode() }
                fn set_mode(&mut self, mode: u32) { self.__set_mode(mode); }
                fn from_mode(mode: u32) -> crate::fs::Permissions {
                    crate::fs::Permissions::__from_mode(mode)
                }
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
            impl MetadataExt for crate::fs::Metadata {
                fn dev(&self) -> u64 { self.__dev() }
                fn ino(&self) -> u64 { self.__ino() }
                fn mode(&self) -> u32 { self.__mode() }
                fn nlink(&self) -> u64 { self.__nlink() }
                fn uid(&self) -> u32 { 0 }
                fn gid(&self) -> u32 { 0 }
                fn rdev(&self) -> u64 { 0 }
                fn size(&self) -> u64 { self.len() }
                fn atime(&self) -> i64 { self.__atime() }
                fn atime_nsec(&self) -> i64 { self.__atime_nsec() }
                fn mtime(&self) -> i64 { self.__mtime() }
                fn mtime_nsec(&self) -> i64 { self.__mtime_nsec() }
                fn ctime(&self) -> i64 { self.__ctime() }
                fn ctime_nsec(&self) -> i64 { self.__ctime_nsec() }
                fn blksize(&self) -> u64 { 4096 }
                fn blocks(&self) -> u64 { (self.len() + 511) / 512 }
            }
            extern "C" {
                #[link_name = "fchown"]
                fn __c_fchown(fd: i32, owner: u32, group: u32) -> i32;
                #[link_name = "chown"]
                fn __c_chown(path: *const crate::ffi::c_char, owner: u32, group: u32) -> i32;
                #[link_name = "lchown"]
                fn __c_lchown(path: *const crate::ffi::c_char, owner: u32, group: u32) -> i32;
            }
            pub fn fchown<F: crate::os::fd::AsFd>(
                fd: F,
                owner: crate::option::Option<u32>,
                group: crate::option::Option<u32>,
            ) -> crate::io::Result<()> {
                use crate::os::fd::AsRawFd;
                let raw = fd.as_fd().as_raw_fd();
                let u = match owner { crate::option::Option::Some(v) => v, crate::option::Option::None => 0xFFFF_FFFFu32 };
                let g = match group { crate::option::Option::Some(v) => v, crate::option::Option::None => 0xFFFF_FFFFu32 };
                if unsafe { __c_fchown(raw, u, g) } == 0 {
                    crate::result::Result::Ok(())
                } else {
                    crate::result::Result::Err(crate::io::Error::last_os_error())
                }
            }
            pub fn chown<P: crate::convert::AsRef<crate::path::Path>>(
                path: P,
                owner: crate::option::Option<u32>,
                group: crate::option::Option<u32>,
            ) -> crate::io::Result<()> {
                let s = <P as crate::convert::AsRef<crate::path::Path>>::as_ref(&path).as_str();
                let cs = match crate::ffi::CString::new(s.as_bytes()) {
                    crate::result::Result::Ok(c) => c,
                    crate::result::Result::Err(_) => return crate::result::Result::Err(crate::io::Error::from(crate::io::ErrorKind::InvalidInput)),
                };
                let u = match owner { crate::option::Option::Some(v) => v, crate::option::Option::None => 0xFFFF_FFFFu32 };
                let g = match group { crate::option::Option::Some(v) => v, crate::option::Option::None => 0xFFFF_FFFFu32 };
                if unsafe { __c_chown(cs.as_ptr(), u, g) } == 0 {
                    crate::result::Result::Ok(())
                } else {
                    crate::result::Result::Err(crate::io::Error::last_os_error())
                }
            }
            pub fn lchown<P: crate::convert::AsRef<crate::path::Path>>(
                path: P,
                owner: crate::option::Option<u32>,
                group: crate::option::Option<u32>,
            ) -> crate::io::Result<()> {
                let s = <P as crate::convert::AsRef<crate::path::Path>>::as_ref(&path).as_str();
                let cs = match crate::ffi::CString::new(s.as_bytes()) {
                    crate::result::Result::Ok(c) => c,
                    crate::result::Result::Err(_) => return crate::result::Result::Err(crate::io::Error::from(crate::io::ErrorKind::InvalidInput)),
                };
                let u = match owner { crate::option::Option::Some(v) => v, crate::option::Option::None => 0xFFFF_FFFFu32 };
                let g = match group { crate::option::Option::Some(v) => v, crate::option::Option::None => 0xFFFF_FFFFu32 };
                if unsafe { __c_lchown(cs.as_ptr(), u, g) } == 0 {
                    crate::result::Result::Ok(())
                } else {
                    crate::result::Result::Err(crate::io::Error::last_os_error())
                }
            }
        }

        pub mod process {
            pub fn parent_id() -> u32 {
                #[cfg(not(windows))]
                {
                    extern "C" {
                        fn getppid() -> i32;
                    }
                    unsafe { getppid() as u32 }
                }
                #[cfg(windows)]
                {
                    0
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

        pub mod net {
            extern "C" {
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

            fn build_sockaddr_un(path: &crate::path::Path) -> crate::io::Result<([u8; 106], u32)> {
                let bs = path.as_str().as_bytes();
                if bs.len() >= 104 {
                    return crate::result::Result::Err(crate::io::Error::from(crate::io::ErrorKind::InvalidInput));
                }
                let mut buf = [0u8; 106];
                #[cfg(target_os = "macos")]
                {
                    let total = (2 + bs.len() + 1) as u8;
                    buf[0] = total;
                    buf[1] = 1; // AF_UNIX
                }
                #[cfg(not(target_os = "macos"))]
                {
                    buf[0] = 1; // AF_UNIX (little-endian u16)
                    buf[1] = 0;
                }
                let mut i: usize = 0;
                while i < bs.len() {
                    buf[2 + i] = bs[i];
                    i += 1;
                }
                crate::result::Result::Ok((buf, (2 + bs.len() + 1) as u32))
            }

            fn build_sockaddr_from_addr(addr: &SocketAddr) -> crate::io::Result<([u8; 106], u32)> {
                if let crate::option::Option::Some(p) = &addr.path {
                    return build_sockaddr_un(p.as_path());
                }
                if let crate::option::Option::Some(name) = &addr.abstract_name {
                    let bs = name.as_slice();
                    if bs.len() >= 103 {
                        return crate::result::Result::Err(crate::io::Error::from(
                            crate::io::ErrorKind::InvalidInput,
                        ));
                    }
                    let mut buf = [0u8; 106];
                    #[cfg(target_os = "macos")]
                    {
                        buf[0] = (3 + bs.len()) as u8;
                        buf[1] = 1;
                    }
                    #[cfg(not(target_os = "macos"))]
                    {
                        buf[0] = 1;
                        buf[1] = 0;
                    }
                    buf[2] = 0;
                    let mut i: usize = 0;
                    while i < bs.len() {
                        buf[3 + i] = bs[i];
                        i += 1;
                    }
                    return crate::result::Result::Ok((buf, (3 + bs.len()) as u32));
                }
                crate::result::Result::Err(crate::io::Error::from(
                    crate::io::ErrorKind::InvalidInput,
                ))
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
                            crate::path::PathBuf::from(
                                <P as crate::convert::AsRef<crate::path::Path>>::as_ref(&path).as_str()
                            )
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
                pub fn peek(&self, buf: &mut [u8]) -> crate::io::Result<usize> {
                    let n = unsafe { recv(self.fd, buf.as_mut_ptr(), buf.len(), 2) };
                    if n < 0 {
                        crate::result::Result::Err(crate::io::Error::last_os_error())
                    } else {
                        crate::result::Result::Ok(n as usize)
                    }
                }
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
            pub type RawPthread = u64;
            pub trait JoinHandleExt {
                fn as_pthread_t(&self) -> RawPthread;
                fn into_pthread_t(self) -> RawPthread;
            }
            impl<T> JoinHandleExt for crate::thread::JoinHandle<T> {
                fn as_pthread_t(&self) -> RawPthread { 0 }
                fn into_pthread_t(self) -> RawPthread { 0 }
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

    pub mod linux {
        pub mod fs {
            pub trait MetadataExt {
                fn st_dev(&self) -> u64;
                fn st_ino(&self) -> u64;
                fn st_mode(&self) -> u32;
                fn st_nlink(&self) -> u64;
                fn st_uid(&self) -> u32;
                fn st_gid(&self) -> u32;
                fn st_rdev(&self) -> u64;
                fn st_size(&self) -> u64;
                fn st_atime(&self) -> i64;
                fn st_atime_nsec(&self) -> i64;
                fn st_mtime(&self) -> i64;
                fn st_mtime_nsec(&self) -> i64;
                fn st_ctime(&self) -> i64;
                fn st_ctime_nsec(&self) -> i64;
                fn st_blksize(&self) -> u64;
                fn st_blocks(&self) -> u64;
            }
            impl MetadataExt for crate::fs::Metadata {
                fn st_dev(&self) -> u64 { self.__dev() }
                fn st_ino(&self) -> u64 { self.__ino() }
                fn st_mode(&self) -> u32 { self.__mode() }
                fn st_nlink(&self) -> u64 { self.__nlink() }
                fn st_uid(&self) -> u32 { 0 }
                fn st_gid(&self) -> u32 { 0 }
                fn st_rdev(&self) -> u64 { 0 }
                fn st_size(&self) -> u64 { self.len() }
                fn st_atime(&self) -> i64 { self.__atime() }
                fn st_atime_nsec(&self) -> i64 { self.__atime_nsec() }
                fn st_mtime(&self) -> i64 { self.__mtime() }
                fn st_mtime_nsec(&self) -> i64 { self.__mtime_nsec() }
                fn st_ctime(&self) -> i64 { self.__ctime() }
                fn st_ctime_nsec(&self) -> i64 { self.__ctime_nsec() }
                fn st_blksize(&self) -> u64 { 4096 }
                fn st_blocks(&self) -> u64 { (self.len() + 511) / 512 }
            }
        }
        pub mod net {
            pub trait SocketAddrExt {
                fn from_abstract_name<N: crate::convert::AsRef<[u8]>>(
                    name: N,
                ) -> crate::io::Result<crate::os::unix::net::SocketAddr>;
                fn as_abstract_name(&self) -> crate::option::Option<&[u8]>;
            }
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
    pub mod android {
        pub mod net {
            pub use crate::os::linux::net::SocketAddrExt;
        }
    }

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

            #[cfg(windows)]
            #[link(name = "kernel32")]
            extern "system" {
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
            #[cfg(windows)]
            #[link(name = "ws2_32")]
            extern "system" {
                #[link_name = "closesocket"]
                fn __win_closesocket(s: RawSocket) -> i32;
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
                pub unsafe fn borrow_raw(handle: RawHandle) -> BorrowedHandle<'handle> {
                    BorrowedHandle {
                        handle,
                        _marker: crate::marker::PhantomData,
                    }
                }
                pub fn try_clone_to_owned(&self) -> crate::io::Result<OwnedHandle> {
                    #[cfg(windows)]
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
                    #[cfg(not(windows))]
                    {
                        crate::result::Result::Ok(OwnedHandle { handle: self.handle })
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
                    #[cfg(windows)]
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
                pub unsafe fn borrow_raw(socket: RawSocket) -> BorrowedSocket<'socket> {
                    BorrowedSocket {
                        socket,
                        _marker: crate::marker::PhantomData,
                    }
                }
                pub fn try_clone_to_owned(&self) -> crate::io::Result<OwnedSocket> {
                    crate::result::Result::Ok(OwnedSocket { socket: self.socket })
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
                    #[cfg(windows)]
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

            #[cfg(not(windows))]
            fn fd_to_handle(fd: i32) -> RawHandle {
                (fd as isize) as RawHandle
            }
            #[cfg(not(windows))]
            fn handle_to_fd(h: RawHandle) -> i32 {
                h as isize as i32
            }

            impl AsRawHandle for crate::fs::File {
                fn as_raw_handle(&self) -> RawHandle {
                    #[cfg(windows)]
                    { self.__as_raw_handle() as RawHandle }
                    #[cfg(not(windows))]
                    { fd_to_handle(<crate::fs::File as crate::os::fd::AsRawFd>::as_raw_fd(self)) }
                }
            }
            impl IntoRawHandle for crate::fs::File {
                fn into_raw_handle(self) -> RawHandle {
                    #[cfg(windows)]
                    { self.__into_raw_handle() as RawHandle }
                    #[cfg(not(windows))]
                    { fd_to_handle(<crate::fs::File as crate::os::fd::IntoRawFd>::into_raw_fd(self)) }
                }
            }
            impl FromRawHandle for crate::fs::File {
                unsafe fn from_raw_handle(handle: RawHandle) -> crate::fs::File {
                    #[cfg(windows)]
                    { unsafe { crate::fs::File::__from_raw_handle(handle as *mut u8) } }
                    #[cfg(not(windows))]
                    {
                        unsafe {
                            <crate::fs::File as crate::os::fd::FromRawFd>::from_raw_fd(handle_to_fd(handle))
                        }
                    }
                }
            }
            impl AsHandle for crate::fs::File {
                fn as_handle(&self) -> BorrowedHandle<'_> {
                    unsafe { BorrowedHandle::borrow_raw(self.as_raw_handle()) }
                }
            }
            impl crate::convert::From<OwnedHandle> for crate::fs::File {
                fn from(h: OwnedHandle) -> crate::fs::File {
                    unsafe { <crate::fs::File as FromRawHandle>::from_raw_handle(h.into_raw_handle()) }
                }
            }
            impl crate::convert::From<crate::fs::File> for OwnedHandle {
                fn from(f: crate::fs::File) -> OwnedHandle {
                    unsafe { OwnedHandle::from_raw_handle(f.into_raw_handle()) }
                }
            }

            impl AsRawHandle for crate::io::Stdin {
                fn as_raw_handle(&self) -> RawHandle {
                    #[cfg(windows)]
                    { unsafe { __win_get_std_handle((-10i32) as u32) } }
                    #[cfg(not(windows))]
                    { 0 as RawHandle }
                }
            }
            impl AsHandle for crate::io::Stdin {
                fn as_handle(&self) -> BorrowedHandle<'_> {
                    unsafe { BorrowedHandle::borrow_raw(self.as_raw_handle()) }
                }
            }
            impl AsRawHandle for crate::io::StdinLock {
                fn as_raw_handle(&self) -> RawHandle {
                    #[cfg(windows)]
                    { unsafe { __win_get_std_handle((-10i32) as u32) } }
                    #[cfg(not(windows))]
                    { 0 as RawHandle }
                }
            }
            impl AsHandle for crate::io::StdinLock {
                fn as_handle(&self) -> BorrowedHandle<'_> {
                    unsafe { BorrowedHandle::borrow_raw(self.as_raw_handle()) }
                }
            }
            impl AsRawHandle for crate::io::Stdout {
                fn as_raw_handle(&self) -> RawHandle {
                    #[cfg(windows)]
                    { unsafe { __win_get_std_handle((-11i32) as u32) } }
                    #[cfg(not(windows))]
                    { 1 as RawHandle }
                }
            }
            impl AsHandle for crate::io::Stdout {
                fn as_handle(&self) -> BorrowedHandle<'_> {
                    unsafe { BorrowedHandle::borrow_raw(self.as_raw_handle()) }
                }
            }
            impl AsRawHandle for crate::io::StdoutLock {
                fn as_raw_handle(&self) -> RawHandle {
                    #[cfg(windows)]
                    { unsafe { __win_get_std_handle((-11i32) as u32) } }
                    #[cfg(not(windows))]
                    { 1 as RawHandle }
                }
            }
            impl AsHandle for crate::io::StdoutLock {
                fn as_handle(&self) -> BorrowedHandle<'_> {
                    unsafe { BorrowedHandle::borrow_raw(self.as_raw_handle()) }
                }
            }
            impl AsRawHandle for crate::io::Stderr {
                fn as_raw_handle(&self) -> RawHandle {
                    #[cfg(windows)]
                    { unsafe { __win_get_std_handle((-12i32) as u32) } }
                    #[cfg(not(windows))]
                    { 2 as RawHandle }
                }
            }
            impl AsHandle for crate::io::Stderr {
                fn as_handle(&self) -> BorrowedHandle<'_> {
                    unsafe { BorrowedHandle::borrow_raw(self.as_raw_handle()) }
                }
            }
            impl AsRawHandle for crate::io::StderrLock {
                fn as_raw_handle(&self) -> RawHandle {
                    #[cfg(windows)]
                    { unsafe { __win_get_std_handle((-12i32) as u32) } }
                    #[cfg(not(windows))]
                    { 2 as RawHandle }
                }
            }
            impl AsHandle for crate::io::StderrLock {
                fn as_handle(&self) -> BorrowedHandle<'_> {
                    unsafe { BorrowedHandle::borrow_raw(self.as_raw_handle()) }
                }
            }

            impl AsRawSocket for crate::net::TcpStream {
                fn as_raw_socket(&self) -> RawSocket {
                    #[cfg(windows)]
                    { self.__as_raw_socket() }
                    #[cfg(not(windows))]
                    { <crate::net::TcpStream as crate::os::fd::AsRawFd>::as_raw_fd(self) as isize as RawSocket }
                }
            }
            impl IntoRawSocket for crate::net::TcpStream {
                fn into_raw_socket(self) -> RawSocket {
                    #[cfg(windows)]
                    { self.__into_raw_socket() }
                    #[cfg(not(windows))]
                    { <crate::net::TcpStream as crate::os::fd::IntoRawFd>::into_raw_fd(self) as isize as RawSocket }
                }
            }
            impl FromRawSocket for crate::net::TcpStream {
                unsafe fn from_raw_socket(sock: RawSocket) -> crate::net::TcpStream {
                    #[cfg(windows)]
                    { unsafe { crate::net::TcpStream::__from_raw_socket(sock) } }
                    #[cfg(not(windows))]
                    { unsafe { <crate::net::TcpStream as crate::os::fd::FromRawFd>::from_raw_fd(sock as i32) } }
                }
            }
            impl AsSocket for crate::net::TcpStream {
                fn as_socket(&self) -> BorrowedSocket<'_> {
                    unsafe { BorrowedSocket::borrow_raw(self.as_raw_socket()) }
                }
            }
            impl crate::convert::From<OwnedSocket> for crate::net::TcpStream {
                fn from(s: OwnedSocket) -> crate::net::TcpStream {
                    unsafe { <crate::net::TcpStream as FromRawSocket>::from_raw_socket(s.into_raw_socket()) }
                }
            }
            impl crate::convert::From<crate::net::TcpStream> for OwnedSocket {
                fn from(s: crate::net::TcpStream) -> OwnedSocket {
                    unsafe { OwnedSocket::from_raw_socket(s.into_raw_socket()) }
                }
            }

            impl AsRawSocket for crate::net::TcpListener {
                fn as_raw_socket(&self) -> RawSocket {
                    #[cfg(windows)]
                    { self.__as_raw_socket() }
                    #[cfg(not(windows))]
                    { <crate::net::TcpListener as crate::os::fd::AsRawFd>::as_raw_fd(self) as isize as RawSocket }
                }
            }
            impl IntoRawSocket for crate::net::TcpListener {
                fn into_raw_socket(self) -> RawSocket {
                    #[cfg(windows)]
                    { self.__into_raw_socket() }
                    #[cfg(not(windows))]
                    { <crate::net::TcpListener as crate::os::fd::IntoRawFd>::into_raw_fd(self) as isize as RawSocket }
                }
            }
            impl FromRawSocket for crate::net::TcpListener {
                unsafe fn from_raw_socket(sock: RawSocket) -> crate::net::TcpListener {
                    #[cfg(windows)]
                    { unsafe { crate::net::TcpListener::__from_raw_socket(sock) } }
                    #[cfg(not(windows))]
                    { unsafe { <crate::net::TcpListener as crate::os::fd::FromRawFd>::from_raw_fd(sock as i32) } }
                }
            }
            impl AsSocket for crate::net::TcpListener {
                fn as_socket(&self) -> BorrowedSocket<'_> {
                    unsafe { BorrowedSocket::borrow_raw(self.as_raw_socket()) }
                }
            }
            impl crate::convert::From<OwnedSocket> for crate::net::TcpListener {
                fn from(s: OwnedSocket) -> crate::net::TcpListener {
                    unsafe { <crate::net::TcpListener as FromRawSocket>::from_raw_socket(s.into_raw_socket()) }
                }
            }
            impl crate::convert::From<crate::net::TcpListener> for OwnedSocket {
                fn from(s: crate::net::TcpListener) -> OwnedSocket {
                    unsafe { OwnedSocket::from_raw_socket(s.into_raw_socket()) }
                }
            }

            impl AsRawSocket for crate::net::UdpSocket {
                fn as_raw_socket(&self) -> RawSocket {
                    #[cfg(windows)]
                    { self.__as_raw_socket() }
                    #[cfg(not(windows))]
                    { <crate::net::UdpSocket as crate::os::fd::AsRawFd>::as_raw_fd(self) as isize as RawSocket }
                }
            }
            impl IntoRawSocket for crate::net::UdpSocket {
                fn into_raw_socket(self) -> RawSocket {
                    #[cfg(windows)]
                    { self.__into_raw_socket() }
                    #[cfg(not(windows))]
                    { <crate::net::UdpSocket as crate::os::fd::IntoRawFd>::into_raw_fd(self) as isize as RawSocket }
                }
            }
            impl FromRawSocket for crate::net::UdpSocket {
                unsafe fn from_raw_socket(sock: RawSocket) -> crate::net::UdpSocket {
                    #[cfg(windows)]
                    { unsafe { crate::net::UdpSocket::__from_raw_socket(sock) } }
                    #[cfg(not(windows))]
                    { unsafe { <crate::net::UdpSocket as crate::os::fd::FromRawFd>::from_raw_fd(sock as i32) } }
                }
            }
            impl AsSocket for crate::net::UdpSocket {
                fn as_socket(&self) -> BorrowedSocket<'_> {
                    unsafe { BorrowedSocket::borrow_raw(self.as_raw_socket()) }
                }
            }
            impl crate::convert::From<OwnedSocket> for crate::net::UdpSocket {
                fn from(s: OwnedSocket) -> crate::net::UdpSocket {
                    unsafe { <crate::net::UdpSocket as FromRawSocket>::from_raw_socket(s.into_raw_socket()) }
                }
            }
            impl crate::convert::From<crate::net::UdpSocket> for OwnedSocket {
                fn from(s: crate::net::UdpSocket) -> OwnedSocket {
                    unsafe { OwnedSocket::from_raw_socket(s.into_raw_socket()) }
                }
            }
        }

        pub mod fs {
            pub trait OpenOptionsExt {
                fn access_mode(&mut self, access: u32) -> &mut Self;
                fn share_mode(&mut self, val: u32) -> &mut Self;
                fn custom_flags(&mut self, flags: u32) -> &mut Self;
                fn attributes(&mut self, val: u32) -> &mut Self;
                fn security_qos_flags(&mut self, flags: u32) -> &mut Self;
            }
            impl OpenOptionsExt for crate::fs::OpenOptions {
                fn access_mode(&mut self, access: u32) -> &mut crate::fs::OpenOptions {
                    self.__set_access_mode(access);
                    self
                }
                fn share_mode(&mut self, val: u32) -> &mut crate::fs::OpenOptions {
                    self.__set_share_mode(val);
                    self
                }
                fn custom_flags(&mut self, flags: u32) -> &mut crate::fs::OpenOptions {
                    self.__set_custom_flags(flags as i32);
                    self
                }
                fn attributes(&mut self, val: u32) -> &mut crate::fs::OpenOptions {
                    self.__set_attributes(val);
                    self
                }
                fn security_qos_flags(&mut self, flags: u32) -> &mut crate::fs::OpenOptions {
                    self.__set_security_qos_flags(flags);
                    self
                }
            }

            pub trait MetadataExt {
                fn file_attributes(&self) -> u32;
                fn creation_time(&self) -> u64;
                fn last_access_time(&self) -> u64;
                fn last_write_time(&self) -> u64;
                fn file_size(&self) -> u64;
                fn volume_serial_number(&self) -> crate::option::Option<u32>;
                fn number_of_links(&self) -> crate::option::Option<u32>;
                fn file_index(&self) -> crate::option::Option<u64>;
            }
            impl MetadataExt for crate::fs::Metadata {
                fn file_attributes(&self) -> u32 {
                    if self.is_dir() { 0x10 } else { 0x80 }
                }
                fn creation_time(&self) -> u64 { 0 }
                fn last_access_time(&self) -> u64 { 0 }
                fn last_write_time(&self) -> u64 { 0 }
                fn file_size(&self) -> u64 { self.len() }
                fn volume_serial_number(&self) -> crate::option::Option<u32> {
                    crate::option::Option::Some(self.__dev() as u32)
                }
                fn number_of_links(&self) -> crate::option::Option<u32> {
                    crate::option::Option::Some(self.__nlink() as u32)
                }
                fn file_index(&self) -> crate::option::Option<u64> {
                    crate::option::Option::Some(self.__ino())
                }
            }

            pub trait FileExt {
                fn seek_read(&self, buf: &mut [u8], offset: u64) -> crate::io::Result<usize>;
                fn seek_write(&self, buf: &[u8], offset: u64) -> crate::io::Result<usize>;
            }
            impl FileExt for crate::fs::File {
                fn seek_read(&self, buf: &mut [u8], offset: u64) -> crate::io::Result<usize> {
                    self.__read_at(buf, offset)
                }
                fn seek_write(&self, buf: &[u8], offset: u64) -> crate::io::Result<usize> {
                    self.__write_at(buf, offset)
                }
            }

            pub trait FileTypeExt {
                fn is_symlink_dir(&self) -> bool;
                fn is_symlink_file(&self) -> bool;
            }
            impl FileTypeExt for crate::fs::FileType {
                fn is_symlink_dir(&self) -> bool { self.is_symlink() && self.is_dir() }
                fn is_symlink_file(&self) -> bool { self.is_symlink() && self.is_file() }
            }

            pub fn symlink_file<
                P: crate::convert::AsRef<crate::path::Path>,
                Q: crate::convert::AsRef<crate::path::Path>,
            >(
                _original: P,
                _link: Q,
            ) -> crate::io::Result<()> {
                crate::result::Result::Err(crate::io::Error::from(crate::io::ErrorKind::Unsupported))
            }
            pub fn symlink_dir<
                P: crate::convert::AsRef<crate::path::Path>,
                Q: crate::convert::AsRef<crate::path::Path>,
            >(
                _original: P,
                _link: Q,
            ) -> crate::io::Result<()> {
                crate::result::Result::Err(crate::io::Error::from(crate::io::ErrorKind::Unsupported))
            }
        }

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
        pub fn contains<U: crate::cmp::PartialOrd<Idx>>(&self, item: &U) -> bool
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
        pub fn contains<U: crate::cmp::PartialOrd<Idx>>(&self, item: &U) -> bool
        where
            Idx: crate::cmp::PartialOrd<U>,
        {
            self.start <= *item && *item < self.end
        }
        pub fn is_empty(&self) -> bool {
            !(self.start < self.end)
        }
    }
    impl<Idx: crate::cmp::PartialOrd> RangeInclusive<Idx> {
        pub fn contains<U: crate::cmp::PartialOrd<Idx>>(&self, item: &U) -> bool
        where
            Idx: crate::cmp::PartialOrd<U>,
        {
            self.start <= *item && *item <= self.last
        }
        pub fn is_empty(&self) -> bool {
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

