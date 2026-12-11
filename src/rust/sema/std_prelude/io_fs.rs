pub mod io {
    use crate::option::Option;
    use crate::result::Result as CoreResult;
    use crate::string::String;
    use crate::vec::Vec;

    extern "C" {
        pub fn read(fd: i32, buf: *mut u8, count: usize) -> isize;
        pub fn write(fd: i32, buf: *const u8, count: usize) -> isize;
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
        Other,
    }

    #[derive(Clone, Debug)]
    pub struct Error {
        kind_: ErrorKind,
        msg_: String,
    }

    impl Error {
        pub fn new<E: crate::fmt::Display>(kind: ErrorKind, error: E) -> Error {
            Error {
                kind_: kind,
                msg_: format!("{}", error),
            }
        }
        pub fn other<E: crate::fmt::Display>(error: E) -> Error {
            Error::new(ErrorKind::Other, error)
        }
        pub fn from(kind: ErrorKind) -> Error {
            Error {
                kind_: kind,
                msg_: String::new(),
            }
        }
        pub fn from_raw_os_error(code: i32) -> Error {
            Error {
                kind_: ErrorKind::Other,
                msg_: format!("os error {}", code),
            }
        }
        pub fn last_os_error() -> Error {
            Error::from(ErrorKind::Other)
        }
        pub fn kind(&self) -> ErrorKind {
            self.kind_
        }
    }

    impl crate::convert::From<ErrorKind> for Error {
        fn from(kind: ErrorKind) -> Error { Error::from(kind) }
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

    pub trait Read {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize>;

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

        fn bytes(self) -> Bytes<Self>
        where
            Self: crate::marker::Sized,
        {
            Bytes { inner: self }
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
    }

    pub trait Seek {
        fn seek(&mut self, pos: SeekFrom) -> Result<u64>;
        fn stream_position(&mut self) -> Result<u64> {
            self.seek(SeekFrom::Current(0))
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

    impl<R: Read> Read for &mut R {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            (**self).read(buf)
        }
    }

    impl<W: Write> Write for &mut W {
        fn write(&mut self, buf: &[u8]) -> Result<usize> {
            (**self).write(buf)
        }
        fn flush(&mut self) -> Result<()> {
            (**self).flush()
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

    pub struct BufWriter<W: Write> {
        inner: W,
        buf: Vec<u8>,
    }
    impl<W: Write> BufWriter<W> {
        pub fn new(inner: W) -> BufWriter<W> {
            BufWriter { inner, buf: Vec::with_capacity(8192) }
        }
        pub fn with_capacity(capacity: usize, inner: W) -> BufWriter<W> {
            BufWriter { inner, buf: Vec::with_capacity(capacity) }
        }
        pub fn get_ref(&self) -> &W { &self.inner }
        pub fn get_mut(&mut self) -> &mut W { &mut self.inner }
        pub fn into_inner(mut self) -> CoreResult<W, Error> {
            self.flush()?;
            CoreResult::Ok(self.inner)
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
                self.inner.write_all(self.buf.as_slice())?;
                self.buf.clear();
            }
            self.inner.flush()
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
            let n = unsafe { write(1, buf.as_ptr(), buf.len()) };
            if n < 0 { CoreResult::Err(Error::from(ErrorKind::Other)) } else { CoreResult::Ok(n as usize) }
        }
        fn flush(&mut self) -> Result<()> { CoreResult::Ok(()) }
    }
    impl Write for StdoutLock {
        fn write(&mut self, buf: &[u8]) -> Result<usize> { stdout().write(buf) }
        fn flush(&mut self) -> Result<()> { CoreResult::Ok(()) }
    }

    pub struct Stderr;
    pub struct StderrLock;
    pub fn stderr() -> Stderr { Stderr }
    impl Stderr {
        pub fn lock(&self) -> StderrLock { StderrLock }
    }
    impl Write for Stderr {
        fn write(&mut self, buf: &[u8]) -> Result<usize> {
            let n = unsafe { write(2, buf.as_ptr(), buf.len()) };
            if n < 0 { CoreResult::Err(Error::from(ErrorKind::Other)) } else { CoreResult::Ok(n as usize) }
        }
        fn flush(&mut self) -> Result<()> { CoreResult::Ok(()) }
    }
    impl Write for StderrLock {
        fn write(&mut self, buf: &[u8]) -> Result<usize> { stderr().write(buf) }
        fn flush(&mut self) -> Result<()> { CoreResult::Ok(()) }
    }

    pub struct Stdin;
    pub fn stdin() -> Stdin { Stdin }
    impl Read for Stdin {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            let n = unsafe { read(0, buf.as_mut_ptr(), buf.len()) };
            if n < 0 { CoreResult::Err(Error::from(ErrorKind::Other)) } else { CoreResult::Ok(n as usize) }
        }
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

    pub mod prelude {
        pub use super::{BufRead, Read, Seek, Write};
    }
}

pub mod path {
    use crate::ffi::{OsStr, OsString};
    use crate::option::Option;
    use crate::string::String;

    pub const MAIN_SEPARATOR: char = '/';
    pub const MAIN_SEPARATOR_STR: &str = "/";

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
        pub fn to_str(&self) -> Option<&str> {
            self.as_os_str().to_str()
        }
        pub fn to_string_lossy(&self) -> crate::borrow::Cow<str> {
            self.as_os_str().to_string_lossy()
        }
        pub fn to_path_buf(&self) -> PathBuf {
            PathBuf { inner: String::from(self.as_str()) }
        }
        pub fn is_absolute(&self) -> bool {
            self.as_str().starts_with("/")
        }
        pub fn is_relative(&self) -> bool {
            !self.is_absolute()
        }
        pub fn parent(&self) -> Option<&Path> {
            let s = self.as_str();
            let bs = s.as_bytes();
            let mut end = bs.len();
            while end > 1 && bs[end - 1] == b'/' {
                end -= 1;
            }
            if end == 0 || (end == 1 && bs[0] == b'/') {
                return Option::None;
            }
            let mut i = end;
            while i > 0 {
                i -= 1;
                if bs[i] == b'/' {
                    let p = if i == 0 { &s[..1] } else { &s[..i] };
                    return Option::Some(Path::from_str(p));
                }
            }
            Option::Some(Path::from_str(""))
        }
        pub fn file_name(&self) -> Option<&OsStr> {
            let s = self.as_str();
            let bs = s.as_bytes();
            let mut end = bs.len();
            while end > 0 && bs[end - 1] == b'/' {
                end -= 1;
            }
            if end == 0 {
                return Option::None;
            }
            let mut i = end;
            while i > 0 {
                i -= 1;
                if bs[i] == b'/' {
                    return Option::Some(OsStr::from_str(&s[i + 1..end]));
                }
            }
            Option::Some(OsStr::from_str(&s[..end]))
        }
        pub fn extension(&self) -> Option<&OsStr> {
            let fname = self.file_name()?.to_str()?;
            let bs = fname.as_bytes();
            let mut i = bs.len();
            while i > 0 {
                i -= 1;
                if bs[i] == b'.' {
                    if i == 0 { return Option::None; }
                    return Option::Some(OsStr::from_str(&fname[i + 1..]));
                }
            }
            Option::None
        }
        pub fn file_stem(&self) -> Option<&OsStr> {
            let fname = self.file_name()?.to_str()?;
            let bs = fname.as_bytes();
            let mut i = bs.len();
            while i > 0 {
                i -= 1;
                if bs[i] == b'.' {
                    if i == 0 { return Option::Some(OsStr::from_str(fname)); }
                    return Option::Some(OsStr::from_str(&fname[..i]));
                }
            }
            Option::Some(OsStr::from_str(fname))
        }
        pub fn join<P: crate::convert::AsRef<Path>>(&self, path: P) -> PathBuf {
            let mut buf = self.to_path_buf();
            buf.push(path);
            buf
        }
        pub fn with_extension(&self, extension: &str) -> PathBuf {
            let mut buf = self.to_path_buf();
            let _ = buf.set_extension(extension);
            buf
        }
        pub fn display(&self) -> Display {
            Display { path: self }
        }
        pub fn exists(&self) -> bool {
            crate::fs::exists(self)
        }
    }

    impl crate::cmp::PartialEq for Path {
        fn eq(&self, other: &Path) -> bool { self.as_str() == other.as_str() }
    }
    impl crate::cmp::Eq for Path {}
    impl crate::cmp::PartialOrd for Path {
        fn partial_cmp(&self, other: &Path) -> Option<crate::cmp::Ordering> {
            Option::Some(crate::cmp::Ord::cmp(self, other))
        }
    }
    impl crate::cmp::Ord for Path {
        fn cmp(&self, other: &Path) -> crate::cmp::Ordering {
            crate::cmp::Ord::cmp(self.as_str(), other.as_str())
        }
    }
    impl crate::hash::Hash for Path {
        fn hash<H: crate::hash::Hasher>(&self, state: &mut H) {
            crate::hash::Hash::hash(self.as_str(), state);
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

    #[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub struct PathBuf {
        pub inner: String,
    }
    impl PathBuf {
        pub fn new() -> PathBuf { PathBuf { inner: String::new() } }
        pub fn as_path(&self) -> &Path { Path::from_str(self.inner.as_str()) }
        pub fn push<P: crate::convert::AsRef<Path>>(&mut self, path: P) {
            let other = <P as crate::convert::AsRef<Path>>::as_ref(&path).as_str();
            if other.starts_with("/") {
                self.inner = String::from(other);
            } else {
                if !self.inner.is_empty() && !self.inner.as_str().ends_with("/") {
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
        pub fn set_extension(&mut self, extension: &str) -> bool {
            let s = self.inner.as_str();
            let bs = s.as_bytes();
            let mut dot: Option<usize> = Option::None;
            let mut i = bs.len();
            while i > 0 {
                i -= 1;
                if bs[i] == b'/' { break; }
                if bs[i] == b'.' {
                    dot = Option::Some(i);
                    break;
                }
            }
            if let Option::Some(d) = dot {
                self.inner.truncate(d);
            }
            if !extension.is_empty() {
                self.inner.push('.');
                self.inner.push_str(extension);
            }
            true
        }
        pub fn into_os_string(self) -> OsString { OsString { inner: self.inner } }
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
    impl crate::convert::From<OsString> for PathBuf {
        fn from(s: OsString) -> PathBuf { PathBuf { inner: s.inner } }
    }
    impl crate::convert::From<&OsStr> for PathBuf {
        fn from(s: &OsStr) -> PathBuf { PathBuf { inner: String::from(s.to_str().unwrap_or("")) } }
    }
    impl crate::convert::From<&Path> for PathBuf {
        fn from(p: &Path) -> PathBuf { p.to_path_buf() }
    }
    impl crate::convert::From<&PathBuf> for PathBuf {
        fn from(p: &PathBuf) -> PathBuf { p.clone() }
    }
    impl crate::fmt::Debug for PathBuf {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Debug::fmt(&self.inner, f)
        }
    }
}

pub mod fs {
    use crate::ffi::CString;
    use crate::io::{Error, ErrorKind, Read, Result, Seek, SeekFrom, Write};
    use crate::path::Path;
    use crate::result::Result as CoreResult;
    use crate::string::String;
    use crate::vec::Vec;

    extern "C" {
        fn fopen(path: *const i8, mode: *const i8) -> *mut u8;
        fn fread(ptr: *mut u8, size: usize, nmemb: usize, stream: *mut u8) -> usize;
        fn fwrite(ptr: *const u8, size: usize, nmemb: usize, stream: *mut u8) -> usize;
        fn fclose(stream: *mut u8) -> i32;
        fn fflush(stream: *mut u8) -> i32;
        fn fseek(stream: *mut u8, offset: isize, whence: i32) -> i32;
        fn ftell(stream: *mut u8) -> isize;
        fn remove(path: *const i8) -> i32;
        fn rmdir(path: *const i8) -> i32;
        fn access(path: *const i8, mode: i32) -> i32;
        fn mkdir(path: *const i8, mode: u32) -> i32;
    }

    pub struct Permissions {
        readonly: bool,
    }
    impl Permissions {
        pub fn readonly(&self) -> bool { self.readonly }
        pub fn set_readonly(&mut self, readonly: bool) { self.readonly = readonly; }
    }

    pub struct Metadata {
        is_dir: bool,
        is_file: bool,
        len: u64,
    }
    impl Metadata {
        pub fn is_dir(&self) -> bool { self.is_dir }
        pub fn is_file(&self) -> bool { self.is_file }
        pub fn len(&self) -> u64 { self.len }
        pub fn permissions(&self) -> Permissions { Permissions { readonly: false } }
    }

    pub fn metadata<P: crate::convert::AsRef<Path>>(path: P) -> Result<Metadata> {
        let p_cstr = match CString::new(<P as crate::convert::AsRef<Path>>::as_ref(&path).as_str().as_bytes()) {
            CoreResult::Ok(c) => c,
            CoreResult::Err(_) => return CoreResult::Err(Error::from(ErrorKind::InvalidInput)),
        };
        if unsafe { access(p_cstr.as_ptr(), 0) } == 0 {
            CoreResult::Ok(Metadata { is_dir: true, is_file: true, len: 0u64 })
        } else {
            CoreResult::Err(Error::from(ErrorKind::NotFound))
        }
    }

    pub struct File {
        fp: *mut u8,
    }

    impl File {
        fn open_mode<P: crate::convert::AsRef<Path>>(path: P, mode: &str) -> Result<File> {
            let p_cstr = match CString::new(<P as crate::convert::AsRef<Path>>::as_ref(&path).as_str().as_bytes()) {
                CoreResult::Ok(c) => c,
                CoreResult::Err(_) => return CoreResult::Err(Error::from(ErrorKind::InvalidInput)),
            };
            let m_cstr = match CString::new(mode.as_bytes()) {
                CoreResult::Ok(c) => c,
                CoreResult::Err(_) => return CoreResult::Err(Error::from(ErrorKind::InvalidInput)),
            };
            let fp = unsafe { fopen(p_cstr.as_ptr(), m_cstr.as_ptr()) };
            if (fp as usize) == 0 {
                CoreResult::Err(Error::from(ErrorKind::NotFound))
            } else {
                CoreResult::Ok(File { fp })
            }
        }
        pub fn open<P: crate::convert::AsRef<Path>>(path: P) -> Result<File> {
            File::open_mode(path, "rb")
        }
        pub fn create<P: crate::convert::AsRef<Path>>(path: P) -> Result<File> {
            File::open_mode(path, "wb")
        }
        pub fn options() -> OpenOptions {
            OpenOptions::new()
        }
    }

    impl crate::ops::Drop for File {
        fn drop(&mut self) {
            if (self.fp as usize) != 0 {
                unsafe { let _ = fclose(self.fp); }
                self.fp = 0 as *mut u8;
            }
        }
    }

    impl Read for File {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            let n = unsafe { fread(buf.as_mut_ptr(), 1, buf.len(), self.fp) };
            CoreResult::Ok(n)
        }
    }

    impl Write for File {
        fn write(&mut self, buf: &[u8]) -> Result<usize> {
            let n = unsafe { fwrite(buf.as_ptr(), 1, buf.len(), self.fp) };
            CoreResult::Ok(n)
        }
        fn flush(&mut self) -> Result<()> {
            let _ = unsafe { fflush(self.fp) };
            CoreResult::Ok(())
        }
    }

    impl Seek for File {
        fn seek(&mut self, pos: SeekFrom) -> Result<u64> {
            let (off, whence) = match pos {
                SeekFrom::Start(n) => (n as isize, 0),
                SeekFrom::Current(n) => (n as isize, 1),
                SeekFrom::End(n) => (n as isize, 2),
            };
            if unsafe { fseek(self.fp, off, whence) } != 0 {
                return CoreResult::Err(Error::from(ErrorKind::Other));
            }
            let cur = unsafe { ftell(self.fp) };
            if cur < 0 { CoreResult::Err(Error::from(ErrorKind::Other)) } else { CoreResult::Ok(cur as u64) }
        }
    }

    #[derive(Clone, Debug)]
    pub struct OpenOptions {
        read_: bool,
        write_: bool,
        append_: bool,
        truncate_: bool,
        create_: bool,
    }
    impl OpenOptions {
        pub fn new() -> OpenOptions {
            OpenOptions { read_: false, write_: false, append_: false, truncate_: false, create_: false }
        }
        pub fn read(&mut self, read: bool) -> &mut OpenOptions { self.read_ = read; self }
        pub fn write(&mut self, write: bool) -> &mut OpenOptions { self.write_ = write; self }
        pub fn append(&mut self, append: bool) -> &mut OpenOptions { self.append_ = append; self }
        pub fn truncate(&mut self, truncate: bool) -> &mut OpenOptions { self.truncate_ = truncate; self }
        pub fn create(&mut self, create: bool) -> &mut OpenOptions { self.create_ = create; self }
        pub fn open<P: crate::convert::AsRef<Path>>(&self, path: P) -> Result<File> {
            let mode = if self.append_ {
                if self.read_ { "a+b" } else { "ab" }
            } else if self.write_ && self.truncate_ {
                if self.read_ { "w+b" } else { "wb" }
            } else if self.write_ {
                if self.read_ { "r+b" } else { "wb" }
            } else {
                "rb"
            };
            File::open_mode(path, mode)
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
        if unsafe { remove(c.as_ptr()) } == 0 {
            CoreResult::Ok(())
        } else {
            CoreResult::Err(Error::from(ErrorKind::NotFound))
        }
    }

    pub fn create_dir<P: crate::convert::AsRef<Path>>(path: P) -> Result<()> {
        let c = match CString::new(<P as crate::convert::AsRef<Path>>::as_ref(&path).as_str().as_bytes()) {
            CoreResult::Ok(c) => c,
            CoreResult::Err(_) => return CoreResult::Err(Error::from(ErrorKind::InvalidInput)),
        };
        if unsafe { mkdir(c.as_ptr(), 0o755) } == 0 {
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
        if unsafe { rmdir(c.as_ptr()) } == 0 {
            CoreResult::Ok(())
        } else {
            CoreResult::Err(Error::from(ErrorKind::Other))
        }
    }

    pub fn remove_dir_all<P: crate::convert::AsRef<Path>>(path: P) -> Result<()> {
        remove_dir(path)
    }

    pub fn exists<P: crate::convert::AsRef<Path>>(path: P) -> bool {
        match CString::new(<P as crate::convert::AsRef<Path>>::as_ref(&path).as_str().as_bytes()) {
            CoreResult::Ok(c) => unsafe { access(c.as_ptr(), 0) == 0 },
            CoreResult::Err(_) => false,
        }
    }
}

