pub mod env {
    use crate::ffi::{OsStr, OsString};
    use crate::fmt;
    use crate::io;
    use crate::path::{Path, PathBuf};
    use crate::vec;

    #[unsafe(no_mangle)]
    pub static mut __badc_rs_argc: i32 = 0;
    #[unsafe(no_mangle)]
    pub static mut __badc_rs_argv: *const *const u8 = crate::ptr::null();

    #[cfg(has_descriptors)]
    mod sys {
        use super::*;
        use crate::ffi::{CStr, CString, c_char, c_int};
        use crate::io::{Error, ErrorKind};
        use crate::os::__bytes::{OsStrExt, OsStringExt};
        use crate::sync::{PoisonError, RwLock};

        /// Held to change the variables, and shared to read them.
        static LOCK: RwLock<()> = RwLock::new(());

        unsafe extern "C" {
            #[cfg(target_os = "macos")]
            fn _NSGetEnviron() -> *mut *const *const c_char;
            #[cfg(target_os = "macos")]
            fn _NSGetExecutablePath(path: *mut c_char, size: *mut u32) -> c_int;
            #[cfg(target_os = "macos")]
            fn confstr(name: c_int, text: *mut c_char, size: usize) -> usize;
            #[cfg(not(target_os = "macos"))]
            static mut environ: *const *const c_char;
            fn getenv(name: *const c_char) -> *const c_char;
            fn setenv(name: *const c_char, value: *const c_char, overwrite: c_int) -> c_int;
            fn unsetenv(name: *const c_char) -> c_int;
            fn getcwd(path: *mut c_char, size: usize) -> *mut c_char;
            fn chdir(path: *const c_char) -> c_int;
        }
        #[cfg(unix)]
        unsafe extern "C" {
            fn getuid() -> u32;
            fn getpwuid_r(
                id: u32,
                user: *mut User,
                text: *mut c_char,
                size: usize,
                found: *mut *mut User,
            ) -> c_int;
        }

        /// An entry of the database of users.
        #[cfg(unix)]
        #[repr(C)]
        struct User {
            name: *const c_char,
            password: *const c_char,
            uid: u32,
            gid: u32,
            #[cfg(target_os = "macos")]
            changed: i64,
            #[cfg(target_os = "macos")]
            class: *const c_char,
            comment: *const c_char,
            home: *const c_char,
            shell: *const c_char,
            #[cfg(target_os = "macos")]
            expires: i64,
        }

        fn text(s: &OsStr) -> io::Result<CString> {
            CString::new(s.as_bytes()).map_err(|_| {
                Error::__const(ErrorKind::InvalidInput, "file name contained an unexpected NUL byte")
            })
        }
        /// # Safety
        /// `text` points to a C string.
        unsafe fn own(text: *const c_char) -> OsString {
            OsString::from_vec(unsafe { CStr::from_ptr(text) }.to_bytes().to_vec())
        }
        fn check(result: c_int) -> io::Result<()> {
            match result {
                0 => Ok(()),
                _ => Err(Error::last_os_error()),
            }
        }

        pub fn args() -> Vec<OsString> {
            let count = unsafe { __badc_rs_argc }.max(0) as usize;
            let list = unsafe { __badc_rs_argv }.cast::<*const c_char>();
            (0..count).map(|i| unsafe { own(*list.add(i)) }).collect()
        }

        pub fn var_os(key: &OsStr) -> Option<OsString> {
            let key = text(key).ok()?;
            let _shared = LOCK.read().unwrap_or_else(PoisonError::into_inner);
            let value = unsafe { getenv(key.as_ptr()) };
            (!value.is_null()).then(|| unsafe { own(value) })
        }

        pub fn vars_os() -> Vec<(OsString, OsString)> {
            let _shared = LOCK.read().unwrap_or_else(PoisonError::into_inner);
            #[cfg(target_os = "macos")]
            let mut entry = unsafe { *_NSGetEnviron() };
            #[cfg(not(target_os = "macos"))]
            let mut entry = unsafe { environ };
            let mut all = Vec::new();
            while !entry.is_null() && unsafe { !(*entry).is_null() } {
                let text = unsafe { own(*entry) }.into_vec();
                // The first byte of a name can be `=`.
                if let Some(at) = text.iter().skip(1).position(|b| *b == b'=') {
                    let (name, value) = (text[..at + 1].to_vec(), text[at + 2..].to_vec());
                    all.push((OsString::from_vec(name), OsString::from_vec(value)));
                }
                entry = unsafe { entry.add(1) };
            }
            all
        }

        pub fn set_var(key: &OsStr, value: Option<&OsStr>) -> io::Result<()> {
            let key = text(key)?;
            let value = value.map(text).transpose()?;
            let _own = LOCK.write().unwrap_or_else(PoisonError::into_inner);
            check(match &value {
                Some(value) => unsafe { setenv(key.as_ptr(), value.as_ptr(), 1) },
                None => unsafe { unsetenv(key.as_ptr()) },
            })
        }

        pub fn current_dir() -> io::Result<PathBuf> {
            const ERANGE: i32 = 34;
            let mut path = vec![0u8; 512];
            while unsafe { getcwd(path.as_mut_ptr().cast(), path.len()) }.is_null() {
                let error = Error::last_os_error();
                if error.raw_os_error() != Some(ERANGE) {
                    return Err(error);
                }
                path.resize(path.len() * 2, 0);
            }
            Ok(unsafe { own(path.as_ptr().cast()) }.into())
        }

        pub fn set_current_dir(path: &Path) -> io::Result<()> {
            let path = text(path.as_os_str())?;
            check(unsafe { chdir(path.as_ptr()) })
        }

        #[cfg(target_os = "macos")]
        pub fn current_exe() -> io::Result<PathBuf> {
            let mut size = 0;
            unsafe { _NSGetExecutablePath(crate::ptr::null_mut(), &mut size) };
            let mut path = vec![0u8; size as usize];
            check(unsafe { _NSGetExecutablePath(path.as_mut_ptr().cast(), &mut size) })?;
            Ok(unsafe { own(path.as_ptr().cast()) }.into())
        }
        #[cfg(target_os = "wasi")]
        pub fn current_exe() -> io::Result<PathBuf> {
            Err(Error::__UNSUPPORTED)
        }
        #[cfg(target_os = "linux")]
        pub fn current_exe() -> io::Result<PathBuf> {
            crate::fs::read_link("/proc/self/exe").map_err(|e| match e.kind() {
                ErrorKind::NotFound => {
                    let message = "no /proc/self/exe available. Is /proc mounted?";
                    Error::__const(ErrorKind::Uncategorized, message)
                }
                _ => e,
            })
        }

        pub fn temp_dir() -> PathBuf {
            if let Some(dir) = super::var_os("TMPDIR") {
                return dir.into();
            }
            #[cfg(target_os = "macos")]
            {
                const DARWIN_USER_TEMP_DIR: c_int = 65537;
                let mut dir = [0u8; 1024];
                let size = unsafe {
                    confstr(DARWIN_USER_TEMP_DIR, dir.as_mut_ptr().cast(), dir.len())
                };
                if size != 0 && size <= dir.len() {
                    return unsafe { own(dir.as_ptr().cast()) }.into();
                }
            }
            "/tmp".into()
        }

        /// WASI has no users.
        #[cfg(target_os = "wasi")]
        pub fn home_dir() -> Option<PathBuf> {
            None
        }
        #[cfg(unix)]
        pub fn home_dir() -> Option<PathBuf> {
            if let Some(home) = super::var_os("HOME").filter(|home| !home.is_empty()) {
                return Some(home.into());
            }
            let mut text = vec![0u8; 4096];
            let mut user = crate::mem::MaybeUninit::<User>::uninit();
            let mut found = crate::ptr::null_mut();
            let (to, size) = (text.as_mut_ptr().cast(), text.len());
            unsafe { getpwuid_r(getuid(), user.as_mut_ptr(), to, size, &mut found) };
            let home = unsafe { found.as_ref() }?.home;
            Some(unsafe { own(home) }.into())
        }

        pub const SEPARATOR: &str = ":";

        pub fn split_paths(paths: &OsStr) -> Vec<PathBuf> {
            let parts = paths.as_bytes().split(|b| *b == b':');
            parts.map(|part| PathBuf::from(OsStr::from_bytes(part))).collect()
        }

        pub fn join_paths<'a>(paths: impl Iterator<Item = &'a OsStr>) -> Option<OsString> {
            let mut joined = Vec::new();
            for (i, path) in paths.map(OsStr::as_bytes).enumerate() {
                if i > 0 {
                    joined.push(b':');
                }
                if path.contains(&b':') {
                    return None;
                }
                joined.extend_from_slice(path);
            }
            Some(OsString::from_vec(joined))
        }
    }

    #[cfg(windows)]
    mod sys {
        use super::*;
        use crate::ffi::{c_int, c_void};
        use crate::io::{Error, ErrorKind};
        use crate::os::windows::ffi::{OsStrExt, OsStringExt};

        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetLastError() -> u32;
            fn SetLastError(code: u32);
            fn GetCommandLineW() -> *const u16;
            fn GetEnvironmentVariableW(name: *const u16, value: *mut u16, size: u32) -> u32;
            fn SetEnvironmentVariableW(name: *const u16, value: *const u16) -> c_int;
            fn GetEnvironmentStringsW() -> *mut u16;
            fn FreeEnvironmentStringsW(list: *mut u16) -> c_int;
            fn GetCurrentDirectoryW(size: u32, path: *mut u16) -> u32;
            fn SetCurrentDirectoryW(path: *const u16) -> c_int;
            fn GetModuleFileNameW(module: *mut c_void, path: *mut u16, size: u32) -> u32;
            fn GetTempPathW(size: u32, path: *mut u16) -> u32;
        }
        #[link(name = "userenv")]
        unsafe extern "system" {
            fn GetUserProfileDirectoryW(token: *mut c_void, path: *mut u16, size: *mut u32) -> c_int;
        }

        const ERROR_INSUFFICIENT_BUFFER: u32 = 122;

        /// The text with a zero at the end.
        pub fn wide(text: &OsStr) -> io::Result<Vec<u16>> {
            let mut wide: Vec<u16> = text.encode_wide().collect();
            if wide.contains(&0) {
                let message = "strings passed to WinAPI cannot contain NULs";
                return Err(Error::__const(ErrorKind::InvalidInput, message));
            }
            wide.push(0);
            Ok(wide)
        }

        /// The text that `call` writes. It gets the place and its size, and returns the length
        /// of the text, or the size that it needs.
        pub fn filled(mut call: impl FnMut(*mut u16, u32) -> u32) -> io::Result<OsString> {
            let mut text = vec![0u16; 512];
            loop {
                unsafe { SetLastError(0) };
                let len = call(text.as_mut_ptr(), text.len() as u32) as usize;
                if len == 0 && unsafe { GetLastError() } != 0 {
                    return Err(Error::last_os_error());
                }
                if len < text.len() {
                    return Ok(OsString::from_wide(&text[..len]));
                }
                let more = if len == text.len() { 2 * len } else { len };
                text.resize(more, 0);
            }
        }

        fn check(result: c_int) -> io::Result<()> {
            match result {
                0 => Err(Error::last_os_error()),
                _ => Ok(()),
            }
        }

        /// The arguments in the command line, split by the rules of the C runtime.
        pub fn args() -> Vec<OsString> {
            const BLANKS: [u16; 2] = [b' ' as u16, b'\t' as u16];
            const QUOTE: u16 = b'"' as u16;
            const BACKSLASH: u16 = b'\\' as u16;
            let start = unsafe { GetCommandLineW() };
            let mut len = 0;
            while !start.is_null() && unsafe { *start.add(len) } != 0 {
                len += 1;
            }
            if len == 0 {
                return vec![current_exe().unwrap_or_default().into()];
            }
            let line = unsafe { crate::slice::from_raw_parts(start, len) };
            let mut line = line.iter().copied().peekable();
            let (mut all, mut arg, mut is_quoted) = (Vec::new(), Vec::new(), false);
            // Nothing is escaped in the name of the program.
            while let Some(unit) = line.next() {
                match unit {
                    QUOTE => is_quoted = !is_quoted,
                    _ if BLANKS.contains(&unit) && !is_quoted => break,
                    _ => arg.push(unit),
                }
            }
            all.push(OsString::from_wide(&arg));
            arg.clear();
            is_quoted = false;
            while line.next_if(|unit| BLANKS.contains(unit)).is_some() {}
            while let Some(unit) = line.next() {
                match unit {
                    _ if BLANKS.contains(&unit) && !is_quoted => {
                        all.push(OsString::from_wide(&arg));
                        arg.clear();
                        while line.next_if(|unit| BLANKS.contains(unit)).is_some() {}
                    }
                    BACKSLASH => {
                        let mut count = 1;
                        while line.next_if_eq(&BACKSLASH).is_some() {
                            count += 1;
                        }
                        // Before a quote, each pair stands for one, and an odd one escapes it.
                        if line.peek() == Some(&QUOTE) {
                            arg.extend(crate::iter::repeat_n(BACKSLASH, count / 2));
                            if count % 2 == 1 {
                                arg.extend(line.next());
                            }
                        } else {
                            arg.extend(crate::iter::repeat_n(BACKSLASH, count));
                        }
                    }
                    // Two quotes in a quoted part are one.
                    QUOTE if is_quoted => match line.peek() {
                        Some(&QUOTE) => arg.extend(line.next()),
                        Some(_) => is_quoted = false,
                        None => break,
                    },
                    QUOTE => is_quoted = true,
                    _ => arg.push(unit),
                }
            }
            if !arg.is_empty() || is_quoted {
                all.push(OsString::from_wide(&arg));
            }
            all
        }

        pub fn var_os(key: &OsStr) -> Option<OsString> {
            let key = wide(key).ok()?;
            filled(|to, size| unsafe { GetEnvironmentVariableW(key.as_ptr(), to, size) }).ok()
        }

        pub fn vars_os() -> Vec<(OsString, OsString)> {
            let mut all = Vec::new();
            let list = unsafe { GetEnvironmentStringsW() };
            let mut entry = list.cast_const();
            while !entry.is_null() && unsafe { *entry } != 0 {
                let mut len = 0;
                while unsafe { *entry.add(len) } != 0 {
                    len += 1;
                }
                let text = unsafe { crate::slice::from_raw_parts(entry, len) };
                // The names of some variables of the system begin with `=`.
                if let Some(at) = text.iter().skip(1).position(|unit| *unit == b'=' as u16) {
                    let (name, value) = (&text[..at + 1], &text[at + 2..]);
                    all.push((OsString::from_wide(name), OsString::from_wide(value)));
                }
                entry = unsafe { entry.add(len + 1) };
            }
            if !list.is_null() {
                unsafe { FreeEnvironmentStringsW(list) };
            }
            all
        }

        pub fn set_var(key: &OsStr, value: Option<&OsStr>) -> io::Result<()> {
            let key = wide(key)?;
            let value = value.map(wide).transpose()?;
            let value = value.as_ref().map_or(crate::ptr::null(), |v| v.as_ptr());
            check(unsafe { SetEnvironmentVariableW(key.as_ptr(), value) })
        }

        pub fn current_dir() -> io::Result<PathBuf> {
            filled(|to, size| unsafe { GetCurrentDirectoryW(size, to) }).map(PathBuf::from)
        }
        pub fn set_current_dir(path: &Path) -> io::Result<()> {
            let path = wide(path.as_os_str())?;
            check(unsafe { SetCurrentDirectoryW(path.as_ptr()) })
        }
        pub fn current_exe() -> io::Result<PathBuf> {
            let this = crate::ptr::null_mut();
            filled(|to, size| unsafe { GetModuleFileNameW(this, to, size) }).map(PathBuf::from)
        }
        pub fn temp_dir() -> PathBuf {
            let dir = filled(|to, size| unsafe { GetTempPathW(size, to) });
            dir.expect("cannot find the directory for temporary files").into()
        }
        pub fn home_dir() -> Option<PathBuf> {
            if let Some(home) = super::var_os("USERPROFILE").filter(|home| !home.is_empty()) {
                return Some(home.into());
            }
            const CURRENT_PROCESS: *mut c_void = -4isize as *mut c_void;
            let home = filled(|to, mut size| {
                let found = unsafe { GetUserProfileDirectoryW(CURRENT_PROCESS, to, &mut size) };
                match found {
                    0 if unsafe { GetLastError() } != ERROR_INSUFFICIENT_BUFFER => 0,
                    0 => size,
                    // The zero at the end counts.
                    _ => size - 1,
                }
            });
            home.ok().map(PathBuf::from)
        }

        pub const SEPARATOR: &str = "";

        pub fn split_paths(paths: &OsStr) -> Vec<PathBuf> {
            let (mut all, mut path, mut is_quoted) = (Vec::new(), Vec::new(), false);
            for unit in paths.encode_wide() {
                match char::from_u32(unit.into()) {
                    Some('"') => is_quoted = !is_quoted,
                    Some(';') if !is_quoted => {
                        all.push(PathBuf::from(OsString::from_wide(&path)));
                        path.clear();
                    }
                    _ => path.push(unit),
                }
            }
            all.push(PathBuf::from(OsString::from_wide(&path)));
            all
        }

        pub fn join_paths<'a>(paths: impl Iterator<Item = &'a OsStr>) -> Option<OsString> {
            let mut joined = OsString::new();
            for (i, path) in paths.enumerate() {
                if i > 0 {
                    joined.push(";");
                }
                let bytes = path.as_encoded_bytes();
                if bytes.contains(&b'"') {
                    return None;
                }
                let quote = if bytes.contains(&b';') { "\"" } else { "" };
                joined.push(quote);
                joined.push(path);
                joined.push(quote);
            }
            Some(joined)
        }
    }

    #[cfg(windows)]
    pub(crate) use sys::{filled as __filled, wide as __wide};

    #[derive(Debug, PartialEq, Eq, Clone)]
    pub enum VarError {
        NotPresent,
        NotUnicode(OsString),
    }
    impl fmt::Display for VarError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                VarError::NotPresent => write!(f, "environment variable not found"),
                VarError::NotUnicode(s) => {
                    write!(f, "environment variable was not valid unicode: {s:?}")
                }
            }
        }
    }
    impl crate::error::Error for VarError {}

    pub fn var<K: AsRef<OsStr>>(key: K) -> Result<String, VarError> {
        let value = var_os(key).ok_or(VarError::NotPresent)?;
        value.into_string().map_err(VarError::NotUnicode)
    }
    pub fn var_os<K: AsRef<OsStr>>(key: K) -> Option<OsString> {
        sys::var_os(key.as_ref())
    }

    /// # Safety
    /// No other thread reads or writes the environment without this module.
    #[rustc_deprecated_safe_2024]
    pub unsafe fn set_var<K: AsRef<OsStr>, V: AsRef<OsStr>>(key: K, value: V) {
        let (key, value) = (key.as_ref(), value.as_ref());
        sys::set_var(key, Some(value)).unwrap_or_else(|e| {
            panic!("failed to set environment variable `{key:?}` to `{value:?}`: {e}")
        })
    }
    /// # Safety
    /// No other thread reads or writes the environment without this module.
    #[rustc_deprecated_safe_2024]
    pub unsafe fn remove_var<K: AsRef<OsStr>>(key: K) {
        let key = key.as_ref();
        sys::set_var(key, None)
            .unwrap_or_else(|e| panic!("failed to remove environment variable `{key:?}`: {e}"))
    }

    pub fn current_dir() -> io::Result<PathBuf> {
        sys::current_dir()
    }
    pub fn set_current_dir<P: AsRef<Path>>(path: P) -> io::Result<()> {
        sys::set_current_dir(path.as_ref())
    }
    pub fn current_exe() -> io::Result<PathBuf> {
        sys::current_exe()
    }
    pub fn temp_dir() -> PathBuf {
        sys::temp_dir()
    }
    pub fn home_dir() -> Option<PathBuf> {
        sys::home_dir()
    }

    macro_rules! lists {
        ($($Os:ident $Text:ident $Item:ty, $TextItem:ty, $text:expr;)*) => { $(
            pub struct $Os {
                inner: vec::IntoIter<$Item>,
            }
            impl Iterator for $Os {
                type Item = $Item;
                fn next(&mut self) -> Option<$Item> {
                    self.inner.next()
                }
                fn size_hint(&self) -> (usize, Option<usize>) {
                    self.inner.size_hint()
                }
            }
            impl fmt::Debug for $Os {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.debug_struct(stringify!($Os)).field("inner", &self.inner.as_slice()).finish()
                }
            }
            impl !Send for $Os {}
            impl !Sync for $Os {}

            pub struct $Text {
                inner: $Os,
            }
            impl Iterator for $Text {
                type Item = $TextItem;
                fn next(&mut self) -> Option<$TextItem> {
                    self.inner.next().map($text)
                }
                fn size_hint(&self) -> (usize, Option<usize>) {
                    self.inner.size_hint()
                }
            }
            impl fmt::Debug for $Text {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    let inner = self.inner.inner.as_slice();
                    f.debug_struct(stringify!($Text)).field("inner", &inner).finish()
                }
            }
        )* };
    }
    lists! {
        ArgsOs Args OsString, String, |s| s.into_string().unwrap();
        VarsOs Vars (OsString, OsString), (String, String), |(name, value)| {
            (name.into_string().unwrap(), value.into_string().unwrap())
        };
    }

    impl ExactSizeIterator for ArgsOs {}
    impl ExactSizeIterator for Args {}
    impl DoubleEndedIterator for ArgsOs {
        fn next_back(&mut self) -> Option<OsString> {
            self.inner.next_back()
        }
    }
    impl DoubleEndedIterator for Args {
        fn next_back(&mut self) -> Option<String> {
            self.inner.next_back().map(|s| s.into_string().unwrap())
        }
    }

    pub fn args_os() -> ArgsOs {
        ArgsOs { inner: sys::args().into_iter() }
    }
    pub fn args() -> Args {
        Args { inner: args_os() }
    }
    pub fn vars_os() -> VarsOs {
        VarsOs { inner: sys::vars_os().into_iter() }
    }
    pub fn vars() -> Vars {
        Vars { inner: vars_os() }
    }

    pub struct SplitPaths<'a> {
        inner: vec::IntoIter<PathBuf>,
        of: crate::marker::PhantomData<&'a OsStr>,
    }
    impl Iterator for SplitPaths<'_> {
        type Item = PathBuf;
        fn next(&mut self) -> Option<PathBuf> {
            self.inner.next()
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.inner.size_hint()
        }
    }
    impl fmt::Debug for SplitPaths<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("SplitPaths").finish_non_exhaustive()
        }
    }
    pub fn split_paths<T: AsRef<OsStr> + ?Sized>(unparsed: &T) -> SplitPaths<'_> {
        let inner = sys::split_paths(unparsed.as_ref()).into_iter();
        SplitPaths { inner, of: crate::marker::PhantomData }
    }

    #[derive(Debug)]
    pub struct JoinPathsError {
        inner: of_system::JoinPathsError,
    }
    mod of_system {
        #[derive(Debug)]
        pub struct JoinPathsError;
    }
    impl fmt::Display for JoinPathsError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match cfg!(windows) {
                true => f.write_str("path segment contains `\"`"),
                false => write!(f, "path segment contains separator `{}`", sys::SEPARATOR),
            }
        }
    }
    impl crate::error::Error for JoinPathsError {}

    pub fn join_paths<I, T>(paths: I) -> Result<OsString, JoinPathsError>
    where
        I: IntoIterator<Item = T>,
        T: AsRef<OsStr>,
    {
        let paths: Vec<T> = paths.into_iter().collect();
        sys::join_paths(paths.iter().map(AsRef::as_ref)).ok_or(JoinPathsError { inner: of_system::JoinPathsError })
    }

    pub mod consts {
        macro_rules! constants {
            ($($os:literal: $family:literal $prefix:literal $dll:literal $dll_suffix:literal $exe:literal $exe_suffix:literal;)*) => { $(
                #[cfg(target_os = $os)]
                mod this {
                    pub const OS: &str = $os;
                    pub const FAMILY: &str = $family;
                    pub const DLL_PREFIX: &str = $prefix;
                    pub const DLL_EXTENSION: &str = $dll;
                    pub const DLL_SUFFIX: &str = $dll_suffix;
                    pub const EXE_EXTENSION: &str = $exe;
                    pub const EXE_SUFFIX: &str = $exe_suffix;
                }
            )* };
        }
        constants! {
            "macos": "unix" "lib" "dylib" ".dylib" "" "";
            "linux": "unix" "lib" "so" ".so" "" "";
            "windows": "windows" "" "dll" ".dll" "exe" ".exe";
        }
        #[cfg(target_os = "wasi")]
        mod this {
            pub const OS: &str = "";
            pub const FAMILY: &str = "";
            pub const DLL_PREFIX: &str = "";
            pub const DLL_EXTENSION: &str = "wasm";
            pub const DLL_SUFFIX: &str = ".wasm";
            pub const EXE_EXTENSION: &str = "wasm";
            pub const EXE_SUFFIX: &str = ".wasm";
        }
        pub use this::*;
        pub const ARCH: &str = match () {
            _ if cfg!(target_arch = "aarch64") => "aarch64",
            _ if cfg!(target_arch = "wasm32") => "wasm32",
            _ if cfg!(target_arch = "wasm64") => "wasm64",
            _ => "x86_64",
        };
    }
}
