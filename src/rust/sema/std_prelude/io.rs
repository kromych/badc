pub mod io {
    use crate::option::Option;
    use crate::result::Result as CoreResult;
    use crate::string::String;
    use crate::vec::Vec;

    #[cfg(not(windows))]
    extern "C" {
        pub fn read(fd: i32, buf: *mut u8, count: usize) -> isize;
        pub fn write(fd: i32, buf: *const u8, count: usize) -> isize;
        fn isatty(fd: i32) -> i32;
    }
    #[cfg(windows)]
    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(nStdHandle: u32) -> *mut crate::ffi::c_void;
        fn GetConsoleMode(hConsoleHandle: *mut crate::ffi::c_void, lpMode: *mut u32) -> i32;
        fn CreatePipe(
            hReadPipe: *mut *mut crate::ffi::c_void,
            hWritePipe: *mut *mut crate::ffi::c_void,
            lpPipeAttributes: *mut crate::ffi::c_void,
            nSize: u32,
        ) -> i32;
        fn GetCurrentProcess() -> *mut crate::ffi::c_void;
        fn DuplicateHandle(
            hSourceProcessHandle: *mut crate::ffi::c_void,
            hSourceHandle: *mut crate::ffi::c_void,
            hTargetProcessHandle: *mut crate::ffi::c_void,
            lpTargetHandle: *mut *mut crate::ffi::c_void,
            dwDesiredAccess: u32,
            bInheritHandle: i32,
            dwOptions: u32,
        ) -> i32;
        fn CloseHandle(hObject: *mut crate::ffi::c_void) -> i32;
        fn ReadFile(
            hFile: *mut crate::ffi::c_void,
            lpBuffer: *mut u8,
            nNumberOfBytesToRead: u32,
            lpNumberOfBytesRead: *mut u32,
            lpOverlapped: *mut crate::ffi::c_void,
        ) -> i32;
        fn WriteFile(
            hFile: *mut crate::ffi::c_void,
            lpBuffer: *const u8,
            nNumberOfBytesToWrite: u32,
            lpNumberOfBytesWritten: *mut u32,
            lpOverlapped: *mut crate::ffi::c_void,
        ) -> i32;
        fn GetLastError() -> u32;
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug, Hash)]
    pub enum ErrorKind {
        NotFound,
        PermissionDenied,
        ConnectionRefused,
        ConnectionReset,
        ConnectionAborted,
        NotConnected,
        AddrInUse,
        AddrNotAvailable,
        BrokenPipe,
        AlreadyExists,
        WouldBlock,
        InvalidInput,
        InvalidData,
        TimedOut,
        WriteZero,
        Interrupted,
        Unsupported,
        UnexpectedEof,
        OutOfMemory,
        NotADirectory,
        IsADirectory,
        DirectoryNotEmpty,
        ReadOnlyFilesystem,
        ResourceBusy,
        CrossesDevices,
        StorageFull,
        NetworkUnreachable,
        HostUnreachable,
        NetworkDown,
        NotSeekable,
        FileTooLarge,
        ExecutableFileBusy,
        Deadlock,
        TooManyLinks,
        InvalidFilename,
        ArgumentListTooLong,
        StaleNetworkFileHandle,
        QuotaExceeded,
        FilesystemLoop,
        Other,
    }
    impl crate::fmt::Display for ErrorKind {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(self, f)
        }
    }

    pub struct Error {
        kind_: ErrorKind,
        msg_: String,
        inner_: Option<crate::boxed::Box<dyn crate::error::Error>>,
        os_code_: Option<i32>,
    }

    impl Error {
        pub fn new<E: crate::convert::Into<crate::boxed::Box<dyn crate::error::Error>>>(
            kind: ErrorKind,
            error: E,
        ) -> Error {
            let boxed: crate::boxed::Box<dyn crate::error::Error> = error.into();
            let msg = format!("{}", &*boxed);
            Error {
                kind_: kind,
                msg_: msg,
                inner_: Option::Some(boxed),
                os_code_: Option::None,
            }
        }
        pub fn other<E: crate::convert::Into<crate::boxed::Box<dyn crate::error::Error>>>(
            error: E,
        ) -> Error {
            Error::new(ErrorKind::Other, error)
        }
        pub fn from_raw_os_error(code: i32) -> Error {
            #[cfg(target_os = "macos")]
            let kind = match code {
                1 | 13 => ErrorKind::PermissionDenied,
                2 => ErrorKind::NotFound,
                4 => ErrorKind::Interrupted,
                17 => ErrorKind::AlreadyExists,
                20 => ErrorKind::NotADirectory,
                21 => ErrorKind::IsADirectory,
                22 => ErrorKind::InvalidInput,
                32 => ErrorKind::BrokenPipe,
                35 => ErrorKind::WouldBlock,
                48 => ErrorKind::AddrInUse,
                49 => ErrorKind::AddrNotAvailable,
                54 => ErrorKind::ConnectionReset,
                57 => ErrorKind::NotConnected,
                60 => ErrorKind::TimedOut,
                61 => ErrorKind::ConnectionRefused,
                66 => ErrorKind::DirectoryNotEmpty,
                28 => ErrorKind::StorageFull,
                62 => ErrorKind::FilesystemLoop,
                63 => ErrorKind::InvalidFilename,
                _ => ErrorKind::Other,
            };
            #[cfg(target_os = "linux")]
            let kind = match code {
                1 | 13 => ErrorKind::PermissionDenied,
                2 => ErrorKind::NotFound,
                4 => ErrorKind::Interrupted,
                11 => ErrorKind::WouldBlock,
                17 => ErrorKind::AlreadyExists,
                20 => ErrorKind::NotADirectory,
                21 => ErrorKind::IsADirectory,
                22 => ErrorKind::InvalidInput,
                28 => ErrorKind::StorageFull,
                32 => ErrorKind::BrokenPipe,
                36 => ErrorKind::InvalidFilename,
                39 => ErrorKind::DirectoryNotEmpty,
                40 => ErrorKind::FilesystemLoop,
                98 => ErrorKind::AddrInUse,
                99 => ErrorKind::AddrNotAvailable,
                104 => ErrorKind::ConnectionReset,
                107 => ErrorKind::NotConnected,
                110 => ErrorKind::TimedOut,
                111 => ErrorKind::ConnectionRefused,
                _ => ErrorKind::Other,
            };
            #[cfg(target_os = "windows")]
            let kind = match code {
                2 | 3 => ErrorKind::NotFound,
                5 => ErrorKind::PermissionDenied,
                8 | 14 => ErrorKind::OutOfMemory,
                32 | 33 => ErrorKind::ResourceBusy,
                80 | 183 => ErrorKind::AlreadyExists,
                87 => ErrorKind::InvalidInput,
                109 | 232 => ErrorKind::BrokenPipe,
                112 => ErrorKind::StorageFull,
                123 => ErrorKind::InvalidFilename,
                145 => ErrorKind::DirectoryNotEmpty,
                267 => ErrorKind::NotADirectory,
                10035 => ErrorKind::WouldBlock,
                10048 => ErrorKind::AddrInUse,
                10049 => ErrorKind::AddrNotAvailable,
                10050 => ErrorKind::NetworkDown,
                10051 => ErrorKind::NetworkUnreachable,
                10053 => ErrorKind::ConnectionAborted,
                10054 => ErrorKind::ConnectionReset,
                10057 => ErrorKind::NotConnected,
                10060 => ErrorKind::TimedOut,
                10061 => ErrorKind::ConnectionRefused,
                10065 => ErrorKind::HostUnreachable,
                _ => ErrorKind::Other,
            };
            Error {
                kind_: kind,
                msg_: format!("os error {}", code),
                inner_: Option::None,
                os_code_: Option::Some(code),
            }
        }
        pub fn raw_os_error(&self) -> Option<i32> {
            self.os_code_
        }
        pub fn last_os_error() -> Error {
            #[cfg(target_os = "macos")]
            {
                extern "C" {
                    fn __error() -> *mut i32;
                }
                return Error::from_raw_os_error(unsafe { *__error() });
            }
            #[cfg(target_os = "linux")]
            {
                extern "C" {
                    fn __errno_location() -> *mut i32;
                }
                return Error::from_raw_os_error(unsafe { *__errno_location() });
            }
            #[cfg(target_os = "windows")]
            {
                return Error::from_raw_os_error(unsafe { GetLastError() as i32 });
            }
        }
        pub fn kind(&self) -> ErrorKind {
            self.kind_
        }
        pub fn into_inner(self) -> Option<crate::boxed::Box<dyn crate::error::Error>> {
            self.inner_
        }
        pub fn get_ref(&self) -> Option<&dyn crate::error::Error> {
            match &self.inner_ {
                Option::Some(b) => Option::Some(unsafe { &*b.__ptr }),
                Option::None => Option::None,
            }
        }
        pub fn get_mut(&mut self) -> Option<&mut dyn crate::error::Error> {
            match &mut self.inner_ {
                Option::Some(b) => Option::Some(unsafe { &mut *b.__ptr }),
                Option::None => Option::None,
            }
        }
        pub fn downcast<E: crate::error::Error + 'static>(
            self,
        ) -> CoreResult<E, Error> {
            match self.inner_ {
                Option::Some(b) => match b.downcast::<E>() {
                    CoreResult::Ok(boxed) => CoreResult::Ok(*boxed),
                    CoreResult::Err(orig) => CoreResult::Err(Error {
                        kind_: self.kind_,
                        msg_: self.msg_,
                        inner_: Option::Some(orig),
                        os_code_: self.os_code_,
                    }),
                },
                Option::None => CoreResult::Err(self),
            }
        }
    }

    impl crate::fmt::Debug for Error {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            if self.inner_.is_some() {
                let mut d = f.debug_struct("Custom");
                d.field("kind", &self.kind_);
                d.field("error", &self.msg_);
                d.finish()
            } else {
                let mut d = f.debug_tuple("Kind");
                d.field(&self.kind_);
                d.finish()
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    #[derive(Copy, Clone)]
    #[repr(C)]
    pub struct IoSlice<'a> {
        ptr: *const u8,
        len: usize,
        _marker: crate::marker::PhantomData<&'a [u8]>,
    }
    #[cfg(target_os = "windows")]
    #[derive(Copy, Clone)]
    #[repr(C)]
    pub struct IoSlice<'a> {
        len: u32,
        ptr: *const u8,
        _marker: crate::marker::PhantomData<&'a [u8]>,
    }
    impl<'a> IoSlice<'a> {
        #[cfg(not(target_os = "windows"))]
        pub fn new(buf: &'a [u8]) -> IoSlice<'a> {
            IoSlice {
                ptr: buf.as_ptr(),
                len: buf.len(),
                _marker: crate::marker::PhantomData,
            }
        }
        #[cfg(target_os = "windows")]
        pub fn new(buf: &'a [u8]) -> IoSlice<'a> {
            IoSlice {
                len: buf.len() as u32,
                ptr: buf.as_ptr(),
                _marker: crate::marker::PhantomData,
            }
        }
        #[cfg(not(target_os = "windows"))]
        pub fn advance(&mut self, n: usize) {
            self.ptr = unsafe { self.ptr.add(n) };
            self.len -= n;
        }
        #[cfg(target_os = "windows")]
        pub fn advance(&mut self, n: usize) {
            self.ptr = unsafe { self.ptr.add(n) };
            self.len -= n as u32;
        }
        pub fn as_slice(&self) -> &'a [u8] {
            unsafe { crate::slice::from_raw_parts(self.ptr, self.len as usize) }
        }
        pub fn advance_slices(bufs: &mut &mut [IoSlice<'a>], n: usize) {
            let mut remove = 0usize;
            let mut rem = n;
            while remove < bufs.len() && rem >= (bufs[remove].len as usize) {
                rem -= bufs[remove].len as usize;
                remove += 1;
            }
            if remove > 0 {
                let slice = crate::mem::take(bufs);
                *bufs = &mut slice[remove..];
            }
            if !bufs.is_empty() && rem > 0 {
                bufs[0].advance(rem);
            }
        }
    }
    impl<'a> crate::ops::Deref for IoSlice<'a> {
        type Target = [u8];
        fn deref(&self) -> &[u8] { self.as_slice() }
    }
    impl<'a> crate::convert::AsRef<[u8]> for IoSlice<'a> {
        fn as_ref(&self) -> &[u8] { self.as_slice() }
    }
    impl<'a> crate::fmt::Debug for IoSlice<'a> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(&self.as_slice(), f)
        }
    }

    #[cfg(not(target_os = "windows"))]
    #[repr(C)]
    pub struct IoSliceMut<'a> {
        ptr: *mut u8,
        len: usize,
        _marker: crate::marker::PhantomData<&'a mut [u8]>,
    }
    #[cfg(target_os = "windows")]
    #[repr(C)]
    pub struct IoSliceMut<'a> {
        len: u32,
        ptr: *mut u8,
        _marker: crate::marker::PhantomData<&'a mut [u8]>,
    }
    impl<'a> IoSliceMut<'a> {
        #[cfg(not(target_os = "windows"))]
        pub fn new(buf: &'a mut [u8]) -> IoSliceMut<'a> {
            IoSliceMut {
                ptr: buf.as_mut_ptr(),
                len: buf.len(),
                _marker: crate::marker::PhantomData,
            }
        }
        #[cfg(target_os = "windows")]
        pub fn new(buf: &'a mut [u8]) -> IoSliceMut<'a> {
            IoSliceMut {
                len: buf.len() as u32,
                ptr: buf.as_mut_ptr(),
                _marker: crate::marker::PhantomData,
            }
        }
        #[cfg(not(target_os = "windows"))]
        pub fn advance(&mut self, n: usize) {
            self.ptr = unsafe { self.ptr.add(n) };
            self.len -= n;
        }
        #[cfg(target_os = "windows")]
        pub fn advance(&mut self, n: usize) {
            self.ptr = unsafe { self.ptr.add(n) };
            self.len -= n as u32;
        }
        pub fn as_slice(&self) -> &[u8] {
            unsafe { crate::slice::from_raw_parts(self.ptr, self.len as usize) }
        }
        pub fn as_mut_slice(&mut self) -> &mut [u8] {
            unsafe { crate::slice::from_raw_parts_mut(self.ptr, self.len as usize) }
        }
        pub fn advance_slices(bufs: &mut &mut [IoSliceMut<'a>], n: usize) {
            let mut remove = 0usize;
            let mut rem = n;
            while remove < bufs.len() && rem >= (bufs[remove].len as usize) {
                rem -= bufs[remove].len as usize;
                remove += 1;
            }
            if remove > 0 {
                let slice = crate::mem::take(bufs);
                *bufs = &mut slice[remove..];
            }
            if !bufs.is_empty() && rem > 0 {
                bufs[0].advance(rem);
            }
        }
    }
    impl<'a> crate::ops::Deref for IoSliceMut<'a> {
        type Target = [u8];
        fn deref(&self) -> &[u8] { self.as_slice() }
    }
    impl<'a> crate::ops::DerefMut for IoSliceMut<'a> {
        fn deref_mut(&mut self) -> &mut [u8] { self.as_mut_slice() }
    }
    impl<'a> crate::convert::AsRef<[u8]> for IoSliceMut<'a> {
        fn as_ref(&self) -> &[u8] { self.as_slice() }
    }
    impl<'a> crate::convert::AsMut<[u8]> for IoSliceMut<'a> {
        fn as_mut(&mut self) -> &mut [u8] { self.as_mut_slice() }
    }
    impl<'a> crate::fmt::Debug for IoSliceMut<'a> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(&self.as_slice(), f)
        }
    }

    impl crate::convert::From<ErrorKind> for Error {
        fn from(kind: ErrorKind) -> Error {
            Error {
                kind_: kind,
                msg_: String::new(),
                inner_: Option::None,
                os_code_: Option::None,
            }
        }
    }
    impl crate::convert::From<crate::ffi::NulError> for Error {
        fn from(_: crate::ffi::NulError) -> Error {
            Error {
                kind_: ErrorKind::InvalidInput,
                msg_: String::from("data provided contains a nul byte"),
                inner_: Option::None,
                os_code_: Option::None,
            }
        }
    }
    impl crate::convert::From<crate::alloc::TryReserveError> for Error {
        fn from(_: crate::alloc::TryReserveError) -> Error {
            Error {
                kind_: ErrorKind::OutOfMemory,
                msg_: String::from("memory allocation failed"),
                inner_: Option::None,
                os_code_: Option::None,
            }
        }
    }
    impl crate::fmt::Display for Error {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            if self.msg_.is_empty() {
                crate::fmt::Debug::fmt(&self.kind_, f)
            } else {
                crate::fmt::Write::write_str(f, self.msg_.as_str())
            }
        }
    }
    impl crate::error::Error for Error {}

    pub type Result<T> = CoreResult<T, Error>;

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub enum SeekFrom {
        Start(u64),
        End(i64),
        Current(i64),
    }

    pub struct BorrowedBuf<'data> {
        buf: &'data mut [crate::mem::MaybeUninit<u8>],
        filled: usize,
        init: usize,
    }

    pub struct BorrowedCursor<'a> {
        buf: &'a mut BorrowedBuf<'a>,
        start: usize,
    }

    impl<'data> BorrowedBuf<'data> {
        #[inline]
        pub fn capacity(&self) -> usize {
            self.buf.len()
        }
        #[inline]
        pub fn len(&self) -> usize {
            self.filled
        }
        #[inline]
        pub fn init_len(&self) -> usize {
            self.init
        }
        #[inline]
        pub fn filled(&self) -> &[u8] {
            unsafe {
                crate::slice::from_raw_parts(self.buf.as_ptr() as *const u8, self.filled)
            }
        }
        #[inline]
        pub fn unfilled<'a>(&'a mut self) -> BorrowedCursor<'a> {
            let start = self.filled;
            BorrowedCursor {
                buf: unsafe { crate::mem::transmute::<&mut BorrowedBuf<'data>, &'a mut BorrowedBuf<'a>>(self) },
                start,
            }
        }
        #[inline]
        pub fn clear(&mut self) -> &mut Self {
            self.filled = 0;
            self
        }
    }

    impl<'data> crate::convert::From<&'data mut [crate::mem::MaybeUninit<u8>]> for BorrowedBuf<'data> {
        #[inline]
        fn from(buf: &'data mut [crate::mem::MaybeUninit<u8>]) -> BorrowedBuf<'data> {
            BorrowedBuf { buf, filled: 0, init: 0 }
        }
    }

    impl<'data> crate::convert::From<&'data mut [u8]> for BorrowedBuf<'data> {
        #[inline]
        fn from(slice: &'data mut [u8]) -> BorrowedBuf<'data> {
            let len = slice.len();
            let mu = unsafe {
                crate::slice::from_raw_parts_mut(slice.as_mut_ptr() as *mut crate::mem::MaybeUninit<u8>, len)
            };
            BorrowedBuf { buf: mu, filled: 0, init: len }
        }
    }

    impl<'a> BorrowedCursor<'a> {
        #[inline]
        pub fn reborrow<'b>(&'b mut self) -> BorrowedCursor<'b> {
            BorrowedCursor {
                buf: unsafe { crate::mem::transmute::<&mut BorrowedBuf<'a>, &'b mut BorrowedBuf<'b>>(self.buf) },
                start: self.start,
            }
        }
        #[inline]
        pub fn capacity(&self) -> usize {
            self.buf.buf.len() - self.buf.filled
        }
        #[inline]
        pub fn written(&self) -> usize {
            self.buf.filled - self.start
        }
        #[inline]
        pub fn ensure_init(&mut self) -> &mut Self {
            if self.buf.init < self.buf.buf.len() {
                let ptr = self.buf.buf.as_mut_ptr() as *mut u8;
                let rem = self.buf.buf.len() - self.buf.init;
                unsafe {
                    crate::ptr::write_bytes(ptr.add(self.buf.init), 0, rem);
                }
                self.buf.init = self.buf.buf.len();
            }
            self
        }
        #[inline]
        pub fn init_mut(&mut self) -> &mut [u8] {
            let len = self.buf.init - self.buf.filled;
            unsafe {
                crate::slice::from_raw_parts_mut(
                    (self.buf.buf.as_mut_ptr() as *mut u8).add(self.buf.filled),
                    len,
                )
            }
        }
        #[inline]
        pub fn as_mut(&mut self) -> &mut [crate::mem::MaybeUninit<u8>] {
            &mut self.buf.buf[self.buf.filled..]
        }
        #[inline]
        pub fn advance(&mut self, n: usize) -> &mut Self {
            self.buf.filled += n;
            if self.buf.filled > self.buf.init {
                self.buf.init = self.buf.filled;
            }
            self
        }
        #[inline]
        pub fn append(&mut self, slice: &[u8]) {
            let n = slice.len();
            if n > 0 {
                unsafe {
                    crate::ptr::copy_nonoverlapping(
                        slice.as_ptr(),
                        (self.buf.buf.as_mut_ptr() as *mut u8).add(self.buf.filled),
                        n,
                    );
                }
                self.advance(n);
            }
        }
    }

    pub trait Read {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize>;

        fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> Result<usize> {
            let mut i: usize = 0;
            while i < bufs.len() {
                if !bufs[i].as_slice().is_empty() {
                    return self.read(bufs[i].as_mut_slice());
                }
                i += 1;
            }
            self.read(&mut [])
        }

        fn is_read_vectored(&self) -> bool {
            false
        }

        fn read_to_end(&mut self, buf: &mut Vec<u8>) -> Result<usize> {
            let mut total: usize = 0;
            let mut tmp = [0u8; 512];
            loop {
                match self.read(&mut tmp) {
                    CoreResult::Ok(0) => return CoreResult::Ok(total),
                    CoreResult::Ok(n) => {
                        buf.extend_from_slice(&tmp[..n]);
                        total += n;
                    }
                    CoreResult::Err(e) => return CoreResult::Err(e),
                }
            }
        }

        fn read_to_string(&mut self, buf: &mut String) -> Result<usize> {
            let mut bytes: Vec<u8> = Vec::new();
            let n = self.read_to_end(&mut bytes)?;
            match crate::str::from_utf8(bytes.as_slice()) {
                CoreResult::Ok(s) => {
                    buf.push_str(s);
                    CoreResult::Ok(n)
                }
                CoreResult::Err(_) => CoreResult::Err(Error::from(ErrorKind::InvalidData)),
            }
        }

        fn read_exact(&mut self, mut buf: &mut [u8]) -> Result<()> {
            while !buf.is_empty() {
                match self.read(buf) {
                    CoreResult::Ok(0) => return CoreResult::Err(Error::from(ErrorKind::UnexpectedEof)),
                    CoreResult::Ok(n) => {
                        let rest = &mut buf[n..];
                        buf = rest;
                    }
                    CoreResult::Err(e) => return CoreResult::Err(e),
                }
            }
            CoreResult::Ok(())
        }

        fn read_buf(&mut self, mut cursor: BorrowedCursor<'_>) -> Result<()> {
            let cap = cursor.capacity();
            if cap == 0 {
                return CoreResult::Ok(());
            }
            cursor.ensure_init();
            let n = self.read(cursor.init_mut())?;
            cursor.advance(n);
            CoreResult::Ok(())
        }

        fn read_buf_exact(&mut self, mut cursor: BorrowedCursor<'_>) -> Result<()> {
            while cursor.capacity() > 0 {
                let prev = cursor.written();
                self.read_buf(cursor.reborrow())?;
                if cursor.written() == prev {
                    return CoreResult::Err(Error::from(ErrorKind::UnexpectedEof));
                }
            }
            CoreResult::Ok(())
        }

        fn bytes(self) -> Bytes<Self>
        where
            Self: crate::marker::Sized,
        {
            Bytes { inner: self }
        }

        fn take(self, limit: u64) -> Take<Self>
        where
            Self: crate::marker::Sized,
        {
            Take { inner: self, limit }
        }

        fn chain<R: Read>(self, next: R) -> Chain<Self, R>
        where
            Self: crate::marker::Sized,
        {
            Chain { first: self, second: next, done_first: false }
        }

        fn by_ref(&mut self) -> &mut Self
        where
            Self: crate::marker::Sized,
        {
            self
        }
    }

    pub struct Chain<T, U> {
        first: T,
        second: U,
        done_first: bool,
    }

    impl<T, U> Chain<T, U> {
        pub fn into_inner(self) -> (T, U) {
            (self.first, self.second)
        }

        pub fn get_ref(&self) -> (&T, &U) {
            (&self.first, &self.second)
        }

        pub fn get_mut(&mut self) -> (&mut T, &mut U) {
            (&mut self.first, &mut self.second)
        }
    }

    impl<T: Read, U: Read> Read for Chain<T, U> {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            if !self.done_first {
                match self.first.read(buf)? {
                    0 if !buf.is_empty() => self.done_first = true,
                    n => return CoreResult::Ok(n),
                }
            }
            self.second.read(buf)
        }
    }

    impl<T: BufRead, U: BufRead> BufRead for Chain<T, U> {
        fn fill_buf(&mut self) -> Result<&[u8]> {
            if !self.done_first {
                match self.first.fill_buf()? {
                    buf if buf.is_empty() => self.done_first = true,
                    buf => return CoreResult::Ok(buf),
                }
            }
            self.second.fill_buf()
        }

        fn consume(&mut self, amt: usize) {
            if !self.done_first {
                self.first.consume(amt);
            } else {
                self.second.consume(amt);
            }
        }
    }

    pub struct Take<T> {
        inner: T,
        limit: u64,
    }

    impl<T> Take<T> {
        pub fn limit(&self) -> u64 {
            self.limit
        }

        pub fn set_limit(&mut self, limit: u64) {
            self.limit = limit;
        }

        pub fn into_inner(self) -> T {
            self.inner
        }

        pub fn get_ref(&self) -> &T {
            &self.inner
        }

        pub fn get_mut(&mut self) -> &mut T {
            &mut self.inner
        }
    }

    impl<T: Read> Read for Take<T> {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            if self.limit == 0 {
                return CoreResult::Ok(0);
            }
            let max = if (buf.len() as u64) < self.limit {
                buf.len()
            } else {
                self.limit as usize
            };
            let n = self.inner.read(&mut buf[..max])?;
            self.limit -= n as u64;
            CoreResult::Ok(n)
        }
    }

    impl<T: BufRead> BufRead for Take<T> {
        fn fill_buf(&mut self) -> Result<&[u8]> {
            if self.limit == 0 {
                return CoreResult::Ok(&[]);
            }
            let buf = self.inner.fill_buf()?;
            let max = if (buf.len() as u64) < self.limit {
                buf.len()
            } else {
                self.limit as usize
            };
            CoreResult::Ok(&buf[..max])
        }

        fn consume(&mut self, amt: usize) {
            let amt = if (amt as u64) < self.limit {
                amt
            } else {
                self.limit as usize
            };
            self.limit -= amt as u64;
            self.inner.consume(amt);
        }
    }

    pub struct Bytes<R> {
        inner: R,
    }

    impl<R: Read> crate::iter::Iterator for Bytes<R> {
        type Item = Result<u8>;
        fn next(&mut self) -> Option<Result<u8>> {
            let mut b = [0u8; 1];
            match self.inner.read(&mut b) {
                CoreResult::Ok(0) => Option::None,
                CoreResult::Ok(_) => Option::Some(CoreResult::Ok(b[0])),
                CoreResult::Err(e) => Option::Some(CoreResult::Err(e)),
            }
        }
    }

    pub trait Write {
        fn write(&mut self, buf: &[u8]) -> Result<usize>;
        fn flush(&mut self) -> Result<()>;

        fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> Result<usize> {
            let mut i: usize = 0;
            while i < bufs.len() {
                if !bufs[i].as_slice().is_empty() {
                    return self.write(bufs[i].as_slice());
                }
                i += 1;
            }
            self.write(&[])
        }

        fn is_write_vectored(&self) -> bool {
            false
        }

        fn write_all(&mut self, mut buf: &[u8]) -> Result<()> {
            while !buf.is_empty() {
                match self.write(buf) {
                    CoreResult::Ok(0) => return CoreResult::Err(Error::from(ErrorKind::WriteZero)),
                    CoreResult::Ok(n) => buf = &buf[n..],
                    CoreResult::Err(e) => return CoreResult::Err(e),
                }
            }
            CoreResult::Ok(())
        }

        fn write_fmt(&mut self, fmt: crate::fmt::Arguments) -> Result<()> {
            let s = format!("{}", fmt);
            self.write_all(s.as_bytes())
        }

        fn by_ref(&mut self) -> &mut Self
        where
            Self: crate::marker::Sized,
        {
            self
        }
    }

    impl<W: Write + ?Sized> Write for &mut W {
        fn write(&mut self, buf: &[u8]) -> Result<usize> {
            (**self).write(buf)
        }
        fn flush(&mut self) -> Result<()> {
            (**self).flush()
        }
        fn write_all(&mut self, buf: &[u8]) -> Result<()> {
            (**self).write_all(buf)
        }
        fn write_fmt(&mut self, fmt: crate::fmt::Arguments) -> Result<()> {
            (**self).write_fmt(fmt)
        }
    }

    impl<R: Read + ?Sized> Read for &mut R {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            (**self).read(buf)
        }
        fn read_to_end(&mut self, buf: &mut Vec<u8>) -> Result<usize> {
            (**self).read_to_end(buf)
        }
        fn read_to_string(&mut self, buf: &mut String) -> Result<usize> {
            (**self).read_to_string(buf)
        }
        fn read_exact(&mut self, buf: &mut [u8]) -> Result<()> {
            (**self).read_exact(buf)
        }
    }

    pub trait BufRead: Read {
        fn fill_buf(&mut self) -> Result<&[u8]>;
        fn consume(&mut self, amt: usize);

        fn read_until(&mut self, byte: u8, buf: &mut Vec<u8>) -> Result<usize> {
            let mut total: usize = 0;
            loop {
                let available = self.fill_buf()?;
                if available.is_empty() {
                    return CoreResult::Ok(total);
                }
                let mut found: Option<usize> = Option::None;
                let mut i: usize = 0;
                while i < available.len() {
                    if available[i] == byte {
                        found = Option::Some(i);
                        break;
                    }
                    i += 1;
                }
                let used = match found {
                    Option::Some(pos) => pos + 1,
                    Option::None => available.len(),
                };
                buf.extend_from_slice(&available[..used]);
                self.consume(used);
                total += used;
                if found.is_some() {
                    return CoreResult::Ok(total);
                }
            }
        }

        fn read_line(&mut self, buf: &mut String) -> Result<usize> {
            let mut raw: Vec<u8> = Vec::new();
            let n = self.read_until(b'\n', &mut raw)?;
            match crate::str::from_utf8(raw.as_slice()) {
                CoreResult::Ok(s) => {
                    buf.push_str(s);
                    CoreResult::Ok(n)
                }
                CoreResult::Err(_) => CoreResult::Err(Error::from(ErrorKind::InvalidData)),
            }
        }

        fn split(self, byte: u8) -> Split<Self>
        where
            Self: Sized,
        {
            Split { buf: self, delim: byte }
        }

        fn lines(self) -> Lines<Self>
        where
            Self: Sized,
        {
            Lines { buf: self }
        }
    }

    pub struct Split<B> {
        buf: B,
        delim: u8,
    }

    impl<B: BufRead> crate::iter::Iterator for Split<B> {
        type Item = Result<Vec<u8>>;
        fn next(&mut self) -> Option<Result<Vec<u8>>> {
            let mut buf: Vec<u8> = Vec::new();
            match self.buf.read_until(self.delim, &mut buf) {
                CoreResult::Ok(0) => Option::None,
                CoreResult::Ok(_) => {
                    if let Option::Some(&last) = buf.last() {
                        if last == self.delim {
                            let _ = buf.pop();
                        }
                    }
                    Option::Some(CoreResult::Ok(buf))
                }
                CoreResult::Err(e) => Option::Some(CoreResult::Err(e)),
            }
        }
    }

    pub struct Lines<B> {
        buf: B,
    }

    impl<B: BufRead> crate::iter::Iterator for Lines<B> {
        type Item = Result<String>;
        fn next(&mut self) -> Option<Result<String>> {
            let mut buf = String::new();
            match self.buf.read_line(&mut buf) {
                CoreResult::Ok(0) => Option::None,
                CoreResult::Ok(_) => {
                    if buf.ends_with("\n") {
                        let _ = buf.pop();
                        if buf.ends_with("\r") {
                            let _ = buf.pop();
                        }
                    }
                    Option::Some(CoreResult::Ok(buf))
                }
                CoreResult::Err(e) => Option::Some(CoreResult::Err(e)),
            }
        }
    }

    pub trait Seek {
        fn seek(&mut self, pos: SeekFrom) -> Result<u64>;
        fn rewind(&mut self) -> Result<()> {
            self.seek(SeekFrom::Start(0))?;
            Ok(())
        }
        fn stream_position(&mut self) -> Result<u64> {
            self.seek(SeekFrom::Current(0))
        }
        fn seek_relative(&mut self, offset: i64) -> Result<()> {
            self.seek(SeekFrom::Current(offset))?;
            Ok(())
        }
    }

    impl Read for &[u8] {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            let n = if self.len() < buf.len() { self.len() } else { buf.len() };
            let mut i: usize = 0;
            while i < n {
                buf[i] = (*self)[i];
                i += 1;
            }
            *self = &(*self)[n..];
            CoreResult::Ok(n)
        }
    }

    impl BufRead for &[u8] {
        fn fill_buf(&mut self) -> Result<&[u8]> { CoreResult::Ok(*self) }
        fn consume(&mut self, amt: usize) { *self = &(*self)[amt..]; }
    }

    impl Write for Vec<u8> {
        fn write(&mut self, buf: &[u8]) -> Result<usize> {
            self.extend_from_slice(buf);
            CoreResult::Ok(buf.len())
        }
        fn flush(&mut self) -> Result<()> { CoreResult::Ok(()) }
    }

    impl Read for crate::collections::VecDeque<u8> {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            let n = if self.len() < buf.len() { self.len() } else { buf.len() };
            let mut i: usize = 0;
            while i < n {
                if let crate::option::Option::Some(b) = self.pop_front() {
                    buf[i] = b;
                }
                i += 1;
            }
            CoreResult::Ok(n)
        }
    }

    impl BufRead for crate::collections::VecDeque<u8> {
        fn fill_buf(&mut self) -> Result<&[u8]> {
            CoreResult::Ok(self.as_slices().0)
        }
        fn consume(&mut self, amt: usize) {
            let mut i: usize = 0;
            while i < amt {
                let _ = self.pop_front();
                i += 1;
            }
        }
    }

    impl Write for crate::collections::VecDeque<u8> {
        fn write(&mut self, buf: &[u8]) -> Result<usize> {
            let mut i: usize = 0;
            while i < buf.len() {
                self.push_back(buf[i]);
                i += 1;
            }
            CoreResult::Ok(buf.len())
        }
        fn flush(&mut self) -> Result<()> { CoreResult::Ok(()) }
    }

    impl<R: Read + ?Sized> Read for &mut R {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            (**self).read(buf)
        }
    }

    impl<B: BufRead + ?Sized> BufRead for &mut B {
        fn fill_buf(&mut self) -> Result<&[u8]> {
            (**self).fill_buf()
        }
        fn consume(&mut self, amt: usize) {
            (**self).consume(amt)
        }
    }

    impl<W: Write + ?Sized> Write for &mut W {
        fn write(&mut self, buf: &[u8]) -> Result<usize> {
            (**self).write(buf)
        }
        fn flush(&mut self) -> Result<()> {
            (**self).flush()
        }
    }

    impl<R: Read + ?Sized> Read for crate::boxed::Box<R> {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            (**self).read(buf)
        }
    }

    impl<W: Write + ?Sized> Write for crate::boxed::Box<W> {
        fn write(&mut self, buf: &[u8]) -> Result<usize> {
            (**self).write(buf)
        }
        fn flush(&mut self) -> Result<()> {
            (**self).flush()
        }
    }

    impl<S: Seek + ?Sized> Seek for &mut S {
        fn seek(&mut self, pos: SeekFrom) -> Result<u64> {
            (**self).seek(pos)
        }
    }

    impl<S: Seek + ?Sized> Seek for crate::boxed::Box<S> {
        fn seek(&mut self, pos: SeekFrom) -> Result<u64> {
            (**self).seek(pos)
        }
    }

    impl Write for &mut [u8] {
        fn write(&mut self, buf: &[u8]) -> Result<usize> {
            let n = if self.len() < buf.len() { self.len() } else { buf.len() };
            let mut i: usize = 0;
            while i < n {
                (*self)[i] = buf[i];
                i += 1;
            }
            let cur = crate::mem::replace(self, &mut []);
            *self = &mut cur[n..];
            CoreResult::Ok(n)
        }
        fn flush(&mut self) -> Result<()> { CoreResult::Ok(()) }
    }

    #[derive(Clone, Default, Debug, PartialEq, Eq)]
    pub struct Cursor<T> {
        inner: T,
        pos: u64,
    }
    impl<T> Cursor<T> {
        pub const fn new(inner: T) -> Cursor<T> { Cursor { inner, pos: 0 } }
        pub fn into_inner(self) -> T { self.inner }
        pub const fn get_ref(&self) -> &T { &self.inner }
        pub fn get_mut(&mut self) -> &mut T { &mut self.inner }
        pub const fn position(&self) -> u64 { self.pos }
        pub fn set_position(&mut self, pos: u64) { self.pos = pos; }
    }
    impl<T: crate::convert::AsRef<[u8]>> Read for Cursor<T> {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            let data = self.inner.as_ref();
            let pos = self.pos as usize;
            if pos >= data.len() {
                return CoreResult::Ok(0);
            }
            let avail = data.len() - pos;
            let n = if avail < buf.len() { avail } else { buf.len() };
            let mut i: usize = 0;
            while i < n {
                buf[i] = data[pos + i];
                i += 1;
            }
            self.pos += n as u64;
            CoreResult::Ok(n)
        }
    }
    impl<T: crate::convert::AsRef<[u8]>> BufRead for Cursor<T> {
        fn fill_buf(&mut self) -> Result<&[u8]> {
            let data = self.inner.as_ref();
            let pos = self.pos as usize;
            if pos >= data.len() {
                CoreResult::Ok(&data[data.len()..])
            } else {
                CoreResult::Ok(&data[pos..])
            }
        }
        fn consume(&mut self, amt: usize) { self.pos += amt as u64; }
    }
    impl Write for Cursor<Vec<u8>> {
        fn write(&mut self, buf: &[u8]) -> Result<usize> {
            let pos = self.pos as usize;
            let end = pos + buf.len();
            if end > self.inner.len() {
                self.inner.resize(end, 0);
            }
            let mut i: usize = 0;
            while i < buf.len() {
                self.inner[pos + i] = buf[i];
                i += 1;
            }
            self.pos = end as u64;
            CoreResult::Ok(buf.len())
        }
        fn flush(&mut self) -> Result<()> { CoreResult::Ok(()) }
    }
    impl Write for Cursor<&mut [u8]> {
        fn write(&mut self, buf: &[u8]) -> Result<usize> {
            let pos = self.pos as usize;
            if pos >= self.inner.len() {
                return CoreResult::Ok(0);
            }
            let avail = self.inner.len() - pos;
            let n = if buf.len() < avail { buf.len() } else { avail };
            let mut i: usize = 0;
            while i < n {
                self.inner[pos + i] = buf[i];
                i += 1;
            }
            self.pos += n as u64;
            CoreResult::Ok(n)
        }
        fn flush(&mut self) -> Result<()> { CoreResult::Ok(()) }
    }
    impl Write for Cursor<&mut Vec<u8>> {
        fn write(&mut self, buf: &[u8]) -> Result<usize> {
            let pos = self.pos as usize;
            let end = pos + buf.len();
            if end > self.inner.len() {
                self.inner.resize(end, 0);
            }
            let mut i: usize = 0;
            while i < buf.len() {
                self.inner[pos + i] = buf[i];
                i += 1;
            }
            self.pos = end as u64;
            CoreResult::Ok(buf.len())
        }
        fn flush(&mut self) -> Result<()> { CoreResult::Ok(()) }
    }
    impl<T: crate::convert::AsRef<[u8]>> Seek for Cursor<T> {
        fn seek(&mut self, pos: SeekFrom) -> Result<u64> {
            let len = self.inner.as_ref().len() as i64;
            let next = match pos {
                SeekFrom::Start(n) => n as i64,
                SeekFrom::End(off) => len + off,
                SeekFrom::Current(off) => (self.pos as i64) + off,
            };
            if next < 0 {
                return CoreResult::Err(Error::from(ErrorKind::InvalidInput));
            }
            self.pos = next as u64;
            CoreResult::Ok(self.pos)
        }
    }

    pub struct BufReader<R> {
        inner: R,
        buf: Vec<u8>,
        pos: usize,
        cap: usize,
    }
    impl<R: Read> BufReader<R> {
        pub fn new(inner: R) -> BufReader<R> {
            BufReader::with_capacity(8192, inner)
        }
        pub fn with_capacity(capacity: usize, inner: R) -> BufReader<R> {
            let mut buf: Vec<u8> = Vec::with_capacity(capacity);
            buf.resize(capacity, 0);
            BufReader { inner, buf, pos: 0, cap: 0 }
        }
        pub fn into_inner(self) -> R { self.inner }
        pub fn get_ref(&self) -> &R { &self.inner }
        pub fn get_mut(&mut self) -> &mut R { &mut self.inner }
        pub fn buffer(&self) -> &[u8] { &self.buf[self.pos..self.cap] }
    }
    impl<R: Read> Read for BufReader<R> {
        fn read(&mut self, dst: &mut [u8]) -> Result<usize> {
            let avail = self.fill_buf()?;
            let n = if avail.len() < dst.len() { avail.len() } else { dst.len() };
            let mut i: usize = 0;
            while i < n {
                dst[i] = avail[i];
                i += 1;
            }
            self.consume(n);
            CoreResult::Ok(n)
        }
    }
    impl<R: Read> BufRead for BufReader<R> {
        fn fill_buf(&mut self) -> Result<&[u8]> {
            if self.pos >= self.cap {
                self.pos = 0;
                self.cap = self.inner.read(self.buf.as_mut_slice())?;
            }
            CoreResult::Ok(&self.buf.as_slice()[self.pos..self.cap])
        }
        fn consume(&mut self, amt: usize) {
            self.pos = if self.pos + amt < self.cap { self.pos + amt } else { self.cap };
        }
    }
    impl<R: Seek> Seek for BufReader<R> {
        fn seek(&mut self, pos: SeekFrom) -> Result<u64> {
            let eff_pos = match pos {
                SeekFrom::Current(n) => {
                    let rem = (self.cap - self.pos) as i64;
                    SeekFrom::Current(n - rem)
                }
                other => other,
            };
            self.pos = 0;
            self.cap = 0;
            self.inner.seek(eff_pos)
        }
    }

    pub struct IntoInnerError<W>(W, Error);
    impl<W> IntoInnerError<W> {
        fn new(writer: W, error: Error) -> IntoInnerError<W> {
            IntoInnerError(writer, error)
        }
        pub fn error(&self) -> &Error { &self.1 }
        pub fn into_inner(self) -> W { self.0 }
        pub fn into_error(self) -> Error { self.1 }
        pub fn into_parts(self) -> (Error, W) { (self.1, self.0) }
    }
    impl<W> crate::convert::From<IntoInnerError<W>> for Error {
        fn from(iie: IntoInnerError<W>) -> Error { iie.1 }
    }
    impl<W> crate::fmt::Display for IntoInnerError<W> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Display::fmt(&self.1, f)
        }
    }
    impl<W> crate::fmt::Debug for IntoInnerError<W> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(&self.1, f)
        }
    }
    impl<W> crate::error::Error for IntoInnerError<W> {
        fn source(&self) -> crate::option::Option<&dyn crate::error::Error> {
            crate::option::Option::Some(&self.1)
        }
    }

    pub struct BufWriter<W: Write> {
        inner: crate::option::Option<W>,
        buf: Vec<u8>,
    }
    impl<W: Write> BufWriter<W> {
        pub fn new(inner: W) -> BufWriter<W> {
            BufWriter { inner: crate::option::Option::Some(inner), buf: Vec::with_capacity(8192) }
        }
        pub fn with_capacity(capacity: usize, inner: W) -> BufWriter<W> {
            BufWriter { inner: crate::option::Option::Some(inner), buf: Vec::with_capacity(capacity) }
        }
        pub fn get_ref(&self) -> &W { self.inner.as_ref().unwrap() }
        pub fn get_mut(&mut self) -> &mut W { self.inner.as_mut().unwrap() }
        pub fn buffer(&self) -> &[u8] { self.buf.as_slice() }
        pub fn capacity(&self) -> usize { self.buf.capacity() }
        pub fn into_inner(mut self) -> CoreResult<W, IntoInnerError<BufWriter<W>>> {
            match self.flush() {
                CoreResult::Err(err) => CoreResult::Err(IntoInnerError::new(self, err)),
                CoreResult::Ok(()) => CoreResult::Ok(self.inner.take().unwrap()),
            }
        }
    }
    impl<W: Write> Write for BufWriter<W> {
        fn write(&mut self, buf: &[u8]) -> Result<usize> {
            self.buf.extend_from_slice(buf);
            if self.buf.len() >= 8192 {
                self.flush()?;
            }
            CoreResult::Ok(buf.len())
        }
        fn flush(&mut self) -> Result<()> {
            if !self.buf.is_empty() {
                if let crate::option::Option::Some(ref mut w) = self.inner {
                    w.write_all(self.buf.as_slice())?;
                }
                self.buf.clear();
            }
            if let crate::option::Option::Some(ref mut w) = self.inner {
                w.flush()
            } else {
                CoreResult::Ok(())
            }
        }
    }
    impl<W: Write> crate::ops::Drop for BufWriter<W> {
        fn drop(&mut self) {
            if !self.buf.is_empty() {
                if let crate::option::Option::Some(ref mut w) = self.inner {
                    let _ = w.write_all(self.buf.as_slice());
                }
                self.buf.clear();
            }
        }
    }

    impl<W: Write + Seek> Seek for BufWriter<W> {
        fn seek(&mut self, pos: SeekFrom) -> Result<u64> {
            self.flush()?;
            self.inner.as_mut().unwrap().seek(pos)
        }
    }

    pub struct LineWriter<W: Write> {
        inner: BufWriter<W>,
    }
    impl<W: Write> LineWriter<W> {
        pub fn new(inner: W) -> LineWriter<W> {
            LineWriter { inner: BufWriter::with_capacity(1024, inner) }
        }
        pub fn with_capacity(capacity: usize, inner: W) -> LineWriter<W> {
            LineWriter { inner: BufWriter::with_capacity(capacity, inner) }
        }
        pub fn get_ref(&self) -> &W { self.inner.get_ref() }
        pub fn get_mut(&mut self) -> &mut W { self.inner.get_mut() }
        pub fn into_inner(self) -> CoreResult<W, IntoInnerError<LineWriter<W>>> {
            match self.inner.into_inner() {
                CoreResult::Ok(w) => CoreResult::Ok(w),
                CoreResult::Err(err) => {
                    let (e, bw) = err.into_parts();
                    CoreResult::Err(IntoInnerError::new(LineWriter { inner: bw }, e))
                }
            }
        }
    }
    impl<W: Write> Write for LineWriter<W> {
        fn write(&mut self, buf: &[u8]) -> Result<usize> {
            let n = self.inner.write(buf)?;
            let mut has_nl = false;
            let mut i = 0;
            while i < n {
                if buf[i] == b'\n' {
                    has_nl = true;
                    break;
                }
                i += 1;
            }
            if has_nl {
                self.inner.flush()?;
            }
            CoreResult::Ok(n)
        }
        fn flush(&mut self) -> Result<()> {
            self.inner.flush()
        }
    }
    impl<W: Write + crate::fmt::Debug> crate::fmt::Debug for LineWriter<W> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("LineWriter")
        }
    }

    #[derive(Copy, Clone, Default, Debug)]
    pub struct Sink;
    pub const fn sink() -> Sink { Sink }
    impl Write for Sink {
        fn write(&mut self, buf: &[u8]) -> Result<usize> { CoreResult::Ok(buf.len()) }
        fn flush(&mut self) -> Result<()> { CoreResult::Ok(()) }
    }

    #[derive(Copy, Clone, Default, Debug)]
    pub struct Empty;
    pub const fn empty() -> Empty { Empty }
    impl Read for Empty {
        fn read(&mut self, _buf: &mut [u8]) -> Result<usize> { CoreResult::Ok(0) }
    }
    impl BufRead for Empty {
        fn fill_buf(&mut self) -> Result<&[u8]> { CoreResult::Ok(&[]) }
        fn consume(&mut self, _amt: usize) {}
    }

    pub struct Stdout;
    pub struct StdoutLock;
    pub fn stdout() -> Stdout { Stdout }
    impl Stdout {
        pub fn lock(&self) -> StdoutLock { StdoutLock }
    }
    impl Write for Stdout {
        fn write(&mut self, buf: &[u8]) -> Result<usize> {
            #[cfg(windows)]
            {
                if buf.is_empty() {
                    return CoreResult::Ok(0);
                }
                let h = unsafe { GetStdHandle(0xFFFF_FFF5u32) };
                let to_write = if buf.len() > 0x7FFF_FFFFusize {
                    0x7FFF_FFFFu32
                } else {
                    buf.len() as u32
                };
                let mut written: u32 = 0;
                let ok = unsafe {
                    WriteFile(
                        h,
                        buf.as_ptr(),
                        to_write,
                        &mut written as *mut u32,
                        0 as *mut crate::ffi::c_void,
                    )
                };
                if ok == 0 {
                    return CoreResult::Err(Error::last_os_error());
                }
                return CoreResult::Ok(written as usize);
            }
            #[cfg(not(windows))]
            {
                let n = unsafe { write(1, buf.as_ptr(), buf.len()) };
                if n < 0 { CoreResult::Err(Error::from(ErrorKind::Other)) } else { CoreResult::Ok(n as usize) }
            }
        }
        fn flush(&mut self) -> Result<()> { CoreResult::Ok(()) }
    }
    impl Write for &Stdout {
        fn write(&mut self, buf: &[u8]) -> Result<usize> { stdout().write(buf) }
        fn flush(&mut self) -> Result<()> { CoreResult::Ok(()) }
    }
    impl Write for StdoutLock {
        fn write(&mut self, buf: &[u8]) -> Result<usize> { stdout().write(buf) }
        fn flush(&mut self) -> Result<()> { CoreResult::Ok(()) }
    }
    impl crate::os::fd::AsFd for Stdout {
        fn as_fd(&self) -> crate::os::fd::BorrowedFd { unsafe { crate::os::fd::BorrowedFd::borrow_raw(1) } }
    }
    impl crate::os::fd::AsFd for StdoutLock {
        fn as_fd(&self) -> crate::os::fd::BorrowedFd { unsafe { crate::os::fd::BorrowedFd::borrow_raw(1) } }
    }
    impl crate::os::fd::AsRawFd for Stdout {
        fn as_raw_fd(&self) -> crate::os::fd::RawFd { 1 }
    }
    impl crate::os::fd::AsRawFd for StdoutLock {
        fn as_raw_fd(&self) -> crate::os::fd::RawFd { 1 }
    }
    impl crate::fmt::Debug for Stdout {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { f.write_str("Stdout") }
    }
    impl crate::fmt::Debug for StdoutLock {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { f.write_str("StdoutLock") }
    }

    pub struct Stderr;
    pub struct StderrLock;
    pub fn stderr() -> Stderr { Stderr }
    impl Stderr {
        pub fn lock(&self) -> StderrLock { StderrLock }
    }
    impl Write for Stderr {
        fn write(&mut self, buf: &[u8]) -> Result<usize> {
            #[cfg(windows)]
            {
                if buf.is_empty() {
                    return CoreResult::Ok(0);
                }
                let h = unsafe { GetStdHandle(0xFFFF_FFF4u32) };
                let to_write = if buf.len() > 0x7FFF_FFFFusize {
                    0x7FFF_FFFFu32
                } else {
                    buf.len() as u32
                };
                let mut written: u32 = 0;
                let ok = unsafe {
                    WriteFile(
                        h,
                        buf.as_ptr(),
                        to_write,
                        &mut written as *mut u32,
                        0 as *mut crate::ffi::c_void,
                    )
                };
                if ok == 0 {
                    return CoreResult::Err(Error::last_os_error());
                }
                return CoreResult::Ok(written as usize);
            }
            #[cfg(not(windows))]
            {
                let n = unsafe { write(2, buf.as_ptr(), buf.len()) };
                if n < 0 { CoreResult::Err(Error::from(ErrorKind::Other)) } else { CoreResult::Ok(n as usize) }
            }
        }
        fn flush(&mut self) -> Result<()> { CoreResult::Ok(()) }
    }
    impl Write for &Stderr {
        fn write(&mut self, buf: &[u8]) -> Result<usize> { stderr().write(buf) }
        fn flush(&mut self) -> Result<()> { CoreResult::Ok(()) }
    }
    impl Write for StderrLock {
        fn write(&mut self, buf: &[u8]) -> Result<usize> { stderr().write(buf) }
        fn flush(&mut self) -> Result<()> { CoreResult::Ok(()) }
    }
    impl crate::os::fd::AsFd for Stderr {
        fn as_fd(&self) -> crate::os::fd::BorrowedFd { unsafe { crate::os::fd::BorrowedFd::borrow_raw(2) } }
    }
    impl crate::os::fd::AsFd for StderrLock {
        fn as_fd(&self) -> crate::os::fd::BorrowedFd { unsafe { crate::os::fd::BorrowedFd::borrow_raw(2) } }
    }
    impl crate::os::fd::AsRawFd for Stderr {
        fn as_raw_fd(&self) -> crate::os::fd::RawFd { 2 }
    }
    impl crate::os::fd::AsRawFd for StderrLock {
        fn as_raw_fd(&self) -> crate::os::fd::RawFd { 2 }
    }
    impl crate::fmt::Debug for Stderr {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { f.write_str("Stderr") }
    }
    impl crate::fmt::Debug for StderrLock {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { f.write_str("StderrLock") }
    }

    pub struct Stdin;
    pub struct StdinLock;
    pub fn stdin() -> Stdin { Stdin }
    impl Stdin {
        pub fn lock(&self) -> StdinLock { StdinLock }
        pub fn read_line(&self, buf: &mut String) -> Result<usize> {
            self.lock().read_line(buf)
        }
    }
    impl Read for Stdin {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            #[cfg(windows)]
            {
                if buf.is_empty() {
                    return CoreResult::Ok(0);
                }
                let h = unsafe { GetStdHandle(0xFFFF_FFF6u32) };
                let to_read = if buf.len() > 0x7FFF_FFFFusize {
                    0x7FFF_FFFFu32
                } else {
                    buf.len() as u32
                };
                let mut nread: u32 = 0;
                let ok = unsafe {
                    ReadFile(
                        h,
                        buf.as_mut_ptr(),
                        to_read,
                        &mut nread as *mut u32,
                        0 as *mut crate::ffi::c_void,
                    )
                };
                if ok == 0 {
                    let err = unsafe { GetLastError() };
                    if err == 109 {
                        return CoreResult::Ok(0);
                    }
                    return CoreResult::Err(Error::from_raw_os_error(err as i32));
                }
                return CoreResult::Ok(nread as usize);
            }
            #[cfg(not(windows))]
            {
                let n = unsafe { read(0, buf.as_mut_ptr(), buf.len()) };
                if n < 0 { CoreResult::Err(Error::from(ErrorKind::Other)) } else { CoreResult::Ok(n as usize) }
            }
        }
    }
    impl Read for StdinLock {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> { stdin().read(buf) }
    }
    impl BufRead for StdinLock {
        fn fill_buf(&mut self) -> Result<&[u8]> { CoreResult::Ok(&[]) }
        fn consume(&mut self, _amt: usize) {}
        fn read_until(&mut self, byte: u8, buf: &mut Vec<u8>) -> Result<usize> {
            let mut total: usize = 0;
            let mut b: [u8; 1] = [0];
            loop {
                match self.read(&mut b) {
                    CoreResult::Ok(0) => return CoreResult::Ok(total),
                    CoreResult::Ok(_) => {
                        buf.push(b[0]);
                        total += 1;
                        if b[0] == byte {
                            return CoreResult::Ok(total);
                        }
                    }
                    CoreResult::Err(e) => return CoreResult::Err(e),
                }
            }
        }
    }
    impl crate::os::fd::AsFd for Stdin {
        fn as_fd(&self) -> crate::os::fd::BorrowedFd { unsafe { crate::os::fd::BorrowedFd::borrow_raw(0) } }
    }
    impl crate::os::fd::AsFd for StdinLock {
        fn as_fd(&self) -> crate::os::fd::BorrowedFd { unsafe { crate::os::fd::BorrowedFd::borrow_raw(0) } }
    }
    impl crate::os::fd::AsRawFd for Stdin {
        fn as_raw_fd(&self) -> crate::os::fd::RawFd { 0 }
    }
    impl crate::os::fd::AsRawFd for StdinLock {
        fn as_raw_fd(&self) -> crate::os::fd::RawFd { 0 }
    }
    impl crate::fmt::Debug for Stdin {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { f.write_str("Stdin") }
    }
    impl crate::fmt::Debug for StdinLock {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result { f.write_str("StdinLock") }
    }

    pub trait IsTerminal {
        fn is_terminal(&self) -> bool;
    }
    #[cfg(windows)]
    fn __win_handle_is_terminal(h: *mut crate::ffi::c_void) -> bool {
        if (h as usize) == 0 || (h as isize) == -1 {
            return false;
        }
        let mut mode: u32 = 0;
        unsafe { GetConsoleMode(h, &mut mode as *mut u32) != 0 }
    }
    impl IsTerminal for Stdin {
        fn is_terminal(&self) -> bool {
            #[cfg(windows)]
            { __win_handle_is_terminal(unsafe { GetStdHandle(0xFFFF_FFF6u32) }) }
            #[cfg(not(windows))]
            { unsafe { isatty(0) != 0 } }
        }
    }
    impl IsTerminal for StdinLock {
        fn is_terminal(&self) -> bool { stdin().is_terminal() }
    }
    impl IsTerminal for Stdout {
        fn is_terminal(&self) -> bool {
            #[cfg(windows)]
            { __win_handle_is_terminal(unsafe { GetStdHandle(0xFFFF_FFF5u32) }) }
            #[cfg(not(windows))]
            { unsafe { isatty(1) != 0 } }
        }
    }
    impl IsTerminal for StdoutLock {
        fn is_terminal(&self) -> bool { stdout().is_terminal() }
    }
    impl IsTerminal for Stderr {
        fn is_terminal(&self) -> bool {
            #[cfg(windows)]
            { __win_handle_is_terminal(unsafe { GetStdHandle(0xFFFF_FFF4u32) }) }
            #[cfg(not(windows))]
            { unsafe { isatty(2) != 0 } }
        }
    }
    impl IsTerminal for StderrLock {
        fn is_terminal(&self) -> bool { stderr().is_terminal() }
    }
    impl IsTerminal for crate::fs::File {
        fn is_terminal(&self) -> bool {
            #[cfg(windows)]
            { __win_handle_is_terminal(self.__as_raw_handle() as *mut crate::ffi::c_void) }
            #[cfg(not(windows))]
            {
                let fd = <crate::fs::File as crate::os::fd::AsFd>::as_fd(self).__raw();
                if fd < 0 { false } else { unsafe { isatty(fd) != 0 } }
            }
        }
    }
    #[cfg(windows)]
    impl<'a> IsTerminal for crate::os::windows::io::BorrowedHandle<'a> {
        fn is_terminal(&self) -> bool {
            __win_handle_is_terminal(
                <crate::os::windows::io::BorrowedHandle<'a> as crate::os::windows::io::AsRawHandle>::as_raw_handle(self),
            )
        }
    }
    #[cfg(windows)]
    impl IsTerminal for crate::os::windows::io::OwnedHandle {
        fn is_terminal(&self) -> bool {
            __win_handle_is_terminal(
                <crate::os::windows::io::OwnedHandle as crate::os::windows::io::AsRawHandle>::as_raw_handle(self),
            )
        }
    }
    #[cfg(not(windows))]
    impl<'a> IsTerminal for crate::os::fd::BorrowedFd<'a> {
        fn is_terminal(&self) -> bool {
            let fd = self.__raw();
            if fd < 0 { false } else { unsafe { isatty(fd) != 0 } }
        }
    }
    #[cfg(not(windows))]
    impl IsTerminal for crate::os::fd::OwnedFd {
        fn is_terminal(&self) -> bool {
            let fd = <crate::os::fd::OwnedFd as crate::os::fd::AsFd>::as_fd(self).__raw();
            if fd < 0 { false } else { unsafe { isatty(fd) != 0 } }
        }
    }

    pub fn read_to_string<R: Read>(mut reader: R) -> Result<String> {
        let mut s = String::new();
        reader.read_to_string(&mut s)?;
        CoreResult::Ok(s)
    }

    pub fn copy<R: Read, W: Write>(reader: &mut R, writer: &mut W) -> Result<u64> {
        let mut total: u64 = 0;
        let mut buf = [0u8; 1024];
        loop {
            let n = reader.read(&mut buf)?;
            if n == 0 {
                return CoreResult::Ok(total);
            }
            writer.write_all(&buf[..n])?;
            total += n as u64;
        }
    }

    #[cfg(not(target_os = "windows"))]
    #[derive(Debug)]
    pub struct PipeReader {
        fd: i32,
    }
    #[cfg(not(target_os = "windows"))]
    #[derive(Debug)]
    pub struct PipeWriter {
        fd: i32,
    }
    #[cfg(not(target_os = "windows"))]
    impl PipeReader {
        pub fn try_clone(&self) -> Result<PipeReader> {
            extern "C" { fn dup(fd: i32) -> i32; }
            let n = unsafe { dup(self.fd) };
            if n < 0 { CoreResult::Err(Error::last_os_error()) } else { CoreResult::Ok(PipeReader { fd: n }) }
        }
    }
    #[cfg(not(target_os = "windows"))]
    impl PipeWriter {
        pub fn try_clone(&self) -> Result<PipeWriter> {
            extern "C" { fn dup(fd: i32) -> i32; }
            let n = unsafe { dup(self.fd) };
            if n < 0 { CoreResult::Err(Error::last_os_error()) } else { CoreResult::Ok(PipeWriter { fd: n }) }
        }
    }
    #[cfg(not(target_os = "windows"))]
    impl Read for PipeReader {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            extern "C" { fn read(fd: i32, buf: *mut u8, count: usize) -> isize; }
            let n = unsafe { read(self.fd, buf.as_mut_ptr(), buf.len()) };
            if n < 0 { CoreResult::Err(Error::last_os_error()) } else { CoreResult::Ok(n as usize) }
        }
    }
    #[cfg(not(target_os = "windows"))]
    impl Read for &PipeReader {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            extern "C" { fn read(fd: i32, buf: *mut u8, count: usize) -> isize; }
            let n = unsafe { read(self.fd, buf.as_mut_ptr(), buf.len()) };
            if n < 0 { CoreResult::Err(Error::last_os_error()) } else { CoreResult::Ok(n as usize) }
        }
    }
    #[cfg(not(target_os = "windows"))]
    impl Write for PipeWriter {
        fn write(&mut self, buf: &[u8]) -> Result<usize> {
            extern "C" { fn write(fd: i32, buf: *const u8, count: usize) -> isize; }
            let n = unsafe { write(self.fd, buf.as_ptr(), buf.len()) };
            if n < 0 { CoreResult::Err(Error::last_os_error()) } else { CoreResult::Ok(n as usize) }
        }
        fn flush(&mut self) -> Result<()> { CoreResult::Ok(()) }
    }
    #[cfg(not(target_os = "windows"))]
    impl Write for &PipeWriter {
        fn write(&mut self, buf: &[u8]) -> Result<usize> {
            extern "C" { fn write(fd: i32, buf: *const u8, count: usize) -> isize; }
            let n = unsafe { write(self.fd, buf.as_ptr(), buf.len()) };
            if n < 0 { CoreResult::Err(Error::last_os_error()) } else { CoreResult::Ok(n as usize) }
        }
        fn flush(&mut self) -> Result<()> { CoreResult::Ok(()) }
    }
    #[cfg(not(target_os = "windows"))]
    impl crate::ops::Drop for PipeReader {
        fn drop(&mut self) {
            extern "C" { fn close(fd: i32) -> i32; }
            if self.fd >= 0 { unsafe { let _ = close(self.fd); } self.fd = -1; }
        }
    }
    #[cfg(not(target_os = "windows"))]
    impl crate::ops::Drop for PipeWriter {
        fn drop(&mut self) {
            extern "C" { fn close(fd: i32) -> i32; }
            if self.fd >= 0 { unsafe { let _ = close(self.fd); } self.fd = -1; }
        }
    }
    #[cfg(not(target_os = "windows"))]
    impl crate::os::fd::AsRawFd for PipeReader {
        fn as_raw_fd(&self) -> crate::os::fd::RawFd { self.fd }
    }
    #[cfg(not(target_os = "windows"))]
    impl crate::os::fd::AsRawFd for PipeWriter {
        fn as_raw_fd(&self) -> crate::os::fd::RawFd { self.fd }
    }
    #[cfg(not(target_os = "windows"))]
    impl crate::os::fd::IntoRawFd for PipeReader {
        fn into_raw_fd(mut self) -> crate::os::fd::RawFd { let fd = self.fd; self.fd = -1; fd }
    }
    #[cfg(not(target_os = "windows"))]
    impl crate::os::fd::IntoRawFd for PipeWriter {
        fn into_raw_fd(mut self) -> crate::os::fd::RawFd { let fd = self.fd; self.fd = -1; fd }
    }
    #[cfg(not(target_os = "windows"))]
    impl crate::os::fd::FromRawFd for PipeReader {
        unsafe fn from_raw_fd(fd: crate::os::fd::RawFd) -> PipeReader { PipeReader { fd } }
    }
    #[cfg(not(target_os = "windows"))]
    impl crate::os::fd::FromRawFd for PipeWriter {
        unsafe fn from_raw_fd(fd: crate::os::fd::RawFd) -> PipeWriter { PipeWriter { fd } }
    }
    #[cfg(not(target_os = "windows"))]
    impl crate::os::fd::AsFd for PipeReader {
        fn as_fd(&self) -> crate::os::fd::BorrowedFd { unsafe { crate::os::fd::BorrowedFd::borrow_raw(self.fd) } }
    }
    #[cfg(not(target_os = "windows"))]
    impl crate::os::fd::AsFd for PipeWriter {
        fn as_fd(&self) -> crate::os::fd::BorrowedFd { unsafe { crate::os::fd::BorrowedFd::borrow_raw(self.fd) } }
    }
    #[cfg(not(target_os = "windows"))]
    impl crate::convert::From<crate::os::fd::OwnedFd> for PipeReader {
        fn from(fd: crate::os::fd::OwnedFd) -> PipeReader {
            PipeReader { fd: crate::os::fd::IntoRawFd::into_raw_fd(fd) }
        }
    }
    #[cfg(not(target_os = "windows"))]
    impl crate::convert::From<crate::os::fd::OwnedFd> for PipeWriter {
        fn from(fd: crate::os::fd::OwnedFd) -> PipeWriter {
            PipeWriter { fd: crate::os::fd::IntoRawFd::into_raw_fd(fd) }
        }
    }
    #[cfg(not(target_os = "windows"))]
    impl crate::convert::From<PipeReader> for crate::os::fd::OwnedFd {
        fn from(p: PipeReader) -> crate::os::fd::OwnedFd {
            unsafe { crate::os::fd::FromRawFd::from_raw_fd(crate::os::fd::IntoRawFd::into_raw_fd(p)) }
        }
    }
    #[cfg(not(target_os = "windows"))]
    impl crate::convert::From<PipeWriter> for crate::os::fd::OwnedFd {
        fn from(p: PipeWriter) -> crate::os::fd::OwnedFd {
            unsafe { crate::os::fd::FromRawFd::from_raw_fd(crate::os::fd::IntoRawFd::into_raw_fd(p)) }
        }
    }
    #[cfg(not(target_os = "windows"))]
    pub fn pipe() -> Result<(PipeReader, PipeWriter)> {
        extern "C" { fn pipe(fds: *mut i32) -> i32; }
        let mut fds: [i32; 2] = [-1, -1];
        if unsafe { pipe(fds.as_mut_ptr()) } < 0 {
            return CoreResult::Err(Error::last_os_error());
        }
        CoreResult::Ok((PipeReader { fd: fds[0] }, PipeWriter { fd: fds[1] }))
    }

    #[cfg(target_os = "windows")]
    #[derive(Debug)]
    pub struct PipeReader {
        handle: *mut crate::ffi::c_void,
    }
    #[cfg(target_os = "windows")]
    #[derive(Debug)]
    pub struct PipeWriter {
        handle: *mut crate::ffi::c_void,
    }
    #[cfg(target_os = "windows")]
    fn __win_dup_handle(h: *mut crate::ffi::c_void) -> Result<*mut crate::ffi::c_void> {
        let mut out: *mut crate::ffi::c_void = 0 as *mut crate::ffi::c_void;
        let cur = unsafe { GetCurrentProcess() };
        if unsafe { DuplicateHandle(cur, h, cur, &mut out as *mut *mut crate::ffi::c_void, 0, 0, 2) } == 0 {
            return CoreResult::Err(Error::last_os_error());
        }
        CoreResult::Ok(out)
    }
    #[cfg(target_os = "windows")]
    impl PipeReader {
        pub fn try_clone(&self) -> Result<PipeReader> {
            CoreResult::Ok(PipeReader { handle: __win_dup_handle(self.handle)? })
        }
    }
    #[cfg(target_os = "windows")]
    impl PipeWriter {
        pub fn try_clone(&self) -> Result<PipeWriter> {
            CoreResult::Ok(PipeWriter { handle: __win_dup_handle(self.handle)? })
        }
    }
    #[cfg(target_os = "windows")]
    impl Read for PipeReader {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            if buf.is_empty() { return CoreResult::Ok(0); }
            let to_read = if buf.len() > 0x7FFF_FFFFusize { 0x7FFF_FFFFu32 } else { buf.len() as u32 };
            let mut nread: u32 = 0;
            if unsafe { ReadFile(self.handle, buf.as_mut_ptr(), to_read, &mut nread as *mut u32, 0 as *mut crate::ffi::c_void) } == 0 {
                let err = unsafe { GetLastError() };
                if err == 109 { return CoreResult::Ok(0); }
                return CoreResult::Err(Error::from_raw_os_error(err as i32));
            }
            CoreResult::Ok(nread as usize)
        }
    }
    #[cfg(target_os = "windows")]
    impl Read for &PipeReader {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            if buf.is_empty() { return CoreResult::Ok(0); }
            let to_read = if buf.len() > 0x7FFF_FFFFusize { 0x7FFF_FFFFu32 } else { buf.len() as u32 };
            let mut nread: u32 = 0;
            if unsafe { ReadFile(self.handle, buf.as_mut_ptr(), to_read, &mut nread as *mut u32, 0 as *mut crate::ffi::c_void) } == 0 {
                let err = unsafe { GetLastError() };
                if err == 109 { return CoreResult::Ok(0); }
                return CoreResult::Err(Error::from_raw_os_error(err as i32));
            }
            CoreResult::Ok(nread as usize)
        }
    }
    #[cfg(target_os = "windows")]
    impl Write for PipeWriter {
        fn write(&mut self, buf: &[u8]) -> Result<usize> {
            if buf.is_empty() { return CoreResult::Ok(0); }
            let to_write = if buf.len() > 0x7FFF_FFFFusize { 0x7FFF_FFFFu32 } else { buf.len() as u32 };
            let mut written: u32 = 0;
            if unsafe { WriteFile(self.handle, buf.as_ptr(), to_write, &mut written as *mut u32, 0 as *mut crate::ffi::c_void) } == 0 {
                return CoreResult::Err(Error::last_os_error());
            }
            CoreResult::Ok(written as usize)
        }
        fn flush(&mut self) -> Result<()> { CoreResult::Ok(()) }
    }
    #[cfg(target_os = "windows")]
    impl Write for &PipeWriter {
        fn write(&mut self, buf: &[u8]) -> Result<usize> {
            if buf.is_empty() { return CoreResult::Ok(0); }
            let to_write = if buf.len() > 0x7FFF_FFFFusize { 0x7FFF_FFFFu32 } else { buf.len() as u32 };
            let mut written: u32 = 0;
            if unsafe { WriteFile(self.handle, buf.as_ptr(), to_write, &mut written as *mut u32, 0 as *mut crate::ffi::c_void) } == 0 {
                return CoreResult::Err(Error::last_os_error());
            }
            CoreResult::Ok(written as usize)
        }
        fn flush(&mut self) -> Result<()> { CoreResult::Ok(()) }
    }
    #[cfg(target_os = "windows")]
    impl crate::ops::Drop for PipeReader {
        fn drop(&mut self) {
            if (self.handle as usize) != 0 && (self.handle as isize) != -1 {
                unsafe { let _ = CloseHandle(self.handle); }
                self.handle = 0 as *mut crate::ffi::c_void;
            }
        }
    }
    #[cfg(target_os = "windows")]
    impl crate::ops::Drop for PipeWriter {
        fn drop(&mut self) {
            if (self.handle as usize) != 0 && (self.handle as isize) != -1 {
                unsafe { let _ = CloseHandle(self.handle); }
                self.handle = 0 as *mut crate::ffi::c_void;
            }
        }
    }
    #[cfg(target_os = "windows")]
    impl crate::os::windows::io::AsRawHandle for PipeReader {
        fn as_raw_handle(&self) -> crate::os::windows::io::RawHandle { self.handle }
    }
    #[cfg(target_os = "windows")]
    impl crate::os::windows::io::AsRawHandle for PipeWriter {
        fn as_raw_handle(&self) -> crate::os::windows::io::RawHandle { self.handle }
    }
    #[cfg(target_os = "windows")]
    impl crate::os::windows::io::IntoRawHandle for PipeReader {
        fn into_raw_handle(mut self) -> crate::os::windows::io::RawHandle {
            let h = self.handle; self.handle = 0 as *mut crate::ffi::c_void; h
        }
    }
    #[cfg(target_os = "windows")]
    impl crate::os::windows::io::IntoRawHandle for PipeWriter {
        fn into_raw_handle(mut self) -> crate::os::windows::io::RawHandle {
            let h = self.handle; self.handle = 0 as *mut crate::ffi::c_void; h
        }
    }
    #[cfg(target_os = "windows")]
    impl crate::os::windows::io::FromRawHandle for PipeReader {
        unsafe fn from_raw_handle(handle: crate::os::windows::io::RawHandle) -> PipeReader { PipeReader { handle } }
    }
    #[cfg(target_os = "windows")]
    impl crate::os::windows::io::FromRawHandle for PipeWriter {
        unsafe fn from_raw_handle(handle: crate::os::windows::io::RawHandle) -> PipeWriter { PipeWriter { handle } }
    }
    #[cfg(target_os = "windows")]
    impl crate::os::windows::io::AsHandle for PipeReader {
        fn as_handle(&self) -> crate::os::windows::io::BorrowedHandle<'_> {
            unsafe { crate::os::windows::io::BorrowedHandle::borrow_raw(self.handle) }
        }
    }
    #[cfg(target_os = "windows")]
    impl crate::os::windows::io::AsHandle for PipeWriter {
        fn as_handle(&self) -> crate::os::windows::io::BorrowedHandle<'_> {
            unsafe { crate::os::windows::io::BorrowedHandle::borrow_raw(self.handle) }
        }
    }
    #[cfg(target_os = "windows")]
    impl crate::convert::From<crate::os::windows::io::OwnedHandle> for PipeReader {
        fn from(h: crate::os::windows::io::OwnedHandle) -> PipeReader {
            PipeReader { handle: crate::os::windows::io::IntoRawHandle::into_raw_handle(h) }
        }
    }
    #[cfg(target_os = "windows")]
    impl crate::convert::From<crate::os::windows::io::OwnedHandle> for PipeWriter {
        fn from(h: crate::os::windows::io::OwnedHandle) -> PipeWriter {
            PipeWriter { handle: crate::os::windows::io::IntoRawHandle::into_raw_handle(h) }
        }
    }
    #[cfg(target_os = "windows")]
    impl crate::convert::From<PipeReader> for crate::os::windows::io::OwnedHandle {
        fn from(p: PipeReader) -> crate::os::windows::io::OwnedHandle {
            unsafe { crate::os::windows::io::FromRawHandle::from_raw_handle(crate::os::windows::io::IntoRawHandle::into_raw_handle(p)) }
        }
    }
    #[cfg(target_os = "windows")]
    impl crate::convert::From<PipeWriter> for crate::os::windows::io::OwnedHandle {
        fn from(p: PipeWriter) -> crate::os::windows::io::OwnedHandle {
            unsafe { crate::os::windows::io::FromRawHandle::from_raw_handle(crate::os::windows::io::IntoRawHandle::into_raw_handle(p)) }
        }
    }
    #[cfg(target_os = "windows")]
    pub fn pipe() -> Result<(PipeReader, PipeWriter)> {
        let mut r: *mut crate::ffi::c_void = 0 as *mut crate::ffi::c_void;
        let mut w: *mut crate::ffi::c_void = 0 as *mut crate::ffi::c_void;
        if unsafe { CreatePipe(&mut r as *mut *mut crate::ffi::c_void, &mut w as *mut *mut crate::ffi::c_void, 0 as *mut crate::ffi::c_void, 0) } == 0 {
            return CoreResult::Err(Error::last_os_error());
        }
        CoreResult::Ok((PipeReader { handle: r }, PipeWriter { handle: w }))
    }

    pub mod prelude {
        pub use super::{BufRead, Read, Seek, Write};
    }
}

