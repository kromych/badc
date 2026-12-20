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

pub mod path {
    use crate::ffi::{OsStr, OsString};
    use crate::option::Option;
    use crate::string::String;

    #[cfg(windows)]
    pub const MAIN_SEPARATOR: char = '\\';
    #[cfg(not(windows))]
    pub const MAIN_SEPARATOR: char = '/';
    #[cfg(windows)]
    pub const MAIN_SEPARATOR_STR: &str = "\\";
    #[cfg(not(windows))]
    pub const MAIN_SEPARATOR_STR: &str = "/";

    pub fn is_separator(c: char) -> bool {
        #[cfg(windows)]
        { c == '/' || c == '\\' }
        #[cfg(not(windows))]
        { c == '/' }
    }

    #[repr(transparent)]
    pub struct Path {
        inner: OsStr,
    }

    pub struct Display {
        path: &Path,
    }
    impl crate::fmt::Display for Display {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, self.path.as_str())
        }
    }
    impl crate::fmt::Debug for Display {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(&self.path.as_str(), f)
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
    pub enum Prefix<'a> {
        Verbatim(&'a OsStr),
        VerbatimUNC(&'a OsStr, &'a OsStr),
        VerbatimDisk(u8),
        DeviceNS(&'a OsStr),
        UNC(&'a OsStr, &'a OsStr),
        Disk(u8),
    }

    impl<'a> Prefix<'a> {
        pub fn is_verbatim(&self) -> bool {
            matches!(
                *self,
                Prefix::Verbatim(_) | Prefix::VerbatimDisk(_) | Prefix::VerbatimUNC(..)
            )
        }
    }

    #[derive(Copy, Clone, Debug)]
    pub struct PrefixComponent<'a> {
        raw: &'a OsStr,
    }

    impl<'a> crate::cmp::PartialEq for PrefixComponent<'a> {
        fn eq(&self, other: &PrefixComponent<'a>) -> bool {
            self.kind() == other.kind()
        }
    }
    impl<'a> crate::cmp::Eq for PrefixComponent<'a> {}
    impl<'a> crate::cmp::PartialOrd for PrefixComponent<'a> {
        fn partial_cmp(&self, other: &PrefixComponent<'a>) -> Option<crate::cmp::Ordering> {
            Option::Some(crate::cmp::Ord::cmp(self, other))
        }
    }
    impl<'a> crate::cmp::Ord for PrefixComponent<'a> {
        fn cmp(&self, other: &PrefixComponent<'a>) -> crate::cmp::Ordering {
            crate::cmp::Ord::cmp(&self.kind(), &other.kind())
        }
    }
    impl<'a> crate::hash::Hash for PrefixComponent<'a> {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            crate::hash::Hash::hash(&self.kind(), state);
        }
    }

    impl<'a> PrefixComponent<'a> {
        pub fn kind(&self) -> Prefix<'a> {
            let s = self.raw.to_str().unwrap_or("");
            if let Some(rest) = s.strip_prefix("\\\\?\\") {
                if let Some(unc) = rest.strip_prefix("UNC\\") {
                    if let Some((srv, sh)) = unc.split_once('\\') {
                        return Prefix::VerbatimUNC(OsStr::new(srv), OsStr::new(sh));
                    }
                    return Prefix::VerbatimUNC(OsStr::new(unc), OsStr::new(""));
                }
                let b = rest.as_bytes();
                if b.len() >= 2 && b[1] == b':' {
                    return Prefix::VerbatimDisk(b[0].to_ascii_uppercase());
                }
                return Prefix::Verbatim(OsStr::new(rest));
            }
            if let Some(rest) = s.strip_prefix("\\\\.\\") {
                return Prefix::DeviceNS(OsStr::new(rest));
            }
            if let Some(rest) = s.strip_prefix("\\\\") {
                if let Some((srv, sh)) = rest.split_once('\\') {
                    return Prefix::UNC(OsStr::new(srv), OsStr::new(sh));
                }
                return Prefix::UNC(OsStr::new(rest), OsStr::new(""));
            }
            let b = s.as_bytes();
            if b.len() >= 2 && b[1] == b':' {
                return Prefix::Disk(b[0].to_ascii_uppercase());
            }
            Prefix::Verbatim(self.raw)
        }

        pub fn as_os_str(&self) -> &'a OsStr {
            self.raw
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
    pub enum Component<'a> {
        Prefix(PrefixComponent<'a>),
        RootDir,
        CurDir,
        ParentDir,
        Normal(&'a OsStr),
    }

    impl<'a> crate::convert::AsRef<OsStr> for Component<'a> {
        fn as_ref(&self) -> &OsStr {
            self.as_os_str()
        }
    }

    impl<'a> crate::convert::AsRef<Path> for Component<'a> {
        fn as_ref(&self) -> &Path {
            Path::new(self.as_os_str())
        }
    }

    impl<'a> Component<'a> {
        pub fn as_os_str(&self) -> &'a OsStr {
            match self {
                Component::Prefix(p) => p.as_os_str(),
                Component::RootDir => {
                    #[cfg(windows)]
                    { OsStr::from_str("\\") }
                    #[cfg(not(windows))]
                    { OsStr::from_str("/") }
                }
                Component::CurDir => OsStr::from_str("."),
                Component::ParentDir => OsStr::from_str(".."),
                Component::Normal(s) => *s,
            }
        }
    }

    #[derive(Clone)]
    pub struct Components<'a> {
        path: &'a str,
        front_prefix: Option<&'a str>,
        front_root: bool,
        has_root: bool,
        front_cur: bool,
    }

    #[inline]
    fn __is_sep(b: u8) -> bool {
        #[cfg(windows)]
        { b == b'/' || b == b'\\' }
        #[cfg(not(windows))]
        { b == b'/' }
    }

    fn __win_prefix_len(bs: &[u8]) -> usize {
        #[cfg(windows)]
        {
            // Verbatim `\\?\...` or DeviceNS `\\.\...`
            if bs.len() >= 4 && bs[0] == b'\\' && bs[1] == b'\\' && (bs[2] == b'?' || bs[2] == b'.') && bs[3] == b'\\' {
                if bs[2] == b'?' {
                    if bs.len() >= 8
                        && (bs[4] == b'U' || bs[4] == b'u')
                        && (bs[5] == b'N' || bs[5] == b'n')
                        && (bs[6] == b'C' || bs[6] == b'c')
                        && bs[7] == b'\\'
                    {
                        let mut i = 8;
                        while i < bs.len() && bs[i] != b'\\' { i += 1; }
                        if i < bs.len() && bs[i] == b'\\' {
                            i += 1;
                            while i < bs.len() && bs[i] != b'\\' { i += 1; }
                        }
                        return i;
                    }
                    if bs.len() >= 6
                        && ((bs[4] >= b'A' && bs[4] <= b'Z') || (bs[4] >= b'a' && bs[4] <= b'z'))
                        && bs[5] == b':'
                    {
                        return 6;
                    }
                }
                let mut i = 4;
                while i < bs.len() && bs[i] != b'\\' { i += 1; }
                return i;
            }
            // UNC `\\server\share`
            if bs.len() >= 2 && __is_sep(bs[0]) && __is_sep(bs[1]) {
                let mut i = 2;
                while i < bs.len() && !__is_sep(bs[i]) { i += 1; }
                if i < bs.len() && __is_sep(bs[i]) {
                    i += 1;
                    while i < bs.len() && !__is_sep(bs[i]) { i += 1; }
                }
                return i;
            }
            // Drive `C:`
            if bs.len() >= 2
                && ((bs[0] >= b'A' && bs[0] <= b'Z') || (bs[0] >= b'a' && bs[0] <= b'z'))
                && bs[1] == b':'
            {
                return 2;
            }
            0
        }
        #[cfg(not(windows))]
        {
            let _ = bs;
            0
        }
    }

    #[inline]
    fn __win_root_len(bs: &[u8]) -> usize {
        #[cfg(windows)]
        {
            if bs.len() >= 3
                && ((bs[0] >= b'A' && bs[0] <= b'Z') || (bs[0] >= b'a' && bs[0] <= b'z'))
                && bs[1] == b':'
                && __is_sep(bs[2])
            {
                return 3;
            }
            if bs.len() >= 2 && __is_sep(bs[0]) && __is_sep(bs[1]) {
                return 2;
            }
            if !bs.is_empty() && __is_sep(bs[0]) {
                return 1;
            }
            0
        }
        #[cfg(not(windows))]
        {
            if !bs.is_empty() && bs[0] == b'/' { 1 } else { 0 }
        }
    }

    impl<'a> Components<'a> {
        pub fn as_path(&self) -> &'a Path {
            Path::from_str(self.path)
        }
    }

    impl<'a> crate::iter::Iterator for Components<'a> {
        type Item = Component<'a>;
        fn next(&mut self) -> Option<Component<'a>> {
            if let Option::Some(p) = self.front_prefix {
                self.front_prefix = Option::None;
                return Option::Some(Component::Prefix(PrefixComponent {
                    raw: OsStr::from_str(p),
                }));
            }
            if self.front_root {
                self.front_root = false;
                return Option::Some(Component::RootDir);
            }
            if self.front_cur {
                self.front_cur = false;
                return Option::Some(Component::CurDir);
            }
            loop {
                let bs = self.path.as_bytes();
                let mut i: usize = 0;
                while i < bs.len() && __is_sep(bs[i]) {
                    i += 1;
                }
                self.path = &self.path[i..];
                if self.path.is_empty() {
                    return Option::None;
                }
                let bs = self.path.as_bytes();
                let mut end: usize = 0;
                while end < bs.len() && !__is_sep(bs[end]) {
                    end += 1;
                }
                let seg = &self.path[..end];
                self.path = &self.path[end..];
                if seg == "." {
                    continue;
                }
                if seg == ".." {
                    return Option::Some(Component::ParentDir);
                }
                return Option::Some(Component::Normal(OsStr::from_str(seg)));
            }
        }
    }

    impl<'a> crate::iter::DoubleEndedIterator for Components<'a> {
        fn next_back(&mut self) -> Option<Component<'a>> {
            loop {
                let bs = self.path.as_bytes();
                let mut end = bs.len();
                while end > 0 && __is_sep(bs[end - 1]) {
                    end -= 1;
                }
                self.path = &self.path[..end];
                if self.path.is_empty() {
                    if self.front_cur {
                        self.front_cur = false;
                        return Option::Some(Component::CurDir);
                    }
                    if self.front_root {
                        self.front_root = false;
                        return Option::Some(Component::RootDir);
                    }
                    if let Option::Some(p) = self.front_prefix {
                        self.front_prefix = Option::None;
                        return Option::Some(Component::Prefix(PrefixComponent {
                            raw: OsStr::from_str(p),
                        }));
                    }
                    return Option::None;
                }
                let bs = self.path.as_bytes();
                let mut start = bs.len();
                while start > 0 && !__is_sep(bs[start - 1]) {
                    start -= 1;
                }
                let seg = &self.path[start..];
                self.path = &self.path[..start];
                if seg == "." {
                    continue;
                }
                if seg == ".." {
                    return Option::Some(Component::ParentDir);
                }
                return Option::Some(Component::Normal(OsStr::from_str(seg)));
            }
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct StripPrefixError {
        _priv: (),
    }
    impl crate::fmt::Display for StripPrefixError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("prefix not found")
        }
    }
    impl crate::error::Error for StripPrefixError {}

    impl<'a> crate::convert::AsRef<Path> for Components<'a> {
        fn as_ref(&self) -> &Path {
            self.as_path()
        }
    }
    impl<'a> crate::convert::AsRef<OsStr> for Components<'a> {
        fn as_ref(&self) -> &OsStr {
            self.as_path().as_os_str()
        }
    }

    #[derive(Copy, Clone, Debug)]
    pub struct Ancestors<'a> {
        next: Option<&'a Path>,
    }
    impl<'a> crate::iter::Iterator for Ancestors<'a> {
        type Item = &'a Path;
        fn next(&mut self) -> Option<&'a Path> {
            let cur = self.next?;
            self.next = cur.parent();
            Option::Some(cur)
        }
    }
    impl<'a> crate::iter::FusedIterator for Ancestors<'a> {}

    #[derive(Clone, Debug)]
    pub struct Iter<'a> {
        inner: Components<'a>,
    }
    impl<'a> Iter<'a> {
        pub fn as_path(&self) -> &'a Path {
            self.inner.as_path()
        }
    }
    impl<'a> crate::iter::Iterator for Iter<'a> {
        type Item = &'a OsStr;
        fn next(&mut self) -> Option<&'a OsStr> {
            match self.inner.next() {
                Option::Some(c) => Option::Some(c.as_os_str()),
                Option::None => Option::None,
            }
        }
    }
    impl<'a> crate::iter::DoubleEndedIterator for Iter<'a> {
        fn next_back(&mut self) -> Option<&'a OsStr> {
            match self.inner.next_back() {
                Option::Some(c) => Option::Some(c.as_os_str()),
                Option::None => Option::None,
            }
        }
    }
    impl<'a> crate::iter::FusedIterator for Iter<'a> {}
    impl<'a> crate::convert::AsRef<Path> for Iter<'a> {
        fn as_ref(&self) -> &Path {
            self.as_path()
        }
    }
    impl<'a> crate::convert::AsRef<OsStr> for Iter<'a> {
        fn as_ref(&self) -> &OsStr {
            self.as_path().as_os_str()
        }
    }

    impl Path {
        pub fn new<S: crate::convert::AsRef<OsStr>>(s: &S) -> &Path {
            unsafe {
                crate::mem::transmute::<&OsStr, &Path>(
                    <S as crate::convert::AsRef<OsStr>>::as_ref(s),
                )
            }
        }
        pub fn from_str(s: &str) -> &Path {
            unsafe { crate::mem::transmute::<&str, &Path>(s) }
        }
        pub fn as_os_str(&self) -> &OsStr {
            unsafe { crate::mem::transmute::<&Path, &OsStr>(self) }
        }
        pub fn as_str(&self) -> &str {
            unsafe { crate::mem::transmute::<&Path, &str>(self) }
        }
        pub fn is_empty(&self) -> bool {
            self.as_os_str().is_empty()
        }
        pub fn to_str(&self) -> Option<&str> {
            self.as_os_str().to_str()
        }
        pub fn to_string_lossy(&self) -> crate::borrow::Cow<str> {
            self.as_os_str().to_string_lossy()
        }
        pub fn to_path_buf(&self) -> PathBuf {
            PathBuf { inner: String::from(self.as_str()) }
        }
        pub fn iter(&self) -> Iter<'_> {
            Iter { inner: self.components() }
        }
        pub fn is_absolute(&self) -> bool {
            #[cfg(windows)]
            {
                let bs = self.as_str().as_bytes();
                if bs.len() >= 3
                    && ((bs[0] >= b'A' && bs[0] <= b'Z') || (bs[0] >= b'a' && bs[0] <= b'z'))
                    && bs[1] == b':'
                    && __is_sep(bs[2])
                {
                    return true;
                }
                if bs.len() >= 2 && __is_sep(bs[0]) && __is_sep(bs[1]) {
                    return true;
                }
                false
            }
            #[cfg(not(windows))]
            {
                self.as_str().starts_with("/")
            }
        }
        pub fn has_root(&self) -> bool {
            #[cfg(windows)]
            {
                __win_root_len(self.as_str().as_bytes()) > 0
            }
            #[cfg(not(windows))]
            {
                self.as_str().starts_with("/")
            }
        }
        pub fn is_relative(&self) -> bool {
            !self.is_absolute()
        }
        pub fn parent(&self) -> Option<&Path> {
            let bs = self.as_os_str().as_encoded_bytes();
            let root = __win_root_len(bs).max(__win_prefix_len(bs));
            let mut end = bs.len();
            while end > root.max(1) && __is_sep(bs[end - 1]) {
                end -= 1;
            }
            if end == 0 || (root > 0 && end <= root) {
                return Option::None;
            }
            let mut i = end;
            while i > root {
                i -= 1;
                if __is_sep(bs[i]) {
                    let p = if i == 0 { &bs[..1] } else { &bs[..i] };
                    return Option::Some(unsafe { crate::mem::transmute::<&[u8], &Path>(p) });
                }
            }
            if root > 0 {
                return Option::Some(unsafe { crate::mem::transmute::<&[u8], &Path>(&bs[..root]) });
            }
            Option::Some(Path::from_str(""))
        }
        pub fn file_name(&self) -> Option<&OsStr> {
            let bs = self.as_os_str().as_encoded_bytes();
            let root = __win_root_len(bs).max(__win_prefix_len(bs));
            let mut end = bs.len();
            loop {
                while end > root && __is_sep(bs[end - 1]) {
                    end -= 1;
                }
                if end <= root {
                    return Option::None;
                }
                let mut start = end;
                while start > root && !__is_sep(bs[start - 1]) {
                    start -= 1;
                }
                let comp = &bs[start..end];
                if comp.len() == 1 && comp[0] == b'.' {
                    end = start;
                    continue;
                }
                if comp.len() == 2 && comp[0] == b'.' && comp[1] == b'.' {
                    return Option::None;
                }
                return Option::Some(unsafe { crate::mem::transmute::<&[u8], &OsStr>(comp) });
            }
        }
        pub fn extension(&self) -> Option<&OsStr> {
            let bs = self.file_name()?.as_encoded_bytes();
            let mut i = bs.len();
            while i > 0 {
                i -= 1;
                if bs[i] == b'.' {
                    if i == 0 { return Option::None; }
                    return Option::Some(unsafe { crate::mem::transmute::<&[u8], &OsStr>(&bs[i + 1..]) });
                }
            }
            Option::None
        }
        pub fn file_stem(&self) -> Option<&OsStr> {
            let fname = self.file_name()?;
            let bs = fname.as_encoded_bytes();
            let mut i = bs.len();
            while i > 0 {
                i -= 1;
                if bs[i] == b'.' {
                    if i == 0 { return Option::Some(fname); }
                    return Option::Some(unsafe { crate::mem::transmute::<&[u8], &OsStr>(&bs[..i]) });
                }
            }
            Option::Some(fname)
        }
        pub fn join<P: crate::convert::AsRef<Path>>(&self, path: P) -> PathBuf {
            let mut buf = self.to_path_buf();
            buf.push(path);
            buf
        }
        pub fn with_extension<S: crate::convert::AsRef<OsStr>>(&self, extension: S) -> PathBuf {
            let mut buf = self.to_path_buf();
            let _ = buf.set_extension(extension);
            buf
        }
        pub fn with_added_extension<S: crate::convert::AsRef<OsStr>>(&self, extension: S) -> PathBuf {
            let ext = <S as crate::convert::AsRef<OsStr>>::as_ref(&extension).to_str().unwrap_or("");
            let mut s = crate::string::String::from(self.as_str());
            if !ext.is_empty() && !s.is_empty() {
                s.push('.');
                s.push_str(ext);
            }
            PathBuf::from(s)
        }
        pub fn display(&self) -> Display {
            Display { path: self }
        }
        pub fn exists(&self) -> bool {
            crate::fs::exists(self)
        }
        pub fn try_exists(&self) -> crate::io::Result<bool> {
            match crate::fs::metadata(self) {
                crate::result::Result::Ok(_) => crate::result::Result::Ok(true),
                crate::result::Result::Err(e) => {
                    if e.kind() == crate::io::ErrorKind::NotFound {
                        crate::result::Result::Ok(false)
                    } else {
                        crate::result::Result::Err(e)
                    }
                }
            }
        }
        pub fn is_dir(&self) -> bool {
            match crate::fs::metadata(self) {
                crate::result::Result::Ok(m) => m.is_dir(),
                crate::result::Result::Err(_) => false,
            }
        }
        pub fn is_file(&self) -> bool {
            match crate::fs::metadata(self) {
                crate::result::Result::Ok(m) => m.is_file(),
                crate::result::Result::Err(_) => false,
            }
        }
        pub fn is_symlink(&self) -> bool {
            match crate::fs::symlink_metadata(self) {
                crate::result::Result::Ok(m) => m.is_symlink(),
                crate::result::Result::Err(_) => false,
            }
        }
        pub fn read_dir(&self) -> crate::io::Result<crate::fs::ReadDir> {
            crate::fs::read_dir(self)
        }
        pub fn read_link(&self) -> crate::io::Result<PathBuf> {
            crate::fs::read_link(self)
        }
        pub fn canonicalize(&self) -> crate::io::Result<PathBuf> {
            crate::fs::canonicalize(self)
        }
        pub fn ancestors(&self) -> Ancestors<'_> {
            Ancestors { next: Option::Some(self) }
        }
        pub fn components(&self) -> Components<'_> {
            let s = self.as_str();
            let bs = s.as_bytes();
            let plen = __win_prefix_len(bs);
            let front_prefix = if plen > 0 {
                Option::Some(&s[..plen])
            } else {
                Option::None
            };
            let has_root = plen < bs.len() && __is_sep(bs[plen]);
            let mut rest = &s[plen..];
            if has_root {
                let mut i: usize = plen;
                while i < bs.len() && __is_sep(bs[i]) {
                    i += 1;
                }
                rest = &s[i..];
            }
            let front_cur = front_prefix.is_none()
                && !has_root
                && (rest == "."
                    || rest.starts_with("./")
                    || (cfg!(windows) && rest.starts_with(".\\")));
            if front_cur {
                rest = if rest.len() > 1 { &rest[2..] } else { "" };
            }
            Components {
                path: rest,
                front_prefix,
                front_root: has_root,
                has_root,
                front_cur,
            }
        }
        pub fn strip_prefix<P: crate::convert::AsRef<Path>>(&self, base: P) -> crate::result::Result<&Path, StripPrefixError> {
            let b_str = <P as crate::convert::AsRef<Path>>::as_ref(&base).as_str();
            let s = self.as_str();
            let mut b_trim = b_str;
            while b_trim.len() > 1 && __is_sep(b_trim.as_bytes()[b_trim.len() - 1]) {
                b_trim = &b_trim[..b_trim.len() - 1];
            }
            if b_trim.is_empty() {
                return crate::result::Result::Ok(self);
            }
            if s == b_trim {
                return crate::result::Result::Ok(Path::new(""));
            }
            if b_trim == "/" || (cfg!(windows) && b_trim == "\\") {
                if !s.is_empty() && __is_sep(s.as_bytes()[0]) {
                    let mut rest = &s[1..];
                    while !rest.is_empty() && __is_sep(rest.as_bytes()[0]) {
                        rest = &rest[1..];
                    }
                    return crate::result::Result::Ok(Path::new(rest));
                }
                return crate::result::Result::Err(StripPrefixError { _priv: () });
            }
            if s.starts_with(b_trim) {
                let tail = &s[b_trim.len()..];
                if !tail.is_empty() && __is_sep(tail.as_bytes()[0]) {
                    let mut rest = &tail[1..];
                    while !rest.is_empty() && __is_sep(rest.as_bytes()[0]) {
                        rest = &rest[1..];
                    }
                    return crate::result::Result::Ok(Path::new(rest));
                }
            }
            crate::result::Result::Err(StripPrefixError { _priv: () })
        }
        pub fn with_file_name<S: crate::convert::AsRef<OsStr>>(&self, file_name: S) -> PathBuf {
            let mut pb = self.to_path_buf();
            pb.set_file_name(file_name);
            pb
        }
        pub fn starts_with<P: crate::convert::AsRef<Path>>(&self, base: P) -> bool {
            let mut a = self.components();
            let mut b = <P as crate::convert::AsRef<Path>>::as_ref(&base).components();
            loop {
                match b.next() {
                    Option::None => return true,
                    Option::Some(bc) => match a.next() {
                        Option::Some(ac) if ac == bc => {}
                        _ => return false,
                    },
                }
            }
        }
        pub fn ends_with<P: crate::convert::AsRef<Path>>(&self, child: P) -> bool {
            let mut a = self.components();
            let mut b = <P as crate::convert::AsRef<Path>>::as_ref(&child).components();
            loop {
                match b.next_back() {
                    Option::None => return true,
                    Option::Some(bc) => match a.next_back() {
                        Option::Some(ac) if ac == bc => {}
                        _ => return false,
                    },
                }
            }
        }
        pub fn metadata(&self) -> crate::io::Result<crate::fs::Metadata> {
            crate::fs::metadata(self)
        }
        pub fn symlink_metadata(&self) -> crate::io::Result<crate::fs::Metadata> {
            crate::fs::symlink_metadata(self)
        }
    }

    impl crate::cmp::PartialEq for Path {
        fn eq(&self, other: &Path) -> bool {
            let mut a = self.components();
            let mut b = other.components();
            loop {
                match (a.next(), b.next()) {
                    (Option::None, Option::None) => return true,
                    (Option::Some(ac), Option::Some(bc)) if ac == bc => {}
                    _ => return false,
                }
            }
        }
    }
    impl crate::cmp::Eq for Path {}
    impl crate::cmp::PartialOrd for Path {
        fn partial_cmp(&self, other: &Path) -> Option<crate::cmp::Ordering> {
            Option::Some(crate::cmp::Ord::cmp(self, other))
        }
    }
    impl crate::cmp::Ord for Path {
        fn cmp(&self, other: &Path) -> crate::cmp::Ordering {
            let mut a = self.components();
            let mut b = other.components();
            loop {
                match (a.next(), b.next()) {
                    (Option::None, Option::None) => return crate::cmp::Ordering::Equal,
                    (Option::None, Option::Some(_)) => return crate::cmp::Ordering::Less,
                    (Option::Some(_), Option::None) => return crate::cmp::Ordering::Greater,
                    (Option::Some(ac), Option::Some(bc)) => {
                        let ord = crate::cmp::Ord::cmp(&ac, &bc);
                        if ord != crate::cmp::Ordering::Equal {
                            return ord;
                        }
                    }
                }
            }
        }
    }
    impl crate::hash::Hash for Path {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            for c in self.components() {
                crate::hash::Hash::hash(&c, state);
            }
            crate::hash::Hash::hash(&0xffu8, state);
        }
    }
    impl crate::fmt::Debug for Path {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(&self.as_str(), f)
        }
    }
    impl crate::borrow::ToOwned for Path {
        type Owned = PathBuf;
        fn to_owned(&self) -> PathBuf { self.to_path_buf() }
    }
    impl crate::convert::AsRef<Path> for Path {
        fn as_ref(&self) -> &Path { self }
    }
    impl<'a> crate::iter::IntoIterator for &'a Path {
        type Item = &'a OsStr;
        type IntoIter = Iter<'a>;
        fn into_iter(self) -> Iter<'a> { self.iter() }
    }
    impl crate::convert::AsRef<Path> for &Path {
        fn as_ref(&self) -> &Path { *self }
    }
    impl crate::convert::AsRef<Path> for str {
        fn as_ref(&self) -> &Path { Path::from_str(self) }
    }
    impl crate::convert::AsRef<Path> for &str {
        fn as_ref(&self) -> &Path { Path::from_str(*self) }
    }
    impl crate::convert::AsRef<Path> for &&str {
        fn as_ref(&self) -> &Path { Path::from_str(**self) }
    }
    impl crate::convert::AsRef<Path> for String {
        fn as_ref(&self) -> &Path { Path::from_str(self.as_str()) }
    }
    impl crate::convert::AsRef<Path> for &String {
        fn as_ref(&self) -> &Path { Path::from_str((*self).as_str()) }
    }
    impl crate::convert::AsRef<Path> for OsStr {
        fn as_ref(&self) -> &Path { Path::new(&self) }
    }
    impl crate::convert::AsRef<Path> for &OsStr {
        fn as_ref(&self) -> &Path { Path::new(*self) }
    }
    impl crate::convert::AsRef<Path> for OsString {
        fn as_ref(&self) -> &Path { Path::from_str(self.inner.as_str()) }
    }
    impl crate::convert::AsRef<Path> for &OsString {
        fn as_ref(&self) -> &Path { Path::from_str((*self).inner.as_str()) }
    }
    impl crate::convert::AsRef<Path> for &&OsString {
        fn as_ref(&self) -> &Path { Path::from_str((**self).inner.as_str()) }
    }
    impl crate::convert::AsRef<Path> for crate::borrow::Cow<OsStr> {
        fn as_ref(&self) -> &Path {
            let s: &OsStr = match self {
                crate::borrow::Cow::Borrowed(b) => b,
                crate::borrow::Cow::Owned(o) => o.as_os_str(),
            };
            Path::new(&s)
        }
    }
    impl crate::convert::AsRef<Path> for crate::borrow::Cow<Path> {
        fn as_ref(&self) -> &Path {
            match self {
                crate::borrow::Cow::Borrowed(b) => b,
                crate::borrow::Cow::Owned(o) => o.as_path(),
            }
        }
    }
    impl crate::convert::AsRef<Path> for crate::borrow::Cow<str> {
        fn as_ref(&self) -> &Path {
            let s: &str = match self {
                crate::borrow::Cow::Borrowed(b) => b,
                crate::borrow::Cow::Owned(o) => o.as_str(),
            };
            Path::from_str(s)
        }
    }

    #[repr(transparent)]
    #[derive(Clone, Default)]
    pub struct PathBuf {
        pub inner: String,
    }
    impl crate::cmp::PartialEq for PathBuf {
        fn eq(&self, other: &PathBuf) -> bool { self.as_path() == other.as_path() }
    }
    impl crate::cmp::Eq for PathBuf {}
    impl crate::cmp::PartialOrd for PathBuf {
        fn partial_cmp(&self, other: &PathBuf) -> Option<crate::cmp::Ordering> {
            Option::Some(crate::cmp::Ord::cmp(self, other))
        }
    }
    impl crate::cmp::Ord for PathBuf {
        fn cmp(&self, other: &PathBuf) -> crate::cmp::Ordering {
            crate::cmp::Ord::cmp(self.as_path(), other.as_path())
        }
    }
    impl crate::hash::Hash for PathBuf {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            crate::hash::Hash::hash(self.as_path(), state);
        }
    }
    impl PathBuf {
        pub fn new() -> PathBuf { PathBuf { inner: String::new() } }
        pub fn with_capacity(capacity: usize) -> PathBuf {
            PathBuf { inner: String::with_capacity(capacity) }
        }
        pub fn clear(&mut self) {
            self.inner.clear();
        }
        pub fn as_path(&self) -> &Path { Path::from_str(self.inner.as_str()) }
        pub fn as_mut_os_string(&mut self) -> &mut OsString {
            unsafe { &mut *(self as *mut PathBuf as *mut OsString) }
        }
        pub fn push<P: crate::convert::AsRef<Path>>(&mut self, path: P) {
            let other_p = <P as crate::convert::AsRef<Path>>::as_ref(&path);
            let other = other_p.as_str();
            let other_bs = other.as_bytes();
            let other_plen = __win_prefix_len(other_bs);
            if other_p.is_absolute() || other_plen > 0 {
                self.inner = String::from(other);
            } else if !other_bs.is_empty() && __is_sep(other_bs[0]) {
                let cur_plen = __win_prefix_len(self.inner.as_str().as_bytes());
                if cur_plen > 0 {
                    self.inner.truncate(cur_plen);
                    self.inner.push_str(other);
                } else {
                    self.inner = String::from(other);
                }
            } else {
                let cur_bs = self.inner.as_str().as_bytes();
                let is_bare_drive = cfg!(windows) && cur_bs.len() == 2 && cur_bs[1] == b':';
                if !cur_bs.is_empty() && !is_bare_drive && !__is_sep(cur_bs[cur_bs.len() - 1]) {
                    #[cfg(windows)]
                    self.inner.push('\\');
                    #[cfg(not(windows))]
                    self.inner.push('/');
                }
                self.inner.push_str(other);
            }
        }
        pub fn pop(&mut self) -> bool {
            match self.as_path().parent() {
                Option::Some(p) => {
                    let next = String::from(p.as_str());
                    self.inner = next;
                    true
                }
                Option::None => false,
            }
        }
        pub fn set_file_name<S: crate::convert::AsRef<OsStr>>(&mut self, file_name: S) {
            if self.as_path().file_name().is_some() {
                let _ = self.pop();
            }
            let os = <S as crate::convert::AsRef<OsStr>>::as_ref(&file_name);
            self.push(os.to_str().unwrap_or(""));
        }
        pub fn set_extension<S: crate::convert::AsRef<OsStr>>(&mut self, extension: S) -> bool {
            let ext = <S as crate::convert::AsRef<OsStr>>::as_ref(&extension);
            let ext_bytes = ext.as_encoded_bytes();
            let s = self.inner.as_str();
            let bs = s.as_bytes();
            let mut dot: Option<usize> = Option::None;
            let mut i = bs.len();
            while i > 0 {
                i -= 1;
                if __is_sep(bs[i]) { break; }
                if bs[i] == b'.' {
                    dot = Option::Some(i);
                    break;
                }
            }
            if let Option::Some(d) = dot {
                self.inner.truncate(d);
            }
            if !ext_bytes.is_empty() {
                self.inner.push('.');
                self.inner.push_str(unsafe { crate::str::from_utf8_unchecked(ext_bytes) });
            }
            true
        }
        pub fn into_os_string(self) -> OsString { OsString { inner: self.inner } }
        pub fn into_boxed_path(self) -> crate::boxed::Box<Path> {
            <crate::boxed::Box<Path> as crate::convert::From<&Path>>::from(self.as_path())
        }
    }
    impl crate::boxed::Box<Path> {
        pub fn into_path_buf(self) -> PathBuf {
            self.to_path_buf()
        }
    }
    impl crate::ops::Deref for PathBuf {
        type Target = Path;
        fn deref(&self) -> &Path { self.as_path() }
    }
    impl crate::borrow::Borrow<Path> for PathBuf {
        fn borrow(&self) -> &Path { self.as_path() }
    }
    impl crate::convert::AsRef<Path> for PathBuf {
        fn as_ref(&self) -> &Path { self.as_path() }
    }
    impl crate::convert::AsRef<OsStr> for PathBuf {
        fn as_ref(&self) -> &OsStr { self.as_path().as_os_str() }
    }
    impl crate::convert::AsRef<OsStr> for &PathBuf {
        fn as_ref(&self) -> &OsStr { self.as_path().as_os_str() }
    }
    impl crate::convert::AsRef<OsStr> for &&PathBuf {
        fn as_ref(&self) -> &OsStr { (*self).as_path().as_os_str() }
    }
    impl crate::convert::AsRef<OsStr> for Path {
        fn as_ref(&self) -> &OsStr { self.as_os_str() }
    }
    impl crate::convert::AsRef<OsStr> for &Path {
        fn as_ref(&self) -> &OsStr { self.as_os_str() }
    }
    impl crate::convert::AsRef<OsStr> for &&Path {
        fn as_ref(&self) -> &OsStr { (*self).as_os_str() }
    }
    impl crate::convert::From<String> for PathBuf {
        fn from(s: String) -> PathBuf { PathBuf { inner: s } }
    }
    impl crate::convert::From<&str> for PathBuf {
        fn from(s: &str) -> PathBuf { PathBuf { inner: String::from(s) } }
    }
    impl crate::str::FromStr for PathBuf {
        type Err = crate::convert::Infallible;
        fn from_str(s: &str) -> Result<PathBuf, crate::convert::Infallible> {
            Result::Ok(PathBuf { inner: String::from(s) })
        }
    }
    impl crate::str::FromStr for OsString {
        type Err = crate::convert::Infallible;
        fn from_str(s: &str) -> Result<OsString, crate::convert::Infallible> {
            Result::Ok(OsString { inner: String::from(s) })
        }
    }
    impl crate::convert::From<OsString> for PathBuf {
        fn from(s: OsString) -> PathBuf { PathBuf { inner: s.inner } }
    }
    impl crate::convert::From<&OsStr> for PathBuf {
        fn from(s: &OsStr) -> PathBuf { PathBuf { inner: s.to_os_string().inner } }
    }
    impl crate::convert::From<&Path> for PathBuf {
        fn from(p: &Path) -> PathBuf { p.to_path_buf() }
    }
    impl crate::convert::From<&PathBuf> for PathBuf {
        fn from(p: &PathBuf) -> PathBuf { p.clone() }
    }
    impl crate::convert::From<crate::sync::Arc<OsStr>> for PathBuf {
        fn from(s: crate::sync::Arc<OsStr>) -> PathBuf {
            PathBuf { inner: (*s).to_os_string().inner }
        }
    }
    impl crate::convert::From<&crate::sync::Arc<OsStr>> for PathBuf {
        fn from(s: &crate::sync::Arc<OsStr>) -> PathBuf {
            PathBuf { inner: (**s).to_os_string().inner }
        }
    }
    impl<T: crate::convert::AsRef<OsStr> + ?Sized> crate::convert::From<&T> for PathBuf {
        fn from(s: &T) -> PathBuf {
            let os = <T as crate::convert::AsRef<OsStr>>::as_ref(s);
            PathBuf { inner: os.to_os_string().inner }
        }
    }
    impl crate::convert::AsRef<Path> for crate::borrow::Cow<Path> {
        fn as_ref(&self) -> &Path {
            match self {
                crate::borrow::Cow::Borrowed(p) => p,
                crate::borrow::Cow::Owned(p) => p.as_path(),
            }
        }
    }
    impl crate::convert::AsRef<OsStr> for crate::borrow::Cow<Path> {
        fn as_ref(&self) -> &OsStr {
            match self {
                crate::borrow::Cow::Borrowed(p) => p.as_os_str(),
                crate::borrow::Cow::Owned(p) => p.as_os_str(),
            }
        }
    }
    impl crate::convert::From<&Path> for crate::boxed::Box<Path> {
        fn from(p: &Path) -> crate::boxed::Box<Path> {
            let bs = p.as_str().as_bytes();
            let len = bs.len();
            let raw = unsafe { crate::alloc::malloc(if len == 0 { 1 } else { len }) };
            unsafe {
                if len > 0 {
                    crate::alloc::memcpy(raw, bs.as_ptr(), len);
                }
                let fat = crate::ptr::slice_from_raw_parts_mut(raw, len);
                crate::boxed::Box { __ptr: crate::mem::transmute::<*mut [u8], *mut Path>(fat) }
            }
        }
    }
    impl crate::convert::From<PathBuf> for crate::boxed::Box<Path> {
        fn from(p: PathBuf) -> crate::boxed::Box<Path> {
            <crate::boxed::Box<Path> as crate::convert::From<&Path>>::from(p.as_path())
        }
    }
    impl crate::default::Default for &Path {
        fn default() -> &'static Path { Path::new("") }
    }
    impl crate::cmp::PartialEq<Path> for PathBuf {
        fn eq(&self, other: &Path) -> bool { self.as_path() == other }
    }
    impl crate::cmp::PartialEq<&Path> for PathBuf {
        fn eq(&self, other: &&Path) -> bool { self.as_path() == *other }
    }
    impl crate::cmp::PartialEq<PathBuf> for Path {
        fn eq(&self, other: &PathBuf) -> bool { self == other.as_path() }
    }
    impl crate::cmp::PartialEq<PathBuf> for &Path {
        fn eq(&self, other: &PathBuf) -> bool { *self == other.as_path() }
    }
    impl crate::cmp::PartialEq<OsStr> for PathBuf {
        fn eq(&self, other: &OsStr) -> bool { self.as_path() == Path::new(other) }
    }
    impl crate::cmp::PartialEq<&OsStr> for PathBuf {
        fn eq(&self, other: &&OsStr) -> bool { self.as_path() == Path::new(*other) }
    }
    impl crate::cmp::PartialEq<OsString> for PathBuf {
        fn eq(&self, other: &OsString) -> bool { self.as_path() == Path::new(other.as_os_str()) }
    }
    impl crate::cmp::PartialEq<PathBuf> for OsStr {
        fn eq(&self, other: &PathBuf) -> bool { Path::new(self) == other.as_path() }
    }
    impl crate::cmp::PartialEq<PathBuf> for &OsStr {
        fn eq(&self, other: &PathBuf) -> bool { Path::new(*self) == other.as_path() }
    }
    impl crate::cmp::PartialEq<PathBuf> for OsString {
        fn eq(&self, other: &PathBuf) -> bool { Path::new(self.as_os_str()) == other.as_path() }
    }
    impl crate::cmp::PartialEq<OsStr> for Path {
        fn eq(&self, other: &OsStr) -> bool { self == Path::new(other) }
    }
    impl crate::cmp::PartialEq<&OsStr> for Path {
        fn eq(&self, other: &&OsStr) -> bool { self == Path::new(*other) }
    }
    impl crate::cmp::PartialEq<OsString> for Path {
        fn eq(&self, other: &OsString) -> bool { self == Path::new(other.as_os_str()) }
    }
    impl crate::cmp::PartialEq<Path> for OsStr {
        fn eq(&self, other: &Path) -> bool { Path::new(self) == other }
    }
    impl crate::cmp::PartialEq<Path> for &OsStr {
        fn eq(&self, other: &Path) -> bool { Path::new(*self) == other }
    }
    impl crate::cmp::PartialEq<Path> for OsString {
        fn eq(&self, other: &Path) -> bool { Path::new(self.as_os_str()) == other }
    }
    impl<'a> crate::cmp::PartialEq<PathBuf> for crate::borrow::Cow<'a, OsStr> {
        fn eq(&self, other: &PathBuf) -> bool { Path::new(self.as_ref()) == other.as_path() }
    }
    impl<'a> crate::cmp::PartialEq<crate::borrow::Cow<'a, OsStr>> for PathBuf {
        fn eq(&self, other: &crate::borrow::Cow<'a, OsStr>) -> bool { self.as_path() == Path::new(other.as_ref()) }
    }
    impl<'a> crate::cmp::PartialEq<Path> for crate::borrow::Cow<'a, OsStr> {
        fn eq(&self, other: &Path) -> bool { Path::new(self.as_ref()) == other }
    }
    impl<'a> crate::cmp::PartialEq<&Path> for crate::borrow::Cow<'a, OsStr> {
        fn eq(&self, other: &&Path) -> bool { Path::new(self.as_ref()) == *other }
    }
    impl<'a> crate::cmp::PartialEq<crate::borrow::Cow<'a, OsStr>> for Path {
        fn eq(&self, other: &crate::borrow::Cow<'a, OsStr>) -> bool { self == Path::new(other.as_ref()) }
    }
    impl<'a> crate::cmp::PartialEq<crate::borrow::Cow<'a, OsStr>> for &Path {
        fn eq(&self, other: &crate::borrow::Cow<'a, OsStr>) -> bool { *self == Path::new(other.as_ref()) }
    }
    impl<'a> crate::cmp::PartialEq<PathBuf> for crate::borrow::Cow<'a, Path> {
        fn eq(&self, other: &PathBuf) -> bool { self.as_ref() == other.as_path() }
    }
    impl<'a> crate::cmp::PartialEq<crate::borrow::Cow<'a, Path>> for PathBuf {
        fn eq(&self, other: &crate::borrow::Cow<'a, Path>) -> bool { self.as_path() == other.as_ref() }
    }
    impl<'a> crate::cmp::PartialEq<Path> for crate::borrow::Cow<'a, Path> {
        fn eq(&self, other: &Path) -> bool { self.as_ref() == other }
    }
    impl<'a> crate::cmp::PartialEq<&Path> for crate::borrow::Cow<'a, Path> {
        fn eq(&self, other: &&Path) -> bool { self.as_ref() == *other }
    }
    impl<'a> crate::cmp::PartialEq<crate::borrow::Cow<'a, Path>> for Path {
        fn eq(&self, other: &crate::borrow::Cow<'a, Path>) -> bool { self == other.as_ref() }
    }
    impl<'a> crate::cmp::PartialEq<crate::borrow::Cow<'a, Path>> for &Path {
        fn eq(&self, other: &crate::borrow::Cow<'a, Path>) -> bool { *self == other.as_ref() }
    }
    impl crate::default::Default for crate::borrow::Cow<Path> {
        fn default() -> crate::borrow::Cow<Path> { crate::borrow::Cow::Borrowed(Path::new("")) }
    }
    impl crate::default::Default for crate::boxed::Box<Path> {
        fn default() -> crate::boxed::Box<Path> {
            <crate::boxed::Box<Path> as crate::convert::From<&Path>>::from(Path::new(""))
        }
    }
    impl crate::clone::Clone for crate::boxed::Box<Path> {
        fn clone(&self) -> crate::boxed::Box<Path> {
            <crate::boxed::Box<Path> as crate::convert::From<&Path>>::from(&**self)
        }
    }
    impl crate::convert::From<crate::boxed::Box<Path>> for PathBuf {
        fn from(p: crate::boxed::Box<Path>) -> PathBuf { (*p).to_path_buf() }
    }
    impl crate::convert::From<crate::sync::Arc<Path>> for PathBuf {
        fn from(p: crate::sync::Arc<Path>) -> PathBuf { (*p).to_path_buf() }
    }
    impl crate::convert::From<&crate::sync::Arc<Path>> for PathBuf {
        fn from(p: &crate::sync::Arc<Path>) -> PathBuf { (**p).to_path_buf() }
    }
    impl crate::convert::From<crate::borrow::Cow<Path>> for PathBuf {
        fn from(p: crate::borrow::Cow<Path>) -> PathBuf {
            match p {
                crate::borrow::Cow::Borrowed(b) => b.to_path_buf(),
                crate::borrow::Cow::Owned(o) => o,
            }
        }
    }
    impl crate::convert::From<crate::boxed::Box<OsStr>> for PathBuf {
        fn from(s: crate::boxed::Box<OsStr>) -> PathBuf { Path::new(&*s).to_path_buf() }
    }
    impl crate::convert::From<crate::borrow::Cow<OsStr>> for PathBuf {
        fn from(s: crate::borrow::Cow<OsStr>) -> PathBuf {
            match s {
                crate::borrow::Cow::Borrowed(b) => Path::new(b).to_path_buf(),
                crate::borrow::Cow::Owned(o) => PathBuf::from(o),
            }
        }
    }
    impl crate::convert::From<crate::boxed::Box<str>> for PathBuf {
        fn from(s: crate::boxed::Box<str>) -> PathBuf { PathBuf::from(&*s) }
    }
    impl crate::convert::From<crate::borrow::Cow<str>> for PathBuf {
        fn from(s: crate::borrow::Cow<str>) -> PathBuf {
            match s {
                crate::borrow::Cow::Borrowed(b) => PathBuf::from(b),
                crate::borrow::Cow::Owned(o) => PathBuf::from(o),
            }
        }
    }
    impl<P: crate::convert::AsRef<Path>> crate::iter::FromIterator<P> for PathBuf {
        fn from_iter<I: crate::iter::IntoIterator<Item = P>>(iter: I) -> PathBuf {
            let mut buf = PathBuf::new();
            let mut it = iter.into_iter();
            while let Option::Some(p) = it.next() {
                buf.push(p);
            }
            buf
        }
    }
    impl<P: crate::convert::AsRef<Path>> crate::iter::Extend<P> for PathBuf {
        fn extend<I: crate::iter::IntoIterator<Item = P>>(&mut self, iter: I) {
            let mut it = iter.into_iter();
            while let Option::Some(p) = it.next() {
                self.push(p);
            }
        }
    }
    impl crate::convert::From<PathBuf> for OsString {
        fn from(p: PathBuf) -> OsString { p.into_os_string() }
    }
    impl crate::convert::From<&Path> for OsString {
        fn from(p: &Path) -> OsString { p.as_os_str().to_os_string() }
    }
    impl crate::convert::From<crate::boxed::Box<Path>> for OsString {
        fn from(p: crate::boxed::Box<Path>) -> OsString { (*p).as_os_str().to_os_string() }
    }
    impl crate::convert::From<crate::sync::Arc<Path>> for OsString {
        fn from(p: crate::sync::Arc<Path>) -> OsString { (*p).as_os_str().to_os_string() }
    }
    impl crate::convert::From<crate::borrow::Cow<Path>> for OsString {
        fn from(p: crate::borrow::Cow<Path>) -> OsString {
            match p {
                crate::borrow::Cow::Borrowed(b) => b.as_os_str().to_os_string(),
                crate::borrow::Cow::Owned(o) => o.into_os_string(),
            }
        }
    }
    impl<'a> crate::convert::From<&'a Path> for crate::borrow::Cow<'a, Path> {
        fn from(p: &'a Path) -> crate::borrow::Cow<'a, Path> {
            crate::borrow::Cow::Borrowed(p)
        }
    }
    impl<'a> crate::convert::From<PathBuf> for crate::borrow::Cow<'a, Path> {
        fn from(p: PathBuf) -> crate::borrow::Cow<'a, Path> {
            crate::borrow::Cow::Owned(p)
        }
    }
    impl<'a> crate::convert::From<&'a PathBuf> for crate::borrow::Cow<'a, Path> {
        fn from(p: &'a PathBuf) -> crate::borrow::Cow<'a, Path> {
            crate::borrow::Cow::Borrowed(p.as_path())
        }
    }
    impl<'a> crate::convert::From<&'a OsStr> for crate::borrow::Cow<'a, OsStr> {
        fn from(s: &'a OsStr) -> crate::borrow::Cow<'a, OsStr> {
            crate::borrow::Cow::Borrowed(s)
        }
    }
    impl<'a> crate::convert::From<OsString> for crate::borrow::Cow<'a, OsStr> {
        fn from(s: OsString) -> crate::borrow::Cow<'a, OsStr> {
            crate::borrow::Cow::Owned(s)
        }
    }
    impl<'a> crate::convert::From<&'a OsString> for crate::borrow::Cow<'a, OsStr> {
        fn from(s: &'a OsString) -> crate::borrow::Cow<'a, OsStr> {
            crate::borrow::Cow::Borrowed(s.as_os_str())
        }
    }
    impl crate::convert::From<&Path> for crate::sync::Arc<Path> {
        fn from(p: &Path) -> crate::sync::Arc<Path> {
            let bs = p.as_str().as_bytes();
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
                crate::sync::Arc { __arc_ptr: crate::mem::transmute::<*const [u8], *mut crate::sync::ArcInner<Path>>(fat) }
            }
        }
    }
    impl crate::convert::From<PathBuf> for crate::sync::Arc<Path> {
        fn from(p: PathBuf) -> crate::sync::Arc<Path> {
            <crate::sync::Arc<Path> as crate::convert::From<&Path>>::from(p.as_path())
        }
    }
    impl crate::convert::From<crate::boxed::Box<Path>> for crate::sync::Arc<Path> {
        fn from(p: crate::boxed::Box<Path>) -> crate::sync::Arc<Path> {
            <crate::sync::Arc<Path> as crate::convert::From<&Path>>::from(&*p)
        }
    }
    impl crate::convert::From<&Path> for crate::rc::Rc<Path> {
        fn from(p: &Path) -> crate::rc::Rc<Path> {
            let bs = p.as_str().as_bytes();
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
                crate::rc::Rc { __rc_ptr: crate::mem::transmute::<*const [u8], *mut crate::rc::RcInner<Path>>(fat) }
            }
        }
    }
    impl crate::convert::From<PathBuf> for crate::rc::Rc<Path> {
        fn from(p: PathBuf) -> crate::rc::Rc<Path> {
            <crate::rc::Rc<Path> as crate::convert::From<&Path>>::from(p.as_path())
        }
    }
    impl crate::convert::From<crate::boxed::Box<Path>> for crate::rc::Rc<Path> {
        fn from(p: crate::boxed::Box<Path>) -> crate::rc::Rc<Path> {
            <crate::rc::Rc<Path> as crate::convert::From<&Path>>::from(&*p)
        }
    }
    impl crate::fmt::Debug for PathBuf {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(&self.inner, f)
        }
    }

    pub fn absolute<P: crate::convert::AsRef<Path>>(path: P) -> crate::io::Result<PathBuf> {
        let p = <P as crate::convert::AsRef<Path>>::as_ref(&path);
        let mut out = if p.is_absolute() {
            p.to_path_buf()
        } else {
            let mut cwd = crate::env::current_dir()?;
            let s = p.as_str();
            if !s.is_empty() && s != "." {
                cwd.push(p);
            }
            cwd
        };
        #[cfg(windows)]
        {
            let replaced = out.inner.replace("/", "\\");
            let mut norm = String::with_capacity(replaced.len());
            let mut prev_sep = false;
            let mut idx: usize = 0;
            for ch in replaced.chars() {
                if ch == '\\' {
                    if !prev_sep || idx == 1 {
                        norm.push('\\');
                    }
                    prev_sep = true;
                } else {
                    norm.push(ch);
                    prev_sep = false;
                }
                idx += 1;
            }
            out = PathBuf { inner: norm };
        }
        crate::result::Result::Ok(out)
    }
}

pub mod fs {
    use crate::ffi::CString;
    use crate::io::{Error, ErrorKind, Read, Result, Seek, SeekFrom, Write};
    use crate::path::{Path, PathBuf};
    use crate::result::Result as CoreResult;
    use crate::string::String;
    use crate::vec::Vec;

    #[cfg(not(windows))]
    extern "C" {
        fn fopen(path: *const crate::ffi::c_char, mode: *const crate::ffi::c_char) -> *mut u8;
        fn fdopen(fd: i32, mode: *const crate::ffi::c_char) -> *mut u8;
        fn dup(fd: i32) -> i32;
        fn dup2(oldfd: i32, newfd: i32) -> i32;
        fn fsync(fd: i32) -> i32;
        fn ftruncate(fd: i32, length: i64) -> i32;
        fn fread(ptr: *mut u8, size: usize, nmemb: usize, stream: *mut u8) -> usize;
        fn fwrite(ptr: *const u8, size: usize, nmemb: usize, stream: *mut u8) -> usize;
        fn fclose(stream: *mut u8) -> i32;
        fn fflush(stream: *mut u8) -> i32;
        fn fileno(stream: *mut u8) -> i32;
        fn fseek(stream: *mut u8, offset: isize, whence: i32) -> i32;
        fn ftell(stream: *mut u8) -> isize;
        fn remove(path: *const crate::ffi::c_char) -> i32;
        fn rmdir(path: *const crate::ffi::c_char) -> i32;
        fn access(path: *const crate::ffi::c_char, mode: i32) -> i32;
        fn mkdir(path: *const crate::ffi::c_char, mode: u32) -> i32;
        fn link(oldpath: *const crate::ffi::c_char, newpath: *const crate::ffi::c_char) -> i32;
        #[link_name = "rename"]
        fn c_rename(oldpath: *const crate::ffi::c_char, newpath: *const crate::ffi::c_char) -> i32;
        fn realpath(path: *const crate::ffi::c_char, resolved: *mut crate::ffi::c_char) -> *mut crate::ffi::c_char;
        fn free(ptr: *mut u8);
        fn strlen(s: *const crate::ffi::c_char) -> usize;
        fn opendir(name: *const crate::ffi::c_char) -> *mut u8;
        fn readdir(dir: *mut u8) -> *mut u8;
        fn closedir(dir: *mut u8) -> i32;
        fn readlink(path: *const crate::ffi::c_char, buf: *mut u8, bufsiz: usize) -> isize;
        fn chmod(path: *const crate::ffi::c_char, mode: u32) -> i32;
        fn fchmod(fd: i32, mode: u32) -> i32;
        fn flock(fd: i32, operation: i32) -> i32;
        fn pread(fd: i32, buf: *mut u8, count: usize, offset: i64) -> isize;
        fn pwrite(fd: i32, buf: *const u8, count: usize, offset: i64) -> isize;
        #[link_name = "read"]
        fn c_read(fd: i32, buf: *mut u8, count: usize) -> isize;
        #[link_name = "write"]
        fn c_write(fd: i32, buf: *const u8, count: usize) -> isize;
        #[link_name = "lseek"]
        fn c_lseek(fd: i32, offset: i64, whence: i32) -> i64;
        #[link_name = "stat"]
        fn c_stat(path: *const crate::ffi::c_char, buf: *mut u8) -> i32;
        #[link_name = "lstat"]
        fn c_lstat(path: *const crate::ffi::c_char, buf: *mut u8) -> i32;
        #[link_name = "fstat"]
        fn c_fstat(fd: i32, buf: *mut u8) -> i32;
        #[link_name = "open"]
        fn c_open(path: *const crate::ffi::c_char, flags: i32, ...) -> i32;
        #[link_name = "close"]
        fn c_close(fd: i32) -> i32;
    }

    #[cfg(windows)]
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateFileA(
            lpFileName: *const crate::ffi::c_char,
            dwDesiredAccess: u32,
            dwShareMode: u32,
            lpSecurityAttributes: *mut u8,
            dwCreationDisposition: u32,
            dwFlagsAndAttributes: u32,
            hTemplateFile: *mut u8,
        ) -> *mut u8;
        fn ReadFile(
            hFile: *mut u8,
            lpBuffer: *mut u8,
            nNumberOfBytesToRead: u32,
            lpNumberOfBytesRead: *mut u32,
            lpOverlapped: *mut u8,
        ) -> i32;
        fn WriteFile(
            hFile: *mut u8,
            lpBuffer: *const u8,
            nNumberOfBytesToWrite: u32,
            lpNumberOfBytesWritten: *mut u32,
            lpOverlapped: *mut u8,
        ) -> i32;
        fn CloseHandle(hObject: *mut u8) -> i32;
        fn FlushFileBuffers(hFile: *mut u8) -> i32;
        fn SetFilePointerEx(
            hFile: *mut u8,
            liDistanceToMove: i64,
            lpNewFilePointer: *mut i64,
            dwMoveMethod: u32,
        ) -> i32;
        fn SetEndOfFile(hFile: *mut u8) -> i32;
        fn GetFileInformationByHandle(hFile: *mut u8, lpFileInformation: *mut u8) -> i32;
        fn GetFileAttributesExA(
            lpFileName: *const crate::ffi::c_char,
            fInfoLevelId: i32,
            lpFileInformation: *mut u8,
        ) -> i32;
        fn GetFileAttributesA(lpFileName: *const crate::ffi::c_char) -> u32;
        fn SetFileAttributesA(lpFileName: *const crate::ffi::c_char, dwFileAttributes: u32) -> i32;
        fn CreateDirectoryA(
            lpPathName: *const crate::ffi::c_char,
            lpSecurityAttributes: *mut u8,
        ) -> i32;
        fn RemoveDirectoryA(lpPathName: *const crate::ffi::c_char) -> i32;
        fn DeleteFileA(lpFileName: *const crate::ffi::c_char) -> i32;
        fn MoveFileExA(
            lpExistingFileName: *const crate::ffi::c_char,
            lpNewFileName: *const crate::ffi::c_char,
            dwFlags: u32,
        ) -> i32;
        fn CreateHardLinkA(
            lpFileName: *const crate::ffi::c_char,
            lpExistingFileName: *const crate::ffi::c_char,
            lpSecurityAttributes: *mut u8,
        ) -> i32;
        fn GetFullPathNameA(
            lpFileName: *const crate::ffi::c_char,
            nBufferLength: u32,
            lpBuffer: *mut crate::ffi::c_char,
            lpFilePart: *mut *mut crate::ffi::c_char,
        ) -> u32;
        fn FindFirstFileA(
            lpFileName: *const crate::ffi::c_char,
            lpFindFileData: *mut u8,
        ) -> *mut u8;
        fn FindNextFileA(hFindFile: *mut u8, lpFindFileData: *mut u8) -> i32;
        fn FindClose(hFindFile: *mut u8) -> i32;
        fn GetCurrentProcess() -> *mut u8;
        fn DuplicateHandle(
            hSourceProcessHandle: *mut u8,
            hSourceHandle: *mut u8,
            hTargetProcessHandle: *mut u8,
            lpTargetHandle: *mut *mut u8,
            dwDesiredAccess: u32,
            bInheritHandle: i32,
            dwOptions: u32,
        ) -> i32;
        fn LockFileEx(
            hFile: *mut u8,
            dwFlags: u32,
            dwReserved: u32,
            nNumberOfBytesToLockLow: u32,
            nNumberOfBytesToLockHigh: u32,
            lpOverlapped: *mut u8,
        ) -> i32;
        fn UnlockFileEx(
            hFile: *mut u8,
            dwReserved: u32,
            nNumberOfBytesToUnlockLow: u32,
            nNumberOfBytesToUnlockHigh: u32,
            lpOverlapped: *mut u8,
        ) -> i32;
        fn GetLastError() -> u32;
    }

    #[cfg(windows)]
    fn __win_valid_handle(h: *mut u8) -> bool {
        (h as usize) != 0 && (h as isize) != -1
    }

    #[cfg(windows)]
    fn __win_filetime_to_unix(ft: u64) -> (u64, u32) {
        let epoch: u64 = 116_444_736_000_000_000u64;
        if ft <= epoch {
            return (0, 0);
        }
        let d = ft - epoch;
        (d / 10_000_000u64, ((d % 10_000_000u64) * 100u64) as u32)
    }

    #[cfg(windows)]
    fn __win_read_u32(p: *const u8, off: usize) -> u32 {
        unsafe {
            let b0 = *p.add(off) as u32;
            let b1 = *p.add(off + 1) as u32;
            let b2 = *p.add(off + 2) as u32;
            let b3 = *p.add(off + 3) as u32;
            b0 | (b1 << 8) | (b2 << 16) | (b3 << 24)
        }
    }

    #[cfg(windows)]
    fn __win_read_ft(p: *const u8, off: usize) -> u64 {
        let lo = __win_read_u32(p, off) as u64;
        let hi = __win_read_u32(p, off + 4) as u64;
        lo | (hi << 32)
    }

    pub fn rename<P: crate::convert::AsRef<Path>, Q: crate::convert::AsRef<Path>>(
        from: P,
        to: Q,
    ) -> Result<()> {
        let from_s = <P as crate::convert::AsRef<Path>>::as_ref(&from).as_str();
        let to_s = <Q as crate::convert::AsRef<Path>>::as_ref(&to).as_str();
        let Ok(c_from) = CString::new(from_s) else {
            return CoreResult::Err(Error::from(ErrorKind::InvalidInput));
        };
        let Ok(c_to) = CString::new(to_s) else {
            return CoreResult::Err(Error::from(ErrorKind::InvalidInput));
        };
        #[cfg(windows)]
        {
            if unsafe { MoveFileExA(c_from.as_ptr(), c_to.as_ptr(), 1) } != 0 {
                CoreResult::Ok(())
            } else {
                CoreResult::Err(Error::last_os_error())
            }
        }
        #[cfg(not(windows))]
        {
            if unsafe { c_rename(c_from.as_ptr(), c_to.as_ptr()) } == 0 {
                CoreResult::Ok(())
            } else {
                CoreResult::Err(Error::last_os_error())
            }
        }
    }

    pub fn canonicalize<P: crate::convert::AsRef<Path>>(path: P) -> Result<PathBuf> {
        let s = <P as crate::convert::AsRef<Path>>::as_ref(&path).as_str();
        let Ok(c_path) = CString::new(s) else {
            return CoreResult::Err(Error::from(ErrorKind::InvalidInput));
        };
        #[cfg(windows)]
        {
            if unsafe { GetFileAttributesA(c_path.as_ptr()) } == 0xFFFF_FFFFu32 {
                return CoreResult::Err(Error::last_os_error());
            }
            let mut buf = [0u8; 4096];
            let mut file_part: *mut crate::ffi::c_char = 0 as *mut crate::ffi::c_char;
            let n = unsafe {
                GetFullPathNameA(
                    c_path.as_ptr(),
                    4096,
                    buf.as_mut_ptr() as *mut crate::ffi::c_char,
                    &mut file_part as *mut *mut crate::ffi::c_char,
                )
            } as usize;
            if n == 0 || n >= 4096 {
                return CoreResult::Err(Error::last_os_error());
            }
            let mut end = n;
            while end > 1 && (buf[end - 1] == b'\\' || buf[end - 1] == b'/') {
                if end == 3 && buf[1] == b':' {
                    break;
                }
                end -= 1;
            }
            let out = String::from_utf8_lossy(&buf[..end]).into_owned();
            return CoreResult::Ok(PathBuf::from(out));
        }
        #[cfg(not(windows))]
        {
            let res = unsafe { realpath(c_path.as_ptr(), 0 as *mut crate::ffi::c_char) };
            if (res as usize) == 0 {
                return CoreResult::Err(Error::last_os_error());
            }
            let n = unsafe { strlen(res as *const crate::ffi::c_char) };
            let mut bytes: Vec<u8> = Vec::with_capacity(n);
            let mut i: usize = 0;
            while i < n {
                bytes.push(unsafe { *((res as *const u8).add(i)) });
                i += 1;
            }
            unsafe { free(res as *mut u8) };
            let out = String::from_utf8(bytes).unwrap_or_else(|_| String::from(s));
            CoreResult::Ok(PathBuf::from(out))
        }
    }

    pub fn read_link<P: crate::convert::AsRef<Path>>(path: P) -> Result<PathBuf> {
        let s = <P as crate::convert::AsRef<Path>>::as_ref(&path).as_str();
        let Ok(c_path) = CString::new(s) else {
            return CoreResult::Err(Error::from(ErrorKind::InvalidInput));
        };
        #[cfg(windows)]
        {
            let _ = c_path;
            return CoreResult::Err(Error::from(ErrorKind::Unsupported));
        }
        #[cfg(not(windows))]
        {
            let mut buf: Vec<u8> = Vec::with_capacity(4096);
            let mut i: usize = 0;
            while i < 4096 {
                buf.push(0);
                i += 1;
            }
            let n = unsafe { readlink(c_path.as_ptr(), buf.as_mut_ptr(), 4096) };
            if n < 0 {
                return CoreResult::Err(Error::last_os_error());
            }
            buf.truncate(n as usize);
            let out = String::from_utf8(buf).unwrap_or_else(|_| String::new());
            CoreResult::Ok(PathBuf::from(out))
        }
    }

    pub fn hard_link<P: crate::convert::AsRef<Path>, Q: crate::convert::AsRef<Path>>(
        original: P,
        link_path: Q,
    ) -> Result<()> {
        let orig_s = <P as crate::convert::AsRef<Path>>::as_ref(&original).as_str();
        let link_s = <Q as crate::convert::AsRef<Path>>::as_ref(&link_path).as_str();
        let Ok(c_orig) = CString::new(orig_s) else {
            return CoreResult::Err(Error::from(ErrorKind::InvalidInput));
        };
        let Ok(c_link) = CString::new(link_s) else {
            return CoreResult::Err(Error::from(ErrorKind::InvalidInput));
        };
        #[cfg(windows)]
        {
            if unsafe { CreateHardLinkA(c_link.as_ptr(), c_orig.as_ptr(), 0 as *mut u8) } != 0 {
                CoreResult::Ok(())
            } else {
                CoreResult::Err(Error::last_os_error())
            }
        }
        #[cfg(not(windows))]
        {
            if unsafe { link(c_orig.as_ptr(), c_link.as_ptr()) } == 0 {
                CoreResult::Ok(())
            } else {
                CoreResult::Err(Error::last_os_error())
            }
        }
    }

    pub struct Permissions {
        readonly: bool,
        mode: u32,
    }
    impl Permissions {
        pub fn readonly(&self) -> bool { self.readonly }
        pub fn set_readonly(&mut self, readonly: bool) { self.readonly = readonly; }
        pub fn __mode(&self) -> u32 { self.mode }
        pub fn __set_mode(&mut self, mode: u32) { self.mode = mode; }
        pub fn __from_mode(mode: u32) -> Permissions { Permissions { readonly: (mode & 0o222) == 0, mode } }
    }

    pub fn set_permissions<P: crate::convert::AsRef<Path>>(path: P, perm: Permissions) -> Result<()> {
        let s = <P as crate::convert::AsRef<Path>>::as_ref(&path).as_str();
        let Ok(c_path) = CString::new(s) else {
            return CoreResult::Err(Error::from(ErrorKind::InvalidInput));
        };
        #[cfg(windows)]
        {
            let cur = unsafe { GetFileAttributesA(c_path.as_ptr()) };
            if cur == 0xFFFF_FFFFu32 {
                return CoreResult::Err(Error::last_os_error());
            }
            let next = if perm.readonly { cur | 1u32 } else { cur & !1u32 };
            if unsafe { SetFileAttributesA(c_path.as_ptr(), next) } != 0 {
                CoreResult::Ok(())
            } else {
                CoreResult::Err(Error::last_os_error())
            }
        }
        #[cfg(not(windows))]
        {
            if unsafe { chmod(c_path.as_ptr(), perm.mode) } == 0 {
                CoreResult::Ok(())
            } else {
                CoreResult::Err(Error::last_os_error())
            }
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug, Hash)]
    pub struct FileType {
        is_dir: bool,
        is_file: bool,
        is_symlink: bool,
        mode: u32,
    }
    impl FileType {
        pub fn is_dir(&self) -> bool { self.is_dir }
        pub fn is_file(&self) -> bool { self.is_file }
        pub fn is_symlink(&self) -> bool { self.is_symlink }
        pub fn is_socket(&self) -> bool { (self.mode & 0o170000) == 0o140000 }
        pub fn is_fifo(&self) -> bool { (self.mode & 0o170000) == 0o010000 }
        pub fn is_block_device(&self) -> bool { (self.mode & 0o170000) == 0o060000 }
        pub fn is_char_device(&self) -> bool { (self.mode & 0o170000) == 0o020000 }
    }

    #[derive(Clone, Debug)]
    pub struct Metadata {
        is_dir: bool,
        is_file: bool,
        is_symlink: bool,
        mode: u32,
        nlink: u64,
        len: u64,
        dev: u64,
        ino: u64,
        atime_secs: i64,
        atime_nanos: i64,
        mtime_secs: i64,
        mtime_nanos: i64,
        ctime_secs: i64,
        ctime_nanos: i64,
        birthtime_secs: i64,
        birthtime_nanos: i64,
    }
    impl Metadata {
        pub fn is_dir(&self) -> bool { self.is_dir }
        pub fn is_file(&self) -> bool { self.is_file }
        pub fn is_symlink(&self) -> bool { self.is_symlink }
        pub fn file_type(&self) -> FileType {
            FileType {
                is_dir: self.is_dir,
                is_file: self.is_file,
                is_symlink: self.is_symlink,
                mode: self.mode,
            }
        }
        pub fn len(&self) -> u64 { self.len }
        pub fn accessed(&self) -> Result<crate::time::SystemTime> {
            let s = if self.atime_secs > 0 { self.atime_secs as u64 } else { 0u64 };
            let n = if self.atime_nanos > 0 { self.atime_nanos as u32 } else { 0u32 };
            CoreResult::Ok(crate::time::SystemTime::__from_unix(s, n))
        }
        pub fn modified(&self) -> Result<crate::time::SystemTime> {
            let s = if self.mtime_secs > 0 { self.mtime_secs as u64 } else { 0u64 };
            let n = if self.mtime_nanos > 0 { self.mtime_nanos as u32 } else { 0u32 };
            CoreResult::Ok(crate::time::SystemTime::__from_unix(s, n))
        }
        pub fn created(&self) -> Result<crate::time::SystemTime> {
            let s = if self.birthtime_secs > 0 {
                self.birthtime_secs as u64
            } else if self.mtime_secs > 0 {
                self.mtime_secs as u64
            } else {
                0u64
            };
            let n = if self.birthtime_secs > 0 {
                if self.birthtime_nanos > 0 { self.birthtime_nanos as u32 } else { 0u32 }
            } else if self.mtime_nanos > 0 {
                self.mtime_nanos as u32
            } else {
                0u32
            };
            CoreResult::Ok(crate::time::SystemTime::__from_unix(s, n))
        }
        pub fn permissions(&self) -> Permissions { Permissions { readonly: (self.mode & 0o222) == 0, mode: self.mode } }
        pub fn __dev(&self) -> u64 { self.dev }
        pub fn __ino(&self) -> u64 { self.ino }
        pub fn __mode(&self) -> u32 { self.mode }
        pub fn __nlink(&self) -> u64 { self.nlink }
        pub fn __atime(&self) -> i64 { self.atime_secs }
        pub fn __atime_nsec(&self) -> i64 { self.atime_nanos }
        pub fn __mtime(&self) -> i64 { self.mtime_secs }
        pub fn __mtime_nsec(&self) -> i64 { self.mtime_nanos }
        pub fn __ctime(&self) -> i64 { self.ctime_secs }
        pub fn __ctime_nsec(&self) -> i64 { self.ctime_nanos }
    }

    fn metadata_from_stat_buf(base: *const u8) -> Metadata {
        #[cfg(target_os = "macos")]
        {
            let st_dev = unsafe { *(base as *const i32) } as u64;
            let st_mode = unsafe { *(base.add(4) as *const u16) } as u32;
            let st_nlink = unsafe { *(base.add(6) as *const u16) } as u64;
            let st_ino = unsafe { *(base.add(8) as *const u64) };
            let at_sec = unsafe { *(base.add(32) as *const i64) };
            let at_nsec = unsafe { *(base.add(40) as *const i64) };
            let mt_sec = unsafe { *(base.add(48) as *const i64) };
            let mt_nsec = unsafe { *(base.add(56) as *const i64) };
            let ct_sec = unsafe { *(base.add(64) as *const i64) };
            let ct_nsec = unsafe { *(base.add(72) as *const i64) };
            let bt_sec = unsafe { *(base.add(80) as *const i64) };
            let bt_nsec = unsafe { *(base.add(88) as *const i64) };
            let st_size = unsafe { *(base.add(96) as *const i64) };
            let ftype = st_mode & 0o170000;
            return Metadata {
                is_dir: ftype == 0o040000,
                is_file: ftype == 0o100000,
                is_symlink: ftype == 0o120000,
                mode: st_mode,
                nlink: st_nlink,
                len: if st_size > 0 { st_size as u64 } else { 0u64 },
                dev: st_dev,
                ino: st_ino,
                atime_secs: at_sec,
                atime_nanos: at_nsec,
                mtime_secs: mt_sec,
                mtime_nanos: mt_nsec,
                ctime_secs: ct_sec,
                ctime_nanos: ct_nsec,
                birthtime_secs: bt_sec,
                birthtime_nanos: bt_nsec,
            };
        }
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        {
            let st_dev = unsafe { *(base as *const u64) };
            let st_ino = unsafe { *(base.add(8) as *const u64) };
            let st_nlink = unsafe { *(base.add(16) as *const u64) };
            let st_mode = unsafe { *(base.add(24) as *const u32) };
            let st_size = unsafe { *(base.add(48) as *const i64) };
            let at_sec = unsafe { *(base.add(72) as *const i64) };
            let at_nsec = unsafe { *(base.add(80) as *const i64) };
            let mt_sec = unsafe { *(base.add(88) as *const i64) };
            let mt_nsec = unsafe { *(base.add(96) as *const i64) };
            let ct_sec = unsafe { *(base.add(104) as *const i64) };
            let ct_nsec = unsafe { *(base.add(112) as *const i64) };
            let ftype = st_mode & 0o170000;
            return Metadata {
                is_dir: ftype == 0o040000,
                is_file: ftype == 0o100000,
                is_symlink: ftype == 0o120000,
                mode: st_mode,
                nlink: st_nlink,
                len: if st_size > 0 { st_size as u64 } else { 0u64 },
                dev: st_dev,
                ino: st_ino,
                atime_secs: at_sec,
                atime_nanos: at_nsec,
                mtime_secs: mt_sec,
                mtime_nanos: mt_nsec,
                ctime_secs: ct_sec,
                ctime_nanos: ct_nsec,
                birthtime_secs: mt_sec,
                birthtime_nanos: mt_nsec,
            };
        }
        #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
        {
            let st_dev = unsafe { *(base as *const u64) };
            let st_ino = unsafe { *(base.add(8) as *const u64) };
            let st_mode = unsafe { *(base.add(16) as *const u32) };
            let st_nlink = unsafe { *(base.add(20) as *const u32) } as u64;
            let st_size = unsafe { *(base.add(48) as *const i64) };
            let at_sec = unsafe { *(base.add(72) as *const i64) };
            let at_nsec = unsafe { *(base.add(80) as *const i64) };
            let mt_sec = unsafe { *(base.add(88) as *const i64) };
            let mt_nsec = unsafe { *(base.add(96) as *const i64) };
            let ct_sec = unsafe { *(base.add(104) as *const i64) };
            let ct_nsec = unsafe { *(base.add(112) as *const i64) };
            let ftype = st_mode & 0o170000;
            return Metadata {
                is_dir: ftype == 0o040000,
                is_file: ftype == 0o100000,
                is_symlink: ftype == 0o120000,
                mode: st_mode,
                nlink: st_nlink,
                len: if st_size > 0 { st_size as u64 } else { 0u64 },
                dev: st_dev,
                ino: st_ino,
                atime_secs: at_sec,
                atime_nanos: at_nsec,
                mtime_secs: mt_sec,
                mtime_nanos: mt_nsec,
                ctime_secs: ct_sec,
                ctime_nanos: ct_nsec,
                birthtime_secs: mt_sec,
                birthtime_nanos: mt_nsec,
            };
        }
        #[cfg(not(any(
            target_os = "macos",
            all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64"))
        )))]
        {
            let _ = base;
            Metadata {
                is_dir: false,
                is_file: true,
                is_symlink: false,
                mode: 0o100644,
                nlink: 1,
                len: 0u64,
                dev: 1,
                ino: 0,
                atime_secs: 0,
                atime_nanos: 0,
                mtime_secs: 0,
                mtime_nanos: 0,
                ctime_secs: 0,
                ctime_nanos: 0,
                birthtime_secs: 0,
                birthtime_nanos: 0,
            }
        }
    }

    pub fn metadata<P: crate::convert::AsRef<Path>>(path: P) -> Result<Metadata> {
        let p_str = <P as crate::convert::AsRef<Path>>::as_ref(&path).as_str();
        let p_cstr = match CString::new(p_str.as_bytes()) {
            CoreResult::Ok(c) => c,
            CoreResult::Err(_) => return CoreResult::Err(Error::from(ErrorKind::InvalidInput)),
        };
        #[cfg(windows)]
        {
            let mut info = [0u8; 36];
            if unsafe { GetFileAttributesExA(p_cstr.as_ptr(), 0, info.as_mut_ptr()) } == 0 {
                return CoreResult::Err(Error::last_os_error());
            }
            let attrs = __win_read_u32(info.as_ptr(), 0);
            let ctime_ft = __win_read_ft(info.as_ptr(), 4);
            let atime_ft = __win_read_ft(info.as_ptr(), 12);
            let mtime_ft = __win_read_ft(info.as_ptr(), 20);
            let sz_hi = __win_read_u32(info.as_ptr(), 28) as u64;
            let sz_lo = __win_read_u32(info.as_ptr(), 32) as u64;
            let (ctime_secs, ctime_nanos) = __win_filetime_to_unix(ctime_ft);
            let (atime_secs, atime_nanos) = __win_filetime_to_unix(atime_ft);
            let (mtime_secs, mtime_nanos) = __win_filetime_to_unix(mtime_ft);
            let is_dir = (attrs & 0x10u32) != 0;
            let is_symlink = (attrs & 0x400u32) != 0;
            let is_file = !is_dir && !is_symlink;
            let ro = (attrs & 0x1u32) != 0;
            let mode = (if is_dir { 0o040000u32 } else { 0o100000u32 }) | (if ro { 0o444u32 } else { 0o666u32 });
            return CoreResult::Ok(Metadata {
                is_dir,
                is_file,
                is_symlink,
                mode,
                nlink: 1,
                len: (sz_hi << 32) | sz_lo,
                dev: 0,
                ino: 0,
                atime_secs: atime_secs as i64,
                atime_nanos: atime_nanos as i64,
                mtime_secs: mtime_secs as i64,
                mtime_nanos: mtime_nanos as i64,
                ctime_secs: mtime_secs as i64,
                ctime_nanos: mtime_nanos as i64,
                birthtime_secs: ctime_secs as i64,
                birthtime_nanos: ctime_nanos as i64,
            });
        }
        #[cfg(not(windows))]
        {
            let mut st: [u64; 20] = [0u64; 20];
            let base = st.as_mut_ptr() as *mut u8;
            if unsafe { c_stat(p_cstr.as_ptr(), base) } != 0 {
                return CoreResult::Err(Error::last_os_error());
            }
            CoreResult::Ok(metadata_from_stat_buf(base as *const u8))
        }
    }

    pub fn symlink_metadata<P: crate::convert::AsRef<Path>>(path: P) -> Result<Metadata> {
        #[cfg(windows)]
        {
            return metadata(path);
        }
        #[cfg(not(windows))]
        {
            let p_cstr = match CString::new(<P as crate::convert::AsRef<Path>>::as_ref(&path).as_str().as_bytes()) {
                CoreResult::Ok(c) => c,
                CoreResult::Err(_) => return CoreResult::Err(Error::from(ErrorKind::InvalidInput)),
            };
            let mut st: [u64; 20] = [0u64; 20];
            let base = st.as_mut_ptr() as *mut u8;
            if unsafe { c_lstat(p_cstr.as_ptr(), base) } != 0 {
                return CoreResult::Err(Error::last_os_error());
            }
            CoreResult::Ok(metadata_from_stat_buf(base as *const u8))
        }
    }

    pub struct DirEntry {
        path: PathBuf,
        name: String,
        d_type: u8,
    }
    impl DirEntry {
        pub fn path(&self) -> PathBuf {
            self.path.clone()
        }
        pub fn file_name(&self) -> crate::ffi::OsString {
            crate::ffi::OsString::from(self.name.clone())
        }
        pub fn metadata(&self) -> Result<Metadata> {
            metadata(self.path.as_path())
        }
        pub fn file_type(&self) -> Result<FileType> {
            if self.d_type == 4 {
                return CoreResult::Ok(FileType { is_dir: true, is_file: false, is_symlink: false, mode: 0o040755 });
            }
            if self.d_type == 8 {
                return CoreResult::Ok(FileType { is_dir: false, is_file: true, is_symlink: false, mode: 0o100644 });
            }
            if self.d_type == 10 {
                return CoreResult::Ok(FileType { is_dir: false, is_file: false, is_symlink: true, mode: 0o120777 });
            }
            if self.d_type == 12 {
                return CoreResult::Ok(FileType { is_dir: false, is_file: false, is_symlink: false, mode: 0o140755 });
            }
            let m = metadata(self.path.as_path())?;
            CoreResult::Ok(m.file_type())
        }
        pub fn __ino(&self) -> u64 {
            match metadata(self.path.as_path()) {
                CoreResult::Ok(m) => m.__ino(),
                CoreResult::Err(_) => 0,
            }
        }
    }

    #[cfg(not(windows))]
    pub struct ReadDir {
        dir: *mut u8,
        base: PathBuf,
    }
    #[cfg(not(windows))]
    impl crate::ops::Drop for ReadDir {
        fn drop(&mut self) {
            if (self.dir as usize) != 0 {
                unsafe { let _ = closedir(self.dir); }
                self.dir = 0 as *mut u8;
            }
        }
    }
    #[cfg(not(windows))]
    impl crate::iter::Iterator for ReadDir {
        type Item = Result<DirEntry>;
        fn next(&mut self) -> crate::option::Option<Result<DirEntry>> {
            if (self.dir as usize) == 0 {
                return crate::option::Option::None;
            }
            loop {
                let ent = unsafe { readdir(self.dir) };
                if (ent as usize) == 0 {
                    return crate::option::Option::None;
                }
                #[cfg(target_os = "macos")]
                let (d_type, name_ptr, name_len) = unsafe {
                    let nlen = *(ent.add(18) as *const u16) as usize;
                    let dt = *ent.add(20);
                    let np = ent.add(21) as *const u8;
                    (dt, np, nlen)
                };
                #[cfg(not(target_os = "macos"))]
                let (d_type, name_ptr, name_len) = unsafe {
                    let dt = *ent.add(18);
                    let np = ent.add(19) as *const u8;
                    let nlen = strlen(np as *const crate::ffi::c_char);
                    (dt, np, nlen)
                };
                let mut bytes: Vec<u8> = Vec::with_capacity(name_len);
                let mut i: usize = 0;
                while i < name_len {
                    bytes.push(unsafe { *name_ptr.add(i) });
                    i += 1;
                }
                let name = String::from_utf8_lossy(bytes.as_slice()).into_owned();
                if name.as_str() == "." || name.as_str() == ".." {
                    continue;
                }
                let full_path = self.base.as_path().join(name.as_str());
                return crate::option::Option::Some(CoreResult::Ok(DirEntry {
                    path: full_path,
                    name,
                    d_type,
                }));
            }
        }
    }

    #[cfg(windows)]
    pub struct ReadDir {
        entries: Vec<DirEntry>,
        idx: usize,
    }
    #[cfg(windows)]
    impl crate::iter::Iterator for ReadDir {
        type Item = Result<DirEntry>;
        fn next(&mut self) -> crate::option::Option<Result<DirEntry>> {
            if self.idx >= self.entries.len() {
                return crate::option::Option::None;
            }
            let i = self.idx;
            self.idx += 1;
            let e = &self.entries[i];
            crate::option::Option::Some(CoreResult::Ok(DirEntry {
                path: e.path.clone(),
                name: e.name.clone(),
                d_type: e.d_type,
            }))
        }
    }

    pub fn read_dir<P: crate::convert::AsRef<Path>>(path: P) -> Result<ReadDir> {
        let p = <P as crate::convert::AsRef<Path>>::as_ref(&path);
        #[cfg(windows)]
        {
            let mut pat = String::from(p.as_str());
            if !pat.ends_with('\\') && !pat.ends_with('/') {
                pat.push('\\');
            }
            pat.push('*');
            let p_cstr = match CString::new(pat.as_bytes()) {
                CoreResult::Ok(c) => c,
                CoreResult::Err(_) => return CoreResult::Err(Error::from(ErrorKind::InvalidInput)),
            };
            let mut fdata = [0u8; 320];
            let h = unsafe { FindFirstFileA(p_cstr.as_ptr(), fdata.as_mut_ptr()) };
            if !__win_valid_handle(h) {
                let err = unsafe { GetLastError() };
                if err == 2 || err == 18 {
                    return CoreResult::Ok(ReadDir { entries: Vec::new(), idx: 0 });
                }
                return CoreResult::Err(Error::from_raw_os_error(err as i32));
            }
            let base = p.to_path_buf();
            let mut entries: Vec<DirEntry> = Vec::new();
            loop {
                let attrs = __win_read_u32(fdata.as_ptr(), 0);
                let mut nlen: usize = 0;
                while nlen < 260 && fdata[44 + nlen] != 0 {
                    nlen += 1;
                }
                let name = String::from_utf8_lossy(&fdata[44..44 + nlen]).into_owned();
                if name.as_str() != "." && name.as_str() != ".." {
                    let d_type = if (attrs & 0x400u32) != 0 {
                        10u8
                    } else if (attrs & 0x10u32) != 0 {
                        4u8
                    } else {
                        8u8
                    };
                    let full_path = base.as_path().join(name.as_str());
                    entries.push(DirEntry { path: full_path, name, d_type });
                }
                if unsafe { FindNextFileA(h, fdata.as_mut_ptr()) } == 0 {
                    break;
                }
            }
            unsafe { let _ = FindClose(h); }
            return CoreResult::Ok(ReadDir { entries, idx: 0 });
        }
        #[cfg(not(windows))]
        {
            let p_cstr = match CString::new(p.as_str().as_bytes()) {
                CoreResult::Ok(c) => c,
                CoreResult::Err(_) => return CoreResult::Err(Error::from(ErrorKind::InvalidInput)),
            };
            let d = unsafe { opendir(p_cstr.as_ptr()) };
            if (d as usize) == 0 {
                return CoreResult::Err(Error::last_os_error());
            }
            CoreResult::Ok(ReadDir {
                dir: d,
                base: p.to_path_buf(),
            })
        }
    }

    #[derive(Debug)]
    pub enum TryLockError {
        Error(Error),
        WouldBlock,
    }
    impl crate::fmt::Display for TryLockError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            match self {
                TryLockError::Error(e) => crate::fmt::Display::fmt(e, f),
                TryLockError::WouldBlock => f.write_str("file is already locked"),
            }
        }
    }
    impl crate::error::Error for TryLockError {}
    impl crate::convert::From<Error> for TryLockError {
        fn from(e: Error) -> TryLockError {
            TryLockError::Error(e)
        }
    }
    impl crate::convert::From<TryLockError> for Error {
        fn from(e: TryLockError) -> Error {
            match e {
                TryLockError::Error(err) => err,
                TryLockError::WouldBlock => Error::from(ErrorKind::WouldBlock),
            }
        }
    }

    #[derive(Copy, Clone, Debug)]
    pub struct FileTimes {
        accessed: crate::option::Option<crate::time::SystemTime>,
        modified: crate::option::Option<crate::time::SystemTime>,
        created: crate::option::Option<crate::time::SystemTime>,
    }

    impl FileTimes {
        pub fn new() -> FileTimes {
            FileTimes {
                accessed: crate::option::Option::None,
                modified: crate::option::Option::None,
                created: crate::option::Option::None,
            }
        }
        pub fn set_accessed(mut self, t: crate::time::SystemTime) -> FileTimes {
            self.accessed = crate::option::Option::Some(t);
            self
        }
        pub fn set_modified(mut self, t: crate::time::SystemTime) -> FileTimes {
            self.modified = crate::option::Option::Some(t);
            self
        }
        pub fn set_created(mut self, t: crate::time::SystemTime) -> FileTimes {
            self.created = crate::option::Option::Some(t);
            self
        }
    }

    pub struct File {
        fp: *mut u8,
        path: String,
    }

    impl crate::fmt::Debug for File {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("File")
        }
    }

    #[cfg(not(windows))]
    impl crate::os::fd::AsFd for File {
        fn as_fd(&self) -> crate::os::fd::BorrowedFd {
            let fd = if (self.fp as usize) == 0 { -1 } else { unsafe { fileno(self.fp) } };
            unsafe { crate::os::fd::BorrowedFd::borrow_raw(fd) }
        }
    }

    #[cfg(not(windows))]
    impl crate::os::fd::AsRawFd for File {
        fn as_raw_fd(&self) -> crate::os::fd::RawFd {
            if (self.fp as usize) == 0 { -1 } else { unsafe { fileno(self.fp) } }
        }
    }

    #[cfg(not(windows))]
    impl crate::os::fd::FromRawFd for File {
        unsafe fn from_raw_fd(fd: crate::os::fd::RawFd) -> File {
            if fd < 0 {
                return File { fp: 0 as *mut u8, path: String::new() };
            }
            let mut fp = fdopen(fd, b"r+\0".as_ptr() as *const crate::ffi::c_char);
            if (fp as usize) == 0 {
                fp = fdopen(fd, b"r\0".as_ptr() as *const crate::ffi::c_char);
            }
            if (fp as usize) == 0 {
                fp = fdopen(fd, b"w\0".as_ptr() as *const crate::ffi::c_char);
            }
            File { fp, path: String::new() }
        }
    }

    #[cfg(not(windows))]
    impl crate::os::fd::IntoRawFd for File {
        fn into_raw_fd(mut self) -> crate::os::fd::RawFd {
            if (self.fp as usize) == 0 {
                return -1;
            }
            unsafe {
                let _ = fflush(self.fp);
                let orig_fd = fileno(self.fp);
                let tmp_fd = dup(orig_fd);
                let _ = fclose(self.fp);
                self.fp = 0 as *mut u8;
                if tmp_fd >= 0 && orig_fd >= 0 {
                    if tmp_fd != orig_fd {
                        let _ = dup2(tmp_fd, orig_fd);
                        let _ = c_close(tmp_fd);
                    }
                    orig_fd
                } else {
                    tmp_fd
                }
            }
        }
    }

    impl File {
        pub(crate) fn from_raw_fd_stub() -> File {
            File { fp: 0 as *mut u8, path: String::new() }
        }
        #[cfg(windows)]
        pub fn __as_raw_handle(&self) -> *mut u8 {
            self.fp
        }
        #[cfg(windows)]
        pub fn __into_raw_handle(mut self) -> *mut u8 {
            let h = self.fp;
            self.fp = 0 as *mut u8;
            h
        }
        #[cfg(windows)]
        pub unsafe fn __from_raw_handle(h: *mut u8) -> File {
            File { fp: h, path: String::new() }
        }
        pub fn set_times(&self, _times: FileTimes) -> Result<()> {
            CoreResult::Ok(())
        }
        pub fn set_modified(&self, time: crate::time::SystemTime) -> Result<()> {
            self.set_times(FileTimes::new().set_modified(time))
        }
        pub fn sync_all(&self) -> Result<()> {
            #[cfg(windows)]
            {
                if __win_valid_handle(self.fp) && unsafe { FlushFileBuffers(self.fp) } == 0 {
                    return CoreResult::Err(Error::last_os_error());
                }
                return CoreResult::Ok(());
            }
            #[cfg(not(windows))]
            {
                if (self.fp as usize) != 0 {
                    unsafe {
                        let _ = fflush(self.fp);
                        if fsync(fileno(self.fp)) != 0 {
                            return CoreResult::Err(Error::last_os_error());
                        }
                    }
                }
                CoreResult::Ok(())
            }
        }
        pub fn sync_data(&self) -> Result<()> {
            self.sync_all()
        }
        pub fn set_len(&self, size: u64) -> Result<()> {
            #[cfg(windows)]
            {
                if !__win_valid_handle(self.fp) {
                    return CoreResult::Err(Error::from(ErrorKind::InvalidInput));
                }
                let mut cur: i64 = 0;
                if unsafe { SetFilePointerEx(self.fp, 0, &mut cur as *mut i64, 1) } == 0 {
                    return CoreResult::Err(Error::last_os_error());
                }
                let mut new_pos: i64 = 0;
                if unsafe { SetFilePointerEx(self.fp, size as i64, &mut new_pos as *mut i64, 0) } == 0 {
                    return CoreResult::Err(Error::last_os_error());
                }
                let ok = unsafe { SetEndOfFile(self.fp) };
                let err = if ok == 0 { Error::last_os_error() } else { Error::from(ErrorKind::Other) };
                let mut restore: i64 = 0;
                unsafe { let _ = SetFilePointerEx(self.fp, cur, &mut restore as *mut i64, 0); }
                if ok == 0 {
                    return CoreResult::Err(err);
                }
                return CoreResult::Ok(());
            }
            #[cfg(not(windows))]
            {
                if (self.fp as usize) != 0 {
                    unsafe {
                        let _ = fflush(self.fp);
                        if ftruncate(fileno(self.fp), size as i64) != 0 {
                            return CoreResult::Err(Error::last_os_error());
                        }
                    }
                }
                CoreResult::Ok(())
            }
        }
        pub fn try_clone(&self) -> Result<File> {
            #[cfg(windows)]
            {
                if !__win_valid_handle(self.fp) {
                    return CoreResult::Err(Error::from(ErrorKind::InvalidInput));
                }
                let mut out: *mut u8 = 0 as *mut u8;
                let cur = unsafe { GetCurrentProcess() };
                if unsafe { DuplicateHandle(cur, self.fp, cur, &mut out as *mut *mut u8, 0, 0, 2) } == 0 {
                    return CoreResult::Err(Error::last_os_error());
                }
                return CoreResult::Ok(File { fp: out, path: self.path.clone() });
            }
            #[cfg(not(windows))]
            {
                if (self.fp as usize) == 0 {
                    return CoreResult::Err(Error::from(ErrorKind::InvalidInput));
                }
                let new_fd = unsafe { dup(fileno(self.fp)) };
                if new_fd < 0 {
                    return CoreResult::Err(Error::last_os_error());
                }
                let mut f = unsafe { <File as crate::os::fd::FromRawFd>::from_raw_fd(new_fd) };
                f.path = self.path.clone();
                CoreResult::Ok(f)
            }
        }
        pub fn set_permissions(&self, perm: Permissions) -> Result<()> {
            #[cfg(windows)]
            {
                if !self.path.is_empty() {
                    return set_permissions(self.path.as_str(), perm);
                }
                return CoreResult::Ok(());
            }
            #[cfg(not(windows))]
            {
                if (self.fp as usize) != 0 {
                    if unsafe { fchmod(fileno(self.fp), perm.__mode()) } != 0 {
                        return CoreResult::Err(Error::last_os_error());
                    }
                }
                CoreResult::Ok(())
            }
        }
        pub fn lock(&self) -> Result<()> {
            #[cfg(windows)]
            {
                if __win_valid_handle(self.fp) {
                    let mut ov = [0u8; 32];
                    if unsafe { LockFileEx(self.fp, 2, 0, 0xFFFF_FFFFu32, 0xFFFF_FFFFu32, ov.as_mut_ptr()) } == 0 {
                        return CoreResult::Err(Error::last_os_error());
                    }
                }
                return CoreResult::Ok(());
            }
            #[cfg(not(windows))]
            {
                if (self.fp as usize) != 0 && unsafe { flock(fileno(self.fp), 2) } != 0 {
                    return CoreResult::Err(Error::last_os_error());
                }
                CoreResult::Ok(())
            }
        }
        pub fn lock_shared(&self) -> Result<()> {
            #[cfg(windows)]
            {
                if __win_valid_handle(self.fp) {
                    let mut ov = [0u8; 32];
                    if unsafe { LockFileEx(self.fp, 0, 0, 0xFFFF_FFFFu32, 0xFFFF_FFFFu32, ov.as_mut_ptr()) } == 0 {
                        return CoreResult::Err(Error::last_os_error());
                    }
                }
                return CoreResult::Ok(());
            }
            #[cfg(not(windows))]
            {
                if (self.fp as usize) != 0 && unsafe { flock(fileno(self.fp), 1) } != 0 {
                    return CoreResult::Err(Error::last_os_error());
                }
                CoreResult::Ok(())
            }
        }
        pub fn try_lock(&self) -> CoreResult<(), TryLockError> {
            #[cfg(windows)]
            {
                if __win_valid_handle(self.fp) {
                    let mut ov = [0u8; 32];
                    if unsafe { LockFileEx(self.fp, 3, 0, 0xFFFF_FFFFu32, 0xFFFF_FFFFu32, ov.as_mut_ptr()) } == 0 {
                        let code = unsafe { GetLastError() };
                        if code == 33 {
                            return CoreResult::Err(TryLockError::WouldBlock);
                        }
                        return CoreResult::Err(TryLockError::Error(Error::from_raw_os_error(code as i32)));
                    }
                }
                return CoreResult::Ok(());
            }
            #[cfg(not(windows))]
            {
                if (self.fp as usize) != 0 && unsafe { flock(fileno(self.fp), 2 | 4) } != 0 {
                    let err = Error::last_os_error();
                    if err.kind() == ErrorKind::WouldBlock {
                        return CoreResult::Err(TryLockError::WouldBlock);
                    }
                    return CoreResult::Err(TryLockError::Error(err));
                }
                CoreResult::Ok(())
            }
        }
        pub fn try_lock_shared(&self) -> CoreResult<(), TryLockError> {
            #[cfg(windows)]
            {
                if __win_valid_handle(self.fp) {
                    let mut ov = [0u8; 32];
                    if unsafe { LockFileEx(self.fp, 1, 0, 0xFFFF_FFFFu32, 0xFFFF_FFFFu32, ov.as_mut_ptr()) } == 0 {
                        let code = unsafe { GetLastError() };
                        if code == 33 {
                            return CoreResult::Err(TryLockError::WouldBlock);
                        }
                        return CoreResult::Err(TryLockError::Error(Error::from_raw_os_error(code as i32)));
                    }
                }
                return CoreResult::Ok(());
            }
            #[cfg(not(windows))]
            {
                if (self.fp as usize) != 0 && unsafe { flock(fileno(self.fp), 1 | 4) } != 0 {
                    let err = Error::last_os_error();
                    if err.kind() == ErrorKind::WouldBlock {
                        return CoreResult::Err(TryLockError::WouldBlock);
                    }
                    return CoreResult::Err(TryLockError::Error(err));
                }
                CoreResult::Ok(())
            }
        }
        pub fn unlock(&self) -> Result<()> {
            #[cfg(windows)]
            {
                if __win_valid_handle(self.fp) {
                    let mut ov = [0u8; 32];
                    if unsafe { UnlockFileEx(self.fp, 0, 0xFFFF_FFFFu32, 0xFFFF_FFFFu32, ov.as_mut_ptr()) } == 0 {
                        return CoreResult::Err(Error::last_os_error());
                    }
                }
                return CoreResult::Ok(());
            }
            #[cfg(not(windows))]
            {
                if (self.fp as usize) != 0 && unsafe { flock(fileno(self.fp), 8) } != 0 {
                    return CoreResult::Err(Error::last_os_error());
                }
                CoreResult::Ok(())
            }
        }
        pub fn __read_at(&self, buf: &mut [u8], offset: u64) -> Result<usize> {
            #[cfg(windows)]
            {
                if !__win_valid_handle(self.fp) {
                    return CoreResult::Err(Error::from(ErrorKind::InvalidInput));
                }
                if buf.is_empty() { return CoreResult::Ok(0); }
                let mut ov = [0u8; 32];
                let lo = (offset as u32).to_le_bytes();
                let hi = ((offset >> 32) as u32).to_le_bytes();
                ov[16] = lo[0]; ov[17] = lo[1]; ov[18] = lo[2]; ov[19] = lo[3];
                ov[20] = hi[0]; ov[21] = hi[1]; ov[22] = hi[2]; ov[23] = hi[3];
                let to_read = if buf.len() > 0x7FFF_FFFFusize { 0x7FFF_FFFFu32 } else { buf.len() as u32 };
                let mut nread: u32 = 0;
                if unsafe { ReadFile(self.fp, buf.as_mut_ptr(), to_read, &mut nread as *mut u32, ov.as_mut_ptr()) } == 0 {
                    let err = unsafe { GetLastError() };
                    if err == 38 || err == 109 { return CoreResult::Ok(0); }
                    return CoreResult::Err(Error::from_raw_os_error(err as i32));
                }
                return CoreResult::Ok(nread as usize);
            }
            #[cfg(not(windows))]
            {
                if (self.fp as usize) == 0 {
                    return CoreResult::Err(Error::from(ErrorKind::InvalidInput));
                }
                let n = unsafe { pread(fileno(self.fp), buf.as_mut_ptr(), buf.len(), offset as i64) };
                if n < 0 {
                    CoreResult::Err(Error::last_os_error())
                } else {
                    CoreResult::Ok(n as usize)
                }
            }
        }
        pub fn __write_at(&self, buf: &[u8], offset: u64) -> Result<usize> {
            #[cfg(windows)]
            {
                if !__win_valid_handle(self.fp) {
                    return CoreResult::Err(Error::from(ErrorKind::InvalidInput));
                }
                if buf.is_empty() { return CoreResult::Ok(0); }
                let mut ov = [0u8; 32];
                let lo = (offset as u32).to_le_bytes();
                let hi = ((offset >> 32) as u32).to_le_bytes();
                ov[16] = lo[0]; ov[17] = lo[1]; ov[18] = lo[2]; ov[19] = lo[3];
                ov[20] = hi[0]; ov[21] = hi[1]; ov[22] = hi[2]; ov[23] = hi[3];
                let to_write = if buf.len() > 0x7FFF_FFFFusize { 0x7FFF_FFFFu32 } else { buf.len() as u32 };
                let mut written: u32 = 0;
                if unsafe { WriteFile(self.fp, buf.as_ptr(), to_write, &mut written as *mut u32, ov.as_mut_ptr()) } == 0 {
                    return CoreResult::Err(Error::last_os_error());
                }
                return CoreResult::Ok(written as usize);
            }
            #[cfg(not(windows))]
            {
                if (self.fp as usize) == 0 {
                    return CoreResult::Err(Error::from(ErrorKind::InvalidInput));
                }
                let n = unsafe { pwrite(fileno(self.fp), buf.as_ptr(), buf.len(), offset as i64) };
                if n < 0 {
                    CoreResult::Err(Error::last_os_error())
                } else {
                    CoreResult::Ok(n as usize)
                }
            }
        }
        pub fn open<P: crate::convert::AsRef<Path>>(path: P) -> Result<File> {
            OpenOptions::new().read(true).open(path)
        }
        pub fn open_buffered<P: crate::convert::AsRef<Path>>(path: P) -> Result<crate::io::BufReader<File>> {
            CoreResult::Ok(crate::io::BufReader::new(File::open(path)?))
        }
        pub fn create<P: crate::convert::AsRef<Path>>(path: P) -> Result<File> {
            OpenOptions::new().write(true).create(true).truncate(true).open(path)
        }
        pub fn create_new<P: crate::convert::AsRef<Path>>(path: P) -> Result<File> {
            OpenOptions::new().write(true).create_new(true).open(path)
        }
        pub fn create_buffered<P: crate::convert::AsRef<Path>>(path: P) -> Result<crate::io::BufWriter<File>> {
            CoreResult::Ok(crate::io::BufWriter::new(File::create(path)?))
        }
        pub fn options() -> OpenOptions {
            OpenOptions::new()
        }
        pub fn metadata(&self) -> Result<Metadata> {
            #[cfg(windows)]
            {
                if __win_valid_handle(self.fp) {
                    let mut info = [0u8; 52];
                    if unsafe { GetFileInformationByHandle(self.fp, info.as_mut_ptr()) } != 0 {
                        let attrs = __win_read_u32(info.as_ptr(), 0);
                        let ctime_ft = __win_read_ft(info.as_ptr(), 4);
                        let atime_ft = __win_read_ft(info.as_ptr(), 12);
                        let mtime_ft = __win_read_ft(info.as_ptr(), 20);
                        let vol = __win_read_u32(info.as_ptr(), 28) as u64;
                        let sz_hi = __win_read_u32(info.as_ptr(), 32) as u64;
                        let sz_lo = __win_read_u32(info.as_ptr(), 36) as u64;
                        let nlink = __win_read_u32(info.as_ptr(), 40) as u64;
                        let idx_hi = __win_read_u32(info.as_ptr(), 44) as u64;
                        let idx_lo = __win_read_u32(info.as_ptr(), 48) as u64;
                        let (ctime_secs, ctime_nanos) = __win_filetime_to_unix(ctime_ft);
                        let (atime_secs, atime_nanos) = __win_filetime_to_unix(atime_ft);
                        let (mtime_secs, mtime_nanos) = __win_filetime_to_unix(mtime_ft);
                        let is_dir = (attrs & 0x10u32) != 0;
                        let is_symlink = (attrs & 0x400u32) != 0;
                        let is_file = !is_dir && !is_symlink;
                        let ro = (attrs & 0x1u32) != 0;
                        let mode = (if is_dir { 0o040000u32 } else { 0o100000u32 }) | (if ro { 0o444u32 } else { 0o666u32 });
                        return CoreResult::Ok(Metadata {
                            is_dir,
                            is_file,
                            is_symlink,
                            mode,
                            nlink,
                            len: (sz_hi << 32) | sz_lo,
                            dev: vol,
                            ino: (idx_hi << 32) | idx_lo,
                            atime_secs: atime_secs as i64,
                            atime_nanos: atime_nanos as i64,
                            mtime_secs: mtime_secs as i64,
                            mtime_nanos: mtime_nanos as i64,
                            ctime_secs: mtime_secs as i64,
                            ctime_nanos: mtime_nanos as i64,
                            birthtime_secs: ctime_secs as i64,
                            birthtime_nanos: ctime_nanos as i64,
                        });
                    }
                    return CoreResult::Err(Error::last_os_error());
                }
                if !self.path.is_empty() {
                    return metadata(self.path.as_str());
                }
                return CoreResult::Err(Error::from(ErrorKind::InvalidInput));
            }
            #[cfg(not(windows))]
            {
                if (self.fp as usize) != 0 {
                    let mut st: [u64; 20] = [0u64; 20];
                    let base = st.as_mut_ptr() as *mut u8;
                    if unsafe { c_fstat(fileno(self.fp), base) } == 0 {
                        return CoreResult::Ok(metadata_from_stat_buf(base as *const u8));
                    }
                    return CoreResult::Err(Error::last_os_error());
                }
                if !self.path.is_empty() {
                    return metadata(self.path.as_str());
                }
                CoreResult::Err(Error::from(ErrorKind::InvalidInput))
            }
        }
        fn __read_impl(&self, buf: &mut [u8]) -> Result<usize> {
            #[cfg(windows)]
            {
                if !__win_valid_handle(self.fp) {
                    return CoreResult::Err(Error::from(ErrorKind::InvalidInput));
                }
                if buf.is_empty() { return CoreResult::Ok(0); }
                let to_read = if buf.len() > 0x7FFF_FFFFusize { 0x7FFF_FFFFu32 } else { buf.len() as u32 };
                let mut nread: u32 = 0;
                if unsafe { ReadFile(self.fp, buf.as_mut_ptr(), to_read, &mut nread as *mut u32, 0 as *mut u8) } == 0 {
                    let err = unsafe { GetLastError() };
                    if err == 109 { return CoreResult::Ok(0); }
                    return CoreResult::Err(Error::from_raw_os_error(err as i32));
                }
                return CoreResult::Ok(nread as usize);
            }
            #[cfg(not(windows))]
            {
                if (self.fp as usize) == 0 {
                    return CoreResult::Err(Error::from(ErrorKind::InvalidInput));
                }
                let n = unsafe { c_read(fileno(self.fp), buf.as_mut_ptr(), buf.len()) };
                if n < 0 {
                    CoreResult::Err(Error::last_os_error())
                } else {
                    CoreResult::Ok(n as usize)
                }
            }
        }
        fn __write_impl(&self, buf: &[u8]) -> Result<usize> {
            #[cfg(windows)]
            {
                if !__win_valid_handle(self.fp) {
                    return CoreResult::Err(Error::from(ErrorKind::InvalidInput));
                }
                if buf.is_empty() { return CoreResult::Ok(0); }
                let to_write = if buf.len() > 0x7FFF_FFFFusize { 0x7FFF_FFFFu32 } else { buf.len() as u32 };
                let mut written: u32 = 0;
                if unsafe { WriteFile(self.fp, buf.as_ptr(), to_write, &mut written as *mut u32, 0 as *mut u8) } == 0 {
                    return CoreResult::Err(Error::last_os_error());
                }
                return CoreResult::Ok(written as usize);
            }
            #[cfg(not(windows))]
            {
                if (self.fp as usize) == 0 {
                    return CoreResult::Err(Error::from(ErrorKind::InvalidInput));
                }
                let n = unsafe { c_write(fileno(self.fp), buf.as_ptr(), buf.len()) };
                if n < 0 {
                    CoreResult::Err(Error::last_os_error())
                } else {
                    CoreResult::Ok(n as usize)
                }
            }
        }
        fn __flush_impl(&self) -> Result<()> {
            CoreResult::Ok(())
        }
        fn __seek_impl(&self, pos: SeekFrom) -> Result<u64> {
            #[cfg(windows)]
            {
                if !__win_valid_handle(self.fp) {
                    return CoreResult::Err(Error::from(ErrorKind::InvalidInput));
                }
                let (off, method): (i64, u32) = match pos {
                    SeekFrom::Start(n) => (n as i64, 0),
                    SeekFrom::Current(n) => (n, 1),
                    SeekFrom::End(n) => (n, 2),
                };
                let mut new_pos: i64 = 0;
                if unsafe { SetFilePointerEx(self.fp, off, &mut new_pos as *mut i64, method) } == 0 {
                    return CoreResult::Err(Error::last_os_error());
                }
                return CoreResult::Ok(new_pos as u64);
            }
            #[cfg(not(windows))]
            {
                if (self.fp as usize) == 0 {
                    return CoreResult::Err(Error::from(ErrorKind::InvalidInput));
                }
                let (off, whence) = match pos {
                    SeekFrom::Start(n) => (n as i64, 0),
                    SeekFrom::Current(n) => (n, 1),
                    SeekFrom::End(n) => (n, 2),
                };
                let cur = unsafe { c_lseek(fileno(self.fp), off, whence) };
                if cur < 0 {
                    CoreResult::Err(Error::last_os_error())
                } else {
                    CoreResult::Ok(cur as u64)
                }
            }
        }
    }

    impl crate::ops::Drop for File {
        fn drop(&mut self) {
            #[cfg(windows)]
            {
                if __win_valid_handle(self.fp) {
                    unsafe { let _ = CloseHandle(self.fp); }
                    self.fp = 0 as *mut u8;
                }
            }
            #[cfg(not(windows))]
            {
                if (self.fp as usize) != 0 {
                    unsafe { let _ = fclose(self.fp); }
                    self.fp = 0 as *mut u8;
                }
            }
        }
    }

    impl Read for File {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> { self.__read_impl(buf) }
    }
    impl Write for File {
        fn write(&mut self, buf: &[u8]) -> Result<usize> { self.__write_impl(buf) }
        fn flush(&mut self) -> Result<()> { self.__flush_impl() }
    }
    impl Seek for File {
        fn seek(&mut self, pos: SeekFrom) -> Result<u64> { self.__seek_impl(pos) }
    }
    impl Read for &File {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> { self.__read_impl(buf) }
    }
    impl Write for &File {
        fn write(&mut self, buf: &[u8]) -> Result<usize> { self.__write_impl(buf) }
        fn flush(&mut self) -> Result<()> { self.__flush_impl() }
    }
    impl Seek for &File {
        fn seek(&mut self, pos: SeekFrom) -> Result<u64> { self.__seek_impl(pos) }
    }
    impl Read for crate::sync::Arc<File> {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> { self.__read_impl(buf) }
    }
    impl Write for crate::sync::Arc<File> {
        fn write(&mut self, buf: &[u8]) -> Result<usize> { self.__write_impl(buf) }
        fn flush(&mut self) -> Result<()> { self.__flush_impl() }
    }
    impl Seek for crate::sync::Arc<File> {
        fn seek(&mut self, pos: SeekFrom) -> Result<u64> { self.__seek_impl(pos) }
    }

    #[derive(Clone, Debug)]
    pub struct OpenOptions {
        read_: bool,
        write_: bool,
        append_: bool,
        truncate_: bool,
        create_: bool,
        create_new_: bool,
        mode_: crate::option::Option<u32>,
        custom_flags_: i32,
        access_mode_: crate::option::Option<u32>,
        share_mode_: crate::option::Option<u32>,
        attributes_: u32,
        security_qos_flags_: u32,
    }
    impl OpenOptions {
        pub fn new() -> OpenOptions {
            OpenOptions {
                read_: false,
                write_: false,
                append_: false,
                truncate_: false,
                create_: false,
                create_new_: false,
                mode_: crate::option::Option::None,
                custom_flags_: 0,
                access_mode_: crate::option::Option::None,
                share_mode_: crate::option::Option::None,
                attributes_: 0,
                security_qos_flags_: 0,
            }
        }
        pub fn __set_mode(&mut self, mode: u32) {
            self.mode_ = crate::option::Option::Some(mode);
        }
        pub fn __set_custom_flags(&mut self, flags: i32) {
            self.custom_flags_ = flags;
        }
        pub fn __set_access_mode(&mut self, access: u32) {
            self.access_mode_ = crate::option::Option::Some(access);
        }
        pub fn __set_share_mode(&mut self, share: u32) {
            self.share_mode_ = crate::option::Option::Some(share);
        }
        pub fn __set_attributes(&mut self, attrs: u32) {
            self.attributes_ = attrs;
        }
        pub fn __set_security_qos_flags(&mut self, flags: u32) {
            self.security_qos_flags_ = flags;
        }
        pub fn read(&mut self, read: bool) -> &mut OpenOptions { self.read_ = read; self }
        pub fn write(&mut self, write: bool) -> &mut OpenOptions { self.write_ = write; self }
        pub fn append(&mut self, append: bool) -> &mut OpenOptions { self.append_ = append; self }
        pub fn truncate(&mut self, truncate: bool) -> &mut OpenOptions { self.truncate_ = truncate; self }
        pub fn create(&mut self, create: bool) -> &mut OpenOptions { self.create_ = create; self }
        pub fn create_new(&mut self, create_new: bool) -> &mut OpenOptions { self.create_new_ = create_new; self }
        pub fn open<P: crate::convert::AsRef<Path>>(&self, path: P) -> Result<File> {
            let p_str = <P as crate::convert::AsRef<Path>>::as_ref(&path).as_str();
            let p_cstr = match CString::new(p_str.as_bytes()) {
                CoreResult::Ok(c) => c,
                CoreResult::Err(_) => return CoreResult::Err(Error::from(ErrorKind::InvalidInput)),
            };
            #[cfg(windows)]
            {
                let access: u32 = match self.access_mode_ {
                    crate::option::Option::Some(a) => a,
                    crate::option::Option::None => {
                        let mut a: u32 = 0;
                        if self.read_ { a |= 0x8000_0000u32; }
                        if self.write_ { a |= 0x4000_0000u32; }
                        if self.append_ { a |= 0x0004u32; }
                        if a == 0 { a = 0x8000_0000u32; }
                        a
                    }
                };
                let share: u32 = match self.share_mode_ {
                    crate::option::Option::Some(s) => s,
                    crate::option::Option::None => 7u32,
                };
                let disp: u32 = if self.create_new_ {
                    1u32
                } else if self.create_ && self.truncate_ {
                    2u32
                } else if self.create_ {
                    4u32
                } else if self.truncate_ {
                    5u32
                } else {
                    3u32
                };
                let mut flags_attrs: u32 = (self.custom_flags_ as u32) | self.attributes_ | self.security_qos_flags_;
                if flags_attrs == 0 {
                    flags_attrs = 0x80u32;
                }
                let h = unsafe {
                    CreateFileA(
                        p_cstr.as_ptr(),
                        access,
                        share,
                        0 as *mut u8,
                        disp,
                        flags_attrs,
                        0 as *mut u8,
                    )
                };
                if !__win_valid_handle(h) {
                    return CoreResult::Err(Error::last_os_error());
                }
                return CoreResult::Ok(File { fp: h, path: String::from(p_str) });
            }
            #[cfg(not(windows))]
            {
                #[cfg(target_os = "macos")]
                let (o_creat, o_excl, o_trunc, o_append, o_cloexec): (i32, i32, i32, i32, i32) =
                    (0x0200, 0x0800, 0x0400, 0x0008, 0x01000000);
                #[cfg(not(target_os = "macos"))]
                let (o_creat, o_excl, o_trunc, o_append, o_cloexec): (i32, i32, i32, i32, i32) =
                    (0o100, 0o200, 0o1000, 0o2000, 0o2000000);
                let access: i32 = if self.read_ && (self.write_ || self.append_) {
                    2
                } else if self.write_ || self.append_ {
                    1
                } else {
                    0
                };
                let mut flags: i32 = access | self.custom_flags_ | o_cloexec;
                if self.create_new_ {
                    flags |= o_creat | o_excl;
                } else if self.create_ {
                    flags |= o_creat;
                }
                if self.truncate_ {
                    flags |= o_trunc;
                }
                if self.append_ {
                    flags |= o_append;
                }
                let perm: u32 = match self.mode_ {
                    crate::option::Option::Some(m) => m,
                    crate::option::Option::None => 0o666u32,
                };
                let fd = unsafe { c_open(p_cstr.as_ptr(), flags, perm) };
                if fd < 0 {
                    return CoreResult::Err(Error::last_os_error());
                }
                let mode = if self.append_ {
                    if self.read_ { "a+b\0" } else { "ab\0" }
                } else if self.write_ {
                    if self.read_ { "r+b\0" } else { "wb\0" }
                } else {
                    "rb\0"
                };
                let fp = unsafe { fdopen(fd, mode.as_ptr() as *const crate::ffi::c_char) };
                if (fp as usize) == 0 {
                    let err = Error::last_os_error();
                    unsafe { let _ = c_close(fd); }
                    return CoreResult::Err(err);
                }
                CoreResult::Ok(File { fp, path: String::from(p_str) })
            }
        }
    }

    pub fn read<P: crate::convert::AsRef<Path>>(path: P) -> Result<Vec<u8>> {
        let mut f = File::open(path)?;
        let mut out: Vec<u8> = Vec::new();
        let _ = f.read_to_end(&mut out)?;
        CoreResult::Ok(out)
    }

    pub fn read_to_string<P: crate::convert::AsRef<Path>>(path: P) -> Result<String> {
        let mut f = File::open(path)?;
        let mut out = String::new();
        let _ = f.read_to_string(&mut out)?;
        CoreResult::Ok(out)
    }

    pub fn write<P: crate::convert::AsRef<Path>, C: crate::convert::AsRef<[u8]>>(path: P, contents: C) -> Result<()> {
        let mut f = File::create(path)?;
        f.write_all(<C as crate::convert::AsRef<[u8]>>::as_ref(&contents))
    }

    pub fn remove_file<P: crate::convert::AsRef<Path>>(path: P) -> Result<()> {
        let c = match CString::new(<P as crate::convert::AsRef<Path>>::as_ref(&path).as_str().as_bytes()) {
            CoreResult::Ok(c) => c,
            CoreResult::Err(_) => return CoreResult::Err(Error::from(ErrorKind::InvalidInput)),
        };
        #[cfg(windows)]
        {
            if unsafe { DeleteFileA(c.as_ptr()) } != 0 {
                CoreResult::Ok(())
            } else {
                CoreResult::Err(Error::last_os_error())
            }
        }
        #[cfg(not(windows))]
        {
            if unsafe { remove(c.as_ptr()) } == 0 {
                CoreResult::Ok(())
            } else {
                CoreResult::Err(Error::last_os_error())
            }
        }
    }

    pub fn create_dir<P: crate::convert::AsRef<Path>>(path: P) -> Result<()> {
        let c = match CString::new(<P as crate::convert::AsRef<Path>>::as_ref(&path).as_str().as_bytes()) {
            CoreResult::Ok(c) => c,
            CoreResult::Err(_) => return CoreResult::Err(Error::from(ErrorKind::InvalidInput)),
        };
        #[cfg(windows)]
        {
            if unsafe { CreateDirectoryA(c.as_ptr(), 0 as *mut u8) } != 0 {
                CoreResult::Ok(())
            } else {
                CoreResult::Err(Error::last_os_error())
            }
        }
        #[cfg(not(windows))]
        {
            if unsafe { mkdir(c.as_ptr(), 0o755) } == 0 {
                CoreResult::Ok(())
            } else {
                CoreResult::Err(Error::last_os_error())
            }
        }
    }

    pub fn create_dir_all<P: crate::convert::AsRef<Path>>(path: P) -> Result<()> {
        let s = <P as crate::convert::AsRef<Path>>::as_ref(&path).as_str();
        if s.is_empty() || exists(s) {
            return CoreResult::Ok(());
        }
        let bs = s.as_bytes();
        let mut i: usize = 1;
        while i <= bs.len() {
            let is_sep = i == bs.len() || bs[i] == b'/' || (cfg!(windows) && bs[i] == b'\\');
            if is_sep {
                let prefix = &s[..i];
                let is_drive = cfg!(windows) && prefix.len() == 2 && prefix.as_bytes()[1] == b':';
                if !prefix.is_empty() && !is_drive && !exists(prefix) {
                    let _ = create_dir(prefix);
                }
            }
            i += 1;
        }
        if exists(s) {
            CoreResult::Ok(())
        } else {
            CoreResult::Err(Error::from(ErrorKind::Other))
        }
    }

    pub fn remove_dir<P: crate::convert::AsRef<Path>>(path: P) -> Result<()> {
        let c = match CString::new(<P as crate::convert::AsRef<Path>>::as_ref(&path).as_str().as_bytes()) {
            CoreResult::Ok(c) => c,
            CoreResult::Err(_) => return CoreResult::Err(Error::from(ErrorKind::InvalidInput)),
        };
        #[cfg(windows)]
        {
            if unsafe { RemoveDirectoryA(c.as_ptr()) } != 0 {
                CoreResult::Ok(())
            } else {
                CoreResult::Err(Error::last_os_error())
            }
        }
        #[cfg(not(windows))]
        {
            if unsafe { rmdir(c.as_ptr()) } == 0 {
                CoreResult::Ok(())
            } else {
                CoreResult::Err(Error::last_os_error())
            }
        }
    }

    pub fn remove_dir_all<P: crate::convert::AsRef<Path>>(path: P) -> Result<()> {
        let p = <P as crate::convert::AsRef<Path>>::as_ref(&path);
        if let CoreResult::Ok(rd) = read_dir(p) {
            for ent in rd {
                if let CoreResult::Ok(e) = ent {
                    let ep = e.path();
                    let is_d = match e.file_type() {
                        CoreResult::Ok(ft) => ft.is_dir(),
                        CoreResult::Err(_) => false,
                    };
                    if is_d {
                        let _ = remove_dir_all(ep.as_path());
                    } else {
                        let _ = remove_file(ep.as_path());
                    }
                }
            }
        }
        remove_dir(p)
    }

    pub fn copy<P: crate::convert::AsRef<Path>, Q: crate::convert::AsRef<Path>>(from: P, to: Q) -> Result<u64> {
        let data = read(from)?;
        let len = data.len() as u64;
        write(to, &data)?;
        CoreResult::Ok(len)
    }

    #[derive(Clone, Debug)]
    pub struct DirBuilder {
        recursive_: bool,
        mode_: u32,
    }
    impl DirBuilder {
        pub fn new() -> DirBuilder {
            DirBuilder { recursive_: false, mode_: 0o777 }
        }
        pub fn recursive(&mut self, recursive: bool) -> &mut DirBuilder {
            self.recursive_ = recursive;
            self
        }
        pub fn __set_mode(&mut self, mode: u32) {
            self.mode_ = mode;
        }
        pub fn create<P: crate::convert::AsRef<Path>>(&self, path: P) -> Result<()> {
            let p = <P as crate::convert::AsRef<Path>>::as_ref(&path);
            if self.recursive_ {
                create_dir_all(p)?;
            } else {
                create_dir(p)?;
            }
            #[cfg(not(windows))]
            if self.mode_ != 0o777 {
                if let CoreResult::Ok(c_path) = CString::new(p.as_str().as_bytes()) {
                    unsafe { let _ = chmod(c_path.as_ptr(), self.mode_); }
                }
            }
            CoreResult::Ok(())
        }
    }

    pub fn exists<P: crate::convert::AsRef<Path>>(path: P) -> bool {
        match CString::new(<P as crate::convert::AsRef<Path>>::as_ref(&path).as_str().as_bytes()) {
            #[cfg(windows)]
            CoreResult::Ok(c) => unsafe { GetFileAttributesA(c.as_ptr()) != 0xFFFF_FFFFu32 },
            #[cfg(not(windows))]
            CoreResult::Ok(c) => unsafe { access(c.as_ptr(), 0) == 0 },
            CoreResult::Err(_) => false,
        }
    }
}

