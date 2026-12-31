/// The standard streams as the system has them, and pipes.
pub(crate) mod __std_streams {
    #[cfg(has_descriptors)]
    pub use self::descriptors::*;
    #[cfg(windows)]
    pub use self::windows::*;

    #[cfg(has_descriptors)]
    mod descriptors {
        use crate::ffi::c_int;
        use crate::fs::File;
        use crate::io::{self, BorrowedCursor, IoSlice, IoSliceMut, Read, Write};
        use crate::mem::ManuallyDrop;
        use crate::os::fd::{AsRawFd, FromRawFd, OwnedFd};

        pub const INPUT_SIZE: usize = 8 * 1024;
        const EBADF: i32 = 9;

        /// Gives `closed` for a stream that the process does not have.
        fn if_open<T>(result: io::Result<T>, closed: T) -> io::Result<T> {
            match result {
                Err(e) if e.raw_os_error() == Some(EBADF) => Ok(closed),
                result => result,
            }
        }
        fn size_of(bufs: &[IoSlice<'_>]) -> usize {
            bufs.iter().map(|b| b.len()).sum()
        }

        /// A standard stream. If it is closed, it is empty and takes everything.
        pub struct Stream(c_int);

        impl Stream {
            pub const fn new(number: c_int) -> Stream {
                Stream(number)
            }
            fn file(&self) -> ManuallyDrop<File> {
                // SAFETY: the file is not dropped, so the descriptor stays open.
                unsafe { ManuallyDrop::new(File::from_raw_fd(self.0)) }
            }
        }
        impl Read for Stream {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                if_open(self.file().read(buf), 0)
            }
            fn read_buf(&mut self, cursor: BorrowedCursor<'_, u8>) -> io::Result<()> {
                if_open(self.file().read_buf(cursor), ())
            }
            fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
                if_open(self.file().read_vectored(bufs), 0)
            }
            fn is_read_vectored(&self) -> bool {
                true
            }
        }
        impl Write for Stream {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                if_open(self.file().write(buf), buf.len())
            }
            fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
                if_open(self.file().write_vectored(bufs), size_of(bufs))
            }
            fn is_write_vectored(&self) -> bool {
                true
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        pub fn is_terminal(stream: &impl AsRawFd) -> bool {
            unsafe extern "C" {
                fn isatty(fd: c_int) -> c_int;
            }
            unsafe { isatty(stream.as_raw_fd()) != 0 }
        }

        #[derive(Debug)]
        pub struct FileDesc(pub OwnedFd);
        pub type Pipe = FileDesc;

        impl FileDesc {
            pub fn file(&self) -> ManuallyDrop<File> {
                // SAFETY: the file is not dropped, so the descriptor stays with `self`.
                unsafe { ManuallyDrop::new(File::from_raw_fd(self.0.as_raw_fd())) }
            }
        }
        #[cfg(unix)]
        pub fn pipe() -> io::Result<(Pipe, Pipe)> {
            let (reader, writer) = crate::__process_unix::new_pipe()?;
            Ok((FileDesc(reader), FileDesc(writer)))
        }
        #[cfg(not(unix))]
        pub fn pipe() -> io::Result<(Pipe, Pipe)> {
            Err(io::Error::__UNSUPPORTED)
        }
    }

    #[cfg(windows)]
    mod windows {
        use crate::ffi::c_void;
        use crate::fs::File;
        use crate::io::{self, __win_cvt, Error, ErrorKind, Read, Write};
        use crate::mem::ManuallyDrop;
        use crate::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
        use crate::ptr;

        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetStdHandle(number: u32) -> RawHandle;
            fn GetConsoleMode(handle: RawHandle, mode: *mut u32) -> i32;
            fn GetConsoleOutputCP() -> u32;
            fn SetLastError(code: u32);
            #[rustfmt::skip]
            fn ReadConsoleW(
                console: RawHandle, buf: *mut u16, size: u32, read: *mut u32, control: *const Control,
            ) -> i32;
            #[rustfmt::skip]
            fn WriteConsoleW(
                console: RawHandle, buf: *const u16, size: u32, written: *mut u32, reserved: *const c_void,
            ) -> i32;
            #[rustfmt::skip]
            fn CreatePipe(
                read: *mut RawHandle, write: *mut RawHandle, attributes: *const c_void, size: u32,
            ) -> i32;
        }
        /// `CONSOLE_READCONSOLE_CONTROL`.
        #[repr(C)]
        struct Control {
            size: u32,
            initial: u32,
            /// The control characters that end the input.
            wakeup: u32,
            state: u32,
        }

        /// The UTF-16 units that go to or come from a console at once.
        const UNITS: usize = 4096;
        /// Has room for the text of that many units.
        pub const INPUT_SIZE: usize = 3 * UNITS;
        const ERROR_INVALID_HANDLE: i32 = 6;
        const ERROR_OPERATION_ABORTED: i32 = 995;
        const CP_UTF8: u32 = 65001;
        const CTRL_Z: u16 = 0x1a;
        const NOT_UTF8: Error = Error::__const(
            ErrorKind::InvalidData,
            "Windows stdio in console mode does not support writing non-UTF-8 byte sequences",
        );
        const NOT_UTF16: Error = Error::__const(
            ErrorKind::InvalidData,
            "Windows stdin in console mode does not support non-UTF-16 input; encountered unpaired surrogate",
        );

        /// The handle of the standard stream with this number.
        pub fn handle(number: i32) -> RawHandle {
            unsafe { GetStdHandle((-10 - number) as u32) }
        }
        fn is_console(handle: RawHandle) -> bool {
            let mut mode = 0;
            unsafe { GetConsoleMode(handle, &mut mode) != 0 }
        }
        fn if_open(result: io::Result<usize>, closed: usize) -> io::Result<usize> {
            match result {
                Err(e) if e.raw_os_error() == Some(ERROR_INVALID_HANDLE) => Ok(closed),
                result => result,
            }
        }

        /// A standard stream: bytes, or text if it is a console.
        pub struct Stream {
            number: i32,
            /// The start of a character that is not complete, or its end that did not fit.
            kept: [u8; 4],
            count: usize,
            /// The first half of a character from the console.
            surrogate: Option<u16>,
        }

        impl Stream {
            pub const fn new(number: i32) -> Stream {
                Stream { number, kept: [0; 4], count: 0, surrogate: None }
            }
            /// The stream as a file, unless the process does not have it.
            fn file(&self) -> Option<ManuallyDrop<File>> {
                let handle = handle(self.number);
                if handle.is_null() || handle.addr() == usize::MAX {
                    return None;
                }
                // SAFETY: the file is not dropped, so the handle stays open.
                Some(unsafe { ManuallyDrop::new(File::from_raw_handle(handle)) })
            }

            fn write_text(&mut self, console: RawHandle, buf: &[u8]) -> io::Result<usize> {
                if self.count > 0 {
                    // The character is completed byte by byte.
                    self.kept[self.count] = buf[0];
                    self.count += 1;
                    match crate::str::from_utf8(&self.kept[..self.count]) {
                        Ok(text) => {
                            self.count = 0;
                            write_units(console, text)?;
                        }
                        Err(e) if e.error_len().is_none() => {}
                        Err(_) => {
                            self.count = 0;
                            return Err(NOT_UTF8);
                        }
                    }
                    return Ok(1);
                }
                match crate::str::from_utf8(&buf[..buf.len().min(UNITS)]) {
                    Ok(text) => write_units(console, text),
                    Err(e) if e.valid_up_to() > 0 => {
                        let valid = &buf[..e.valid_up_to()];
                        write_units(console, unsafe { crate::str::from_utf8_unchecked(valid) })
                    }
                    Err(e) if e.error_len().is_none() => {
                        (self.kept[0], self.count) = (buf[0], 1);
                        Ok(1)
                    }
                    Err(_) => Err(NOT_UTF8),
                }
            }

            /// Reads text into `buf`, which has room for a character.
            fn read_text(&mut self, console: RawHandle, buf: &mut [u8]) -> io::Result<usize> {
                let mut units = [0u16; UNITS];
                let most = (buf.len() / 3).clamp(1, UNITS - 1);
                loop {
                    let start = match self.surrogate.take() {
                        Some(first) => {
                            units[0] = first;
                            1
                        }
                        None => 0,
                    };
                    let end = most.max(start + 1);
                    let read = read_units(console, &mut units[start..end])?;
                    let mut units = &units[..start + read];
                    if let [rest @ .., last @ 0xd800..=0xdbff] = units {
                        if read > 0 {
                            self.surrogate = Some(*last);
                            units = rest;
                        }
                    }
                    if units.is_empty() && self.surrogate.is_some() {
                        continue;
                    }
                    let mut written = 0;
                    for c in char::decode_utf16(units.iter().copied()) {
                        let c = c.map_err(|_| NOT_UTF16)?;
                        written += c.encode_utf8(&mut buf[written..]).len();
                    }
                    return Ok(written);
                }
            }
        }

        impl Write for Stream {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                let Some(mut file) = self.file() else {
                    return Ok(buf.len());
                };
                let handle = file.as_raw_handle();
                if is_console(handle) && unsafe { GetConsoleOutputCP() } != CP_UTF8 {
                    return if buf.is_empty() { Ok(0) } else { self.write_text(handle, buf) };
                }
                if_open(file.write(buf), buf.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        impl Read for Stream {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                let Some(mut file) = self.file() else {
                    return Ok(0);
                };
                let handle = file.as_raw_handle();
                if buf.is_empty() || !is_console(handle) {
                    return if_open(file.read(buf), 0);
                }
                if self.count == 0 && buf.len() >= 4 {
                    return self.read_text(handle, buf);
                }
                // A character can be longer than the buffer.
                if self.count == 0 {
                    let mut character = [0; 4];
                    self.count = self.read_text(handle, &mut character)?;
                    self.kept = character;
                }
                let n = self.count.min(buf.len());
                buf[..n].copy_from_slice(&self.kept[..n]);
                self.kept.copy_within(n.., 0);
                self.count -= n;
                Ok(n)
            }
        }

        /// Reads what the user has typed, up to a line or Ctrl-Z.
        fn read_units(console: RawHandle, units: &mut [u16]) -> io::Result<usize> {
            let size = size_of::<Control>() as u32;
            let control = Control { size, initial: 0, wakeup: 1 << CTRL_Z, state: 0 };
            let (to, most, mut read) = (units.as_mut_ptr(), units.len() as u32, 0);
            loop {
                unsafe { SetLastError(0) };
                __win_cvt(unsafe { ReadConsoleW(console, to, most, &mut read, &control) })?;
                // Ctrl-C ends the call, but not the input.
                let code = Error::last_os_error().raw_os_error();
                if read != 0 || code != Some(ERROR_OPERATION_ABORTED) {
                    break;
                }
            }
            let read = read as usize;
            Ok(read - usize::from(units[..read].last() == Some(&CTRL_Z)))
        }
        /// Writes the text, or the start of it, and returns the length of what was written.
        fn write_units(console: RawHandle, text: &str) -> io::Result<usize> {
            let units: Vec<u16> = text.encode_utf16().collect();
            let write = |units: &[u16]| {
                let (from, size, mut written) = (units.as_ptr(), units.len() as u32, 0);
                __win_cvt(unsafe { WriteConsoleW(console, from, size, &mut written, ptr::null()) })?;
                Ok::<usize, Error>(written as usize)
            };
            let mut left = write(&units)?;
            if let Some(0xdc00..=0xdfff) = units.get(left) {
                // The rest of a character that was cut into halves.
                let _ = write(&units[left..left + 1]);
                left += 1;
            }
            let mut len = 0;
            for c in text.chars() {
                if left == 0 {
                    break;
                }
                left -= c.len_utf16();
                len += c.len_utf8();
            }
            Ok(len)
        }

        pub fn is_terminal(stream: &impl AsRawHandle) -> bool {
            is_console(stream.as_raw_handle())
        }

        #[derive(Debug)]
        pub struct Handle(pub OwnedHandle);
        pub type Pipe = Handle;

        impl Handle {
            pub fn file(&self) -> ManuallyDrop<File> {
                // SAFETY: the file is not dropped, so the handle stays with `self`.
                unsafe { ManuallyDrop::new(File::from_raw_handle(self.0.as_raw_handle())) }
            }
        }
        pub fn pipe() -> io::Result<(Pipe, Pipe)> {
            pipe_of(0)
        }
        /// A pipe that holds `size` bytes, or as many as the system likes.
        pub fn pipe_of(size: u32) -> io::Result<(Pipe, Pipe)> {
            let (mut read, mut write) = (ptr::null_mut(), ptr::null_mut());
            __win_cvt(unsafe { CreatePipe(&mut read, &mut write, ptr::null(), size) })?;
            // SAFETY: the call has made both handles.
            unsafe {
                Ok((Handle(OwnedHandle::from_raw_handle(read)), Handle(OwnedHandle::from_raw_handle(write))))
            }
        }
    }
}
