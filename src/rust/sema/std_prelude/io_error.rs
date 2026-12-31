/// The errors of `io`.
pub mod __io_error {
    use crate::fmt;
    use crate::option::Option;
    use crate::result::Result as CoreResult;
    use crate::string::String;
    use crate::vec::Vec;

    #[cfg(windows)]
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLastError() -> u32;
    }

    macro_rules! __error_kinds {
        ($($kind:ident => $text:literal,)*) => {
            #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
            #[non_exhaustive]
            pub enum ErrorKind { $($kind,)* }
            impl fmt::Display for ErrorKind {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.write_str(match self { $(ErrorKind::$kind => $text,)* })
                }
            }
        };
    }
    __error_kinds! {
        NotFound => "entity not found",
        PermissionDenied => "permission denied",
        ConnectionRefused => "connection refused",
        ConnectionReset => "connection reset",
        HostUnreachable => "host unreachable",
        NetworkUnreachable => "network unreachable",
        ConnectionAborted => "connection aborted",
        NotConnected => "not connected",
        AddrInUse => "address in use",
        AddrNotAvailable => "address not available",
        NetworkDown => "network down",
        BrokenPipe => "broken pipe",
        AlreadyExists => "entity already exists",
        WouldBlock => "operation would block",
        NotADirectory => "not a directory",
        IsADirectory => "is a directory",
        DirectoryNotEmpty => "directory not empty",
        ReadOnlyFilesystem => "read-only filesystem or storage medium",
        FilesystemLoop => "filesystem loop or indirection limit (e.g. symlink loop)",
        StaleNetworkFileHandle => "stale network file handle",
        InvalidInput => "invalid input parameter",
        InvalidData => "invalid data",
        TimedOut => "timed out",
        WriteZero => "write zero",
        StorageFull => "no storage space",
        NotSeekable => "seek on unseekable file",
        QuotaExceeded => "quota exceeded",
        FileTooLarge => "file too large",
        ResourceBusy => "resource busy",
        ExecutableFileBusy => "executable file busy",
        Deadlock => "deadlock",
        CrossesDevices => "cross-device link or rename",
        TooManyLinks => "too many links",
        InvalidFilename => "invalid filename",
        ArgumentListTooLong => "argument list too long",
        Interrupted => "operation interrupted",
        Unsupported => "unsupported",
        UnexpectedEof => "unexpected end of file",
        OutOfMemory => "out of memory",
        InProgress => "in progress",
        TooManyOpenFiles => "too many open files",
        InputOutputError => "input/output error",
        Other => "other error",
        Uncategorized => "uncategorized error",
    }

    #[cfg(has_descriptors)]
    fn __os_error_kind(code: i32) -> ErrorKind {
        use ErrorKind::*;
        match code {
            1 | 13 => PermissionDenied,
            2 => NotFound,
            4 => Interrupted,
            5 => InputOutputError,
            7 => ArgumentListTooLong,
            12 => OutOfMemory,
            16 => ResourceBusy,
            17 => AlreadyExists,
            18 => CrossesDevices,
            20 => NotADirectory,
            21 => IsADirectory,
            22 => InvalidInput,
            23 | 24 => TooManyOpenFiles,
            26 => ExecutableFileBusy,
            27 => FileTooLarge,
            28 => StorageFull,
            29 => NotSeekable,
            30 => ReadOnlyFilesystem,
            31 => TooManyLinks,
            32 => BrokenPipe,
            _ => __target_error_kind(code),
        }
    }
    #[cfg(target_os = "macos")]
    fn __target_error_kind(code: i32) -> ErrorKind {
        use ErrorKind::*;
        match code {
            11 => Deadlock,
            35 => WouldBlock,
            36 => InProgress,
            45 | 78 | 102 => Unsupported,
            48 => AddrInUse,
            49 => AddrNotAvailable,
            50 => NetworkDown,
            51 => NetworkUnreachable,
            53 => ConnectionAborted,
            54 => ConnectionReset,
            57 => NotConnected,
            60 => TimedOut,
            61 => ConnectionRefused,
            62 => FilesystemLoop,
            63 => InvalidFilename,
            65 => HostUnreachable,
            66 => DirectoryNotEmpty,
            69 => QuotaExceeded,
            70 => StaleNetworkFileHandle,
            _ => Uncategorized,
        }
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    fn __target_error_kind(code: i32) -> ErrorKind {
        use ErrorKind::*;
        match code {
            11 => WouldBlock,
            35 => Deadlock,
            36 => InvalidFilename,
            38 | 95 => Unsupported,
            39 => DirectoryNotEmpty,
            40 => FilesystemLoop,
            98 => AddrInUse,
            99 => AddrNotAvailable,
            100 => NetworkDown,
            101 => NetworkUnreachable,
            103 => ConnectionAborted,
            104 => ConnectionReset,
            107 => NotConnected,
            110 => TimedOut,
            111 => ConnectionRefused,
            113 => HostUnreachable,
            115 => InProgress,
            116 => StaleNetworkFileHandle,
            122 => QuotaExceeded,
            _ => Uncategorized,
        }
    }
    #[cfg(windows)]
    fn __os_error_kind(code: i32) -> ErrorKind {
        use ErrorKind::*;
        match code {
            2 | 3 | 15 | 53 | 67 => NotFound,
            4 | 10024 => TooManyOpenFiles,
            5 | 10013 => PermissionDenied,
            8 | 14 => OutOfMemory,
            17 => CrossesDevices,
            19 => ReadOnlyFilesystem,
            39 | 112 => StorageFull,
            80 | 183 => AlreadyExists,
            87 | 131 | 10022 => InvalidInput,
            109 | 232 | 10058 => BrokenPipe,
            120 => Unsupported,
            121 | 258 | 594 | 995 | 1053 | 1121 | 1460 | 5910 | 7012 | 7040 | 8014 | 8226 | 9705
            | 10060 | 13805 | 15402 | 15403 => TimedOut,
            123 | 161 | 206 => InvalidFilename,
            132 => NotSeekable,
            145 => DirectoryNotEmpty,
            170 => ResourceBusy,
            223 => FileTooLarge,
            267 => NotADirectory,
            336 => IsADirectory,
            1117 => InputOutputError,
            1131 => Deadlock,
            1142 => TooManyLinks,
            1231 | 10051 => NetworkUnreachable,
            1232 | 10065 => HostUnreachable,
            1295 | 10069 => QuotaExceeded,
            1921 => FilesystemLoop,
            10035 => WouldBlock,
            10048 => AddrInUse,
            10049 => AddrNotAvailable,
            10050 => NetworkDown,
            10053 => ConnectionAborted,
            10054 => ConnectionReset,
            10057 => NotConnected,
            10061 => ConnectionRefused,
            _ => Uncategorized,
        }
    }

    /// The system's text for an error number.
    #[cfg(has_descriptors)]
    fn __os_error_text(code: i32) -> String {
        #[link(name = "c")]
        unsafe extern "C" {
            // glibc keeps the name `strerror_r` for a function that returns the text.
            #[cfg_attr(all(target_os = "linux", target_env = "gnu"), link_name = "__xpg_strerror_r")]
            fn strerror_r(code: i32, buf: *mut crate::ffi::c_char, size: usize) -> i32;
        }
        let mut buf = [0u8; 128];
        unsafe { strerror_r(code, buf.as_mut_ptr().cast(), buf.len()) };
        let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        String::from_utf8_lossy(&buf[..end]).into_owned()
    }
    #[cfg(windows)]
    fn __os_error_text(code: i32) -> String {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn FormatMessageW(
                flags: u32, source: *const u8, message: u32, language: u32, buf: *mut u16, size: u32,
                args: *const u8,
            ) -> u32;
            fn GetModuleHandleW(name: *const u16) -> *const u8;
        }
        const FROM_SYSTEM_IGNORE_INSERTS: u32 = 0x1200;
        const FROM_HMODULE: u32 = 0x800;
        const FACILITY_NT_BIT: u32 = 0x1000_0000;
        let (mut flags, mut message, mut module) = (FROM_SYSTEM_IGNORE_INSERTS, code as u32, crate::ptr::null());
        if message & FACILITY_NT_BIT != 0 {
            // The texts of NT status codes are in ntdll.
            let name: Vec<u16> = "NTDLL.DLL\0".encode_utf16().collect();
            module = unsafe { GetModuleHandleW(name.as_ptr()) };
            if !module.is_null() {
                flags |= FROM_HMODULE;
                message ^= FACILITY_NT_BIT;
            }
        }
        let mut buf = [0u16; 2048];
        let n = unsafe {
            FormatMessageW(flags, module, message, 0, buf.as_mut_ptr(), buf.len() as u32, crate::ptr::null())
        };
        if n == 0 {
            let error = Error::last_os_error().raw_os_error().unwrap_or(0);
            return format!("OS Error {code} (FormatMessageW() returned error {error})");
        }
        String::from_utf16_lossy(&buf[..n as usize]).trim_end().to_string()
    }

    /// The place of the calling thread's error number.
    #[cfg(has_descriptors)]
    pub(crate) unsafe fn __errno() -> *mut i32 {
        unsafe extern "C" {
            #[cfg_attr(target_os = "macos", link_name = "__error")]
            fn __errno_location() -> *mut i32;
        }
        unsafe { __errno_location() }
    }
    /// The value of a system call, which returns -1 and sets the error number if it fails.
    #[cfg(has_descriptors)]
    pub(crate) fn __cvt<T: PartialEq + From<i8>>(value: T) -> Result<T> {
        if value == T::from(-1) { Err(Error::last_os_error()) } else { Ok(value) }
    }
    /// The value of a system call that is repeated while signals interrupt it.
    #[cfg(has_descriptors)]
    pub(crate) fn __cvt_r<T: PartialEq + From<i8>, F: FnMut() -> T>(mut call: F) -> Result<T> {
        loop {
            match __cvt(call()) {
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                result => return result,
            }
        }
    }
    /// The result of a Win32 call, which returns zero and sets the last error if it fails.
    #[cfg(windows)]
    pub(crate) fn __win_cvt(succeeded: i32) -> Result<()> {
        if succeeded == 0 { Err(Error::last_os_error()) } else { Ok(()) }
    }

    pub struct Error {
        repr: Repr,
    }
    enum Repr {
        Os(i32),
        Simple(ErrorKind),
        Message(ErrorKind, &'static str),
        Custom(Box<Custom>),
    }
    #[derive(Debug)]
    struct Custom {
        kind: ErrorKind,
        error: Box<dyn crate::error::Error + Send + Sync>,
    }

    impl Error {
        pub(crate) const INVALID_UTF8: Error =
            Error::__const(ErrorKind::InvalidData, "stream did not contain valid UTF-8");
        pub(crate) const READ_EXACT_EOF: Error =
            Error::__const(ErrorKind::UnexpectedEof, "failed to fill whole buffer");
        pub(crate) const WRITE_ALL_EOF: Error =
            Error::__const(ErrorKind::WriteZero, "failed to write whole buffer");

        /// The system cannot do it.
        pub(crate) const __UNSUPPORTED: Error =
            Error::__const(ErrorKind::Unsupported, "operation not supported on this platform");

        /// An error with a fixed text, which needs no allocation.
        pub(crate) const fn __const(kind: ErrorKind, message: &'static str) -> Error {
            Error { repr: Repr::Message(kind, message) }
        }
        pub fn new<E: Into<Box<dyn crate::error::Error + Send + Sync>>>(kind: ErrorKind, error: E) -> Error {
            Error { repr: Repr::Custom(Box::new(Custom { kind, error: error.into() })) }
        }
        pub fn other<E: Into<Box<dyn crate::error::Error + Send + Sync>>>(error: E) -> Error {
            Error::new(ErrorKind::Other, error)
        }
        pub fn from_raw_os_error(code: i32) -> Error { Error { repr: Repr::Os(code) } }
        pub fn last_os_error() -> Error {
            #[cfg(has_descriptors)]
            let code = unsafe { *__errno() };
            #[cfg(windows)]
            let code = unsafe { GetLastError() } as i32;
            Error::from_raw_os_error(code)
        }
        pub fn raw_os_error(&self) -> Option<i32> {
            match self.repr {
                Repr::Os(code) => Some(code),
                _ => None,
            }
        }
        pub fn kind(&self) -> ErrorKind {
            match &self.repr {
                Repr::Os(code) => __os_error_kind(*code),
                Repr::Simple(kind) | Repr::Message(kind, _) => *kind,
                Repr::Custom(custom) => custom.kind,
            }
        }
        pub fn get_ref(&self) -> Option<&(dyn crate::error::Error + Send + Sync + 'static)> {
            match &self.repr {
                Repr::Custom(custom) => Some(&*custom.error),
                _ => None,
            }
        }
        pub fn get_mut(&mut self) -> Option<&mut (dyn crate::error::Error + Send + Sync + 'static)> {
            match &mut self.repr {
                Repr::Custom(custom) => Some(&mut *custom.error),
                _ => None,
            }
        }
        pub fn into_inner(self) -> Option<Box<dyn crate::error::Error + Send + Sync>> {
            match self.repr {
                Repr::Custom(custom) => Some(custom.error),
                _ => None,
            }
        }
        pub fn downcast<E>(self) -> CoreResult<E, Error>
        where
            E: crate::error::Error + Send + Sync + 'static,
        {
            match self.repr {
                Repr::Custom(custom) if custom.error.is::<E>() => match custom.error.downcast::<E>() {
                    Ok(error) => Ok(*error),
                    Err(_) => unreachable!(),
                },
                repr => Err(Error { repr }),
            }
        }
    }
    impl fmt::Debug for Error {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match &self.repr {
                Repr::Os(code) => f
                    .debug_struct("Os")
                    .field("code", code)
                    .field("kind", &self.kind())
                    .field("message", &__os_error_text(*code))
                    .finish(),
                Repr::Simple(kind) => f.debug_tuple("Kind").field(kind).finish(),
                Repr::Message(kind, message) => {
                    f.debug_struct("Error").field("kind", kind).field("message", message).finish()
                }
                Repr::Custom(custom) => fmt::Debug::fmt(custom, f),
            }
        }
    }
    impl fmt::Display for Error {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match &self.repr {
                Repr::Os(code) => write!(f, "{} (os error {code})", __os_error_text(*code)),
                Repr::Simple(kind) => fmt::Display::fmt(kind, f),
                Repr::Message(_, message) => fmt::Display::fmt(message, f),
                Repr::Custom(custom) => fmt::Display::fmt(&custom.error, f),
            }
        }
    }
    impl crate::error::Error for Error {
        fn source(&self) -> Option<&(dyn crate::error::Error + 'static)> {
            match &self.repr {
                Repr::Custom(custom) => custom.error.source(),
                _ => None,
            }
        }
    }
    impl From<ErrorKind> for Error {
        fn from(kind: ErrorKind) -> Error { Error { repr: Repr::Simple(kind) } }
    }
    impl From<crate::ffi::NulError> for Error {
        fn from(_: crate::ffi::NulError) -> Error {
            Error::__const(ErrorKind::InvalidInput, "data provided contains a nul byte")
        }
    }
    impl From<crate::collections::TryReserveError> for Error {
        fn from(_: crate::collections::TryReserveError) -> Error { ErrorKind::OutOfMemory.into() }
    }

    pub type Result<T> = CoreResult<T, Error>;
}

