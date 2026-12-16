//! Streams (C99 7.19.2, 7.19.3): each a `FILE` object in the program's
//! memory, keyed by its address, whose descriptor, buffered input and
//! indicators the interpreter keeps. Output writes through to the descriptor.

use alloc::collections::VecDeque;
use alloc::format;
use alloc::vec::Vec;

use crate::c5::error::C5Error;
use crate::c5::host::{Host, OpenHow};

use super::scan::{self, Input};
use super::{AccessKind, Libc, LoadKind, Memory, Varargs, load_from_memory};

pub(super) const NAMES: &[&str] = &[
    "fopen",
    "fdopen",
    "tmpfile",
    "fclose",
    "fflush",
    "fputs",
    "puts",
    "fputc",
    "putc",
    "putchar",
    "fwrite",
    "remove",
    "fgetc",
    "getc",
    "getc_unlocked",
    "getchar",
    "getchar_unlocked",
    "ungetc",
    "fgets",
    "fread",
    "getline",
    "getdelim",
    "feof",
    "ferror",
    "clearerr",
    "fseek",
    "fseeko",
    "_fseeki64",
    "ftell",
    "ftello",
    "_ftelli64",
    "rewind",
    "setvbuf",
    "setbuf",
];

/// `errno` values, as every target numbers them: a stream that cannot seek,
/// a bad descriptor, a bad argument, and an output error.
const ESPIPE: i32 = 29;
const EBADF: i32 = 9;
const EINVAL: i32 = 22;
const EIO: i32 = 5;

pub(super) struct Stream {
    pub(super) fd: i64,
    /// Characters read from the descriptor or pushed back, next first.
    pending: VecDeque<u8>,
    /// How many of `pending`'s first characters were pushed back.
    pushed: usize,
    /// Whether the descriptor is in the Microsoft CRT's text mode.
    pub(super) text: bool,
    pub(super) eof: bool,
    pub(super) error: bool,
    /// Whether the stream was opened for output.
    writable: bool,
    /// The `errno` value of a write that failed since the stream was last flushed.
    unflushed: Option<i32>,
}

impl Stream {
    pub(super) fn new(fd: i64, writable: bool, text: bool) -> Self {
        Self {
            fd,
            pending: VecDeque::new(),
            pushed: 0,
            text,
            eof: false,
            error: false,
            writable,
            unflushed: None,
        }
    }

    /// The next character; none at end-of-file, which sets the indicator
    /// that later reads return at (7.19.7.1p2), or on a read error. In text
    /// mode CR LF reads as LF, and CTRL+Z ends a file or pipe.
    pub(super) fn getc<H: Host>(&mut self, host: &mut H) -> Option<u8> {
        if self.pushed > 0 {
            self.pushed -= 1;
            return self.pending.pop_front();
        }
        let c = self.next(host)?;
        if !self.text {
            return Some(c);
        }
        match c {
            b'\r' => match self.next(host) {
                Some(b'\n') => Some(b'\n'),
                Some(d) => {
                    self.pending.push_front(d);
                    Some(b'\r')
                }
                None => {
                    self.eof = false;
                    Some(b'\r')
                }
            },
            super::fd::CTRL_Z if !super::fd::is_device(host, self.fd) => {
                self.pending.push_front(c);
                self.eof = true;
                None
            }
            c => Some(c),
        }
    }

    fn next<H: Host>(&mut self, host: &mut H) -> Option<u8> {
        if let Some(c) = self.pending.pop_front() {
            return Some(c);
        }
        if self.eof {
            return None;
        }
        let mut buf = [0u8; 4096];
        match host.read(self.fd, &mut buf) {
            n if n < 0 => {
                self.error = true;
                None
            }
            0 => {
                self.eof = true;
                None
            }
            n => {
                self.pending.extend(&buf[..super::host_index(n)]);
                self.pending.pop_front()
            }
        }
    }

    /// Push `c` back (7.19.7.11), clearing the end-of-file indicator.
    pub(super) fn ungetc(&mut self, c: u8) {
        self.unget(c);
        self.eof = false;
    }

    fn unget(&mut self, c: u8) {
        self.pending.push_front(c);
        self.pushed += 1;
    }

    /// The bytes of the file read past the stream's position: a new-line
    /// pushed back in text mode stands for a carriage return and new-line.
    fn ahead(&self) -> i64 {
        let pushed = self.pending.iter().take(self.pushed);
        let pairs = pushed.filter(|&&c| self.text && c == b'\n').count();
        (self.pending.len() + pairs) as i64
    }
}

struct StreamInput<'a, H> {
    stream: &'a mut Stream,
    host: &'a mut H,
}

impl<H: Host> Input for StreamInput<'_, H> {
    fn get(&mut self) -> Option<u8> {
        self.stream.getc(self.host)
    }

    fn unget(&mut self, c: u8) {
        self.stream.unget(c);
    }
}

/// The stream `file` names, taken out of the table while a call uses it.
fn take(mem: &mut Memory, file: i64) -> Result<Stream, C5Error> {
    mem.streams
        .remove(&super::host_index(file))
        .ok_or_else(|| C5Error::Runtime(format!("vm_ssa: 0x{file:x} is not an open stream")))
}

/// `fscanf` on the stream `file`.
pub(super) fn scan_stream<H: Host>(
    mem: &mut Memory,
    host: &mut H,
    file: i64,
    fmt: &[u8],
    args: Varargs<'_>,
) -> Result<i64, C5Error> {
    let mut stream = take(mem, file)?;
    let mut input = StreamInput {
        stream: &mut stream,
        host,
    };
    let n = scan::scan(fmt, &mut input, args, mem);
    mem.streams.insert(super::host_index(file), stream);
    n
}

/// Write all of `bytes` to `fd`: the count written, and the `errno` value of a failure.
pub(super) fn write_all<H: Host>(host: &mut H, fd: i64, bytes: &[u8]) -> (usize, Option<i32>) {
    let mut done = 0;
    while done < bytes.len() {
        match host.write(fd, &bytes[done..]) {
            n if n > 0 => done += super::host_index(n),
            n => return (done, Some(if n < 0 { -n as i32 } else { EIO })),
        }
    }
    (done, None)
}

/// Write `bytes` to the stream `file`: the count written. A failure sets the error indicator
/// and `errno` (C17 7.21.7.3). One of the descriptor, which a buffered stream meets when it
/// writes its buffer, is reported again by the next fflush, fclose, fseek, or rewind; a
/// stream not open for output fails at once, as the C libraries' do.
pub(super) fn put<H: Host>(
    mem: &mut Memory,
    host: &mut H,
    name: &str,
    file: i64,
    bytes: &[u8],
) -> Result<usize, C5Error> {
    let s = stream(mem, name, file)?;
    if !s.writable {
        s.error = true;
        mem.set_errno(EBADF);
        return Ok(0);
    }
    let (done, failed) = super::fd::write_all(host, s.fd, bytes, s.text);
    if let Some(e) = failed {
        s.error = true;
        s.unflushed = Some(e);
        mem.set_errno(e);
    }
    Ok(done)
}

/// fflush of `file` (C17 7.21.5.2): EOF for a failure of the host or of an unflushed write.
fn flush<H: Host>(mem: &mut Memory, host: &mut H, name: &str, file: i64) -> Result<i64, C5Error> {
    let s = stream(mem, name, file)?;
    let rc = host.flush(s.fd);
    let failed = s.unflushed.take().or((rc < 0).then(|| -rc as i32));
    let Some(e) = failed else {
        return Ok(0);
    };
    s.error = true;
    mem.set_errno(e);
    Ok(-1)
}

fn arg(name: &str, args: &[i64], i: usize) -> Result<i64, C5Error> {
    (args.get(i).copied())
        .ok_or_else(|| C5Error::Runtime(format!("vm_ssa: {name}: missing argument {}", i + 1)))
}

fn stream<'m>(mem: &'m mut Memory, name: &str, file: i64) -> Result<&'m mut Stream, C5Error> {
    mem.streams
        .get_mut(&super::host_index(file))
        .ok_or_else(|| {
            C5Error::Runtime(format!("vm_ssa: {name}: 0x{file:x} is not an open stream"))
        })
}

/// Characters through the first `delim`, at most `max`; `None` when the
/// stream ends or fails before the first.
fn line<H: Host>(s: &mut Stream, host: &mut H, delim: Option<u8>, max: usize) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    while out.len() < max {
        match s.getc(host) {
            Some(c) => {
                out.push(c);
                if Some(c) == delim {
                    break;
                }
            }
            None if out.is_empty() => return None,
            None => break,
        }
    }
    Some(out)
}

/// The stream functions by name; `None` for any other name.
pub(super) fn call<H: Host>(
    name: &str,
    args: &[i64],
    mem: &mut Memory,
    host: &mut H,
) -> Option<Result<i64, C5Error>> {
    if !NAMES.contains(&name) {
        return None;
    }
    Some(run(name, args, mem, host))
}

/// A `FILE` object in the program's memory for the open descriptor `fd`.
fn open_stream(mem: &mut Memory, fd: i64, writable: bool) -> i64 {
    let file = super::guest_alloc(mem, Some(super::STDIO_FILE_BYTES as u64));
    if file != 0 {
        let text = mem.text_mode(fd);
        (mem.streams).insert(super::host_index(file), Stream::new(fd, writable, text));
    }
    file
}

fn run<H: Host>(name: &str, args: &[i64], mem: &mut Memory, host: &mut H) -> Result<i64, C5Error> {
    let long32 = mem.target.long_width_bytes() == 4 && name != "_fseeki64";
    let long_offset = |v: i64| if long32 { v as i32 as i64 } else { v };
    match name {
        "fopen" => {
            let path = mem.c_string(super::host_index(arg(name, args, 0)?))?;
            let mode = mem.c_string(super::host_index(arg(name, args, 1)?))?;
            let Some(how) = OpenHow::of_fopen_mode(&alloc::string::String::from_utf8_lossy(&mode))
            else {
                mem.set_errno(EINVAL);
                return Ok(0);
            };
            let fd = host.open_how(&alloc::string::String::from_utf8_lossy(&path), how);
            if fd < 0 {
                mem.set_errno(-fd as i32);
                return Ok(0);
            }
            mem.set_text_mode(fd, !mode.contains(&b'b'));
            Ok(open_stream(mem, fd, how.write))
        }
        // POSIX `fdopen`: the descriptor keeps the access it was opened with, and the
        // stream takes output only as its mode says.
        "fdopen" => {
            let fd = arg(name, args, 0)?;
            if fd < 0 {
                mem.set_errno(EBADF);
                return Ok(0);
            }
            let mode = mem.c_string(super::host_index(arg(name, args, 1)?))?;
            let how = OpenHow::of_fopen_mode(&alloc::string::String::from_utf8_lossy(&mode));
            Ok(open_stream(mem, fd, how.is_none_or(|h| h.write)))
        }
        "tmpfile" => {
            let fd = host.tmpfile();
            if fd < 0 {
                mem.set_errno(-fd as i32);
                return Ok(0);
            }
            mem.set_text_mode(fd, false);
            Ok(open_stream(mem, fd, true))
        }
        "fclose" => {
            let file = arg(name, args, 0)?;
            let rc = flush(mem, host, name, file)?;
            let s = take(mem, file)?;
            if s.fd > 2 {
                mem.closed(s.fd);
                host.close(s.fd);
            }
            Ok(rc)
        }
        // C17 7.21.5.2p2: a null pointer flushes every stream.
        "fflush" => {
            let file = arg(name, args, 0)?;
            if file != 0 {
                return flush(mem, host, name, file);
            }
            let files: Vec<usize> = mem.streams.keys().copied().collect();
            let mut rc = 0;
            for f in files {
                rc = rc.min(flush(mem, host, name, f as i64)?);
            }
            Ok(rc)
        }
        // A string or character the stream does not take all of is EOF (C17 7.21.7.3,
        // 7.21.7.4, 7.21.7.9); fwrite counts the elements written whole (7.21.8.2).
        "fputs" | "puts" => {
            let mut text = super::cstring_arg(name, args, 0, mem)?;
            let file = if name == "puts" {
                text.push(b'\n');
                mem.std_stream(1)
            } else {
                arg(name, args, 1)?
            };
            Ok(if put(mem, host, name, file, &text)? == text.len() {
                0
            } else {
                -1
            })
        }
        "fputc" | "putc" | "putchar" => {
            let c = arg(name, args, 0)? as u8;
            let file = if name == "putchar" {
                mem.std_stream(1)
            } else {
                arg(name, args, 1)?
            };
            Ok(if put(mem, host, name, file, &[c])? == 1 {
                i64::from(c)
            } else {
                -1
            })
        }
        "fwrite" => {
            let (buf, size, n) = super::libc_three_arg(name, args)?;
            let file = arg(name, args, 3)?;
            let bytes = mem.read_bytes(buf, size.saturating_mul(n))?.to_vec();
            let done = put(mem, host, name, file, &bytes)?;
            Ok(done.checked_div(size).unwrap_or(0) as i64)
        }
        "remove" => {
            let path = mem.c_string(super::host_index(arg(name, args, 0)?))?;
            let rc = host.remove(&alloc::string::String::from_utf8_lossy(&path));
            if rc < 0 {
                mem.set_errno(-rc as i32);
                return Ok(-1);
            }
            Ok(0)
        }
        "fgetc" | "getc" | "getc_unlocked" | "getchar" | "getchar_unlocked" => {
            let file = if name.starts_with("getchar") {
                mem.std_stream(0)
            } else {
                arg(name, args, 0)?
            };
            Ok(stream(mem, name, file)?.getc(host).map_or(-1, i64::from))
        }
        // C99 7.19.7.11: EOF is not pushed back.
        "ungetc" => {
            let c = arg(name, args, 0)? as i32;
            let s = stream(mem, name, arg(name, args, 1)?)?;
            if c == -1 {
                return Ok(-1);
            }
            s.ungetc(c as u8);
            Ok(i64::from(c as u8))
        }
        // C99 7.19.7.2: at most n - 1 characters through a new-line; null
        // when the stream ends before the first, the array unchanged.
        "fgets" => {
            let (buf, n) = (arg(name, args, 0)?, arg(name, args, 1)? as i32);
            if n <= 0 {
                return Ok(0);
            }
            let s = stream(mem, name, arg(name, args, 2)?)?;
            let Some(mut text) = line(s, host, Some(b'\n'), n as usize - 1) else {
                return Ok(0);
            };
            text.push(0);
            mem.write_checked(super::host_index(buf), &text)?;
            Ok(buf)
        }
        "fread" => {
            let (buf, size, count) = (
                arg(name, args, 0)?,
                arg(name, args, 1)?,
                arg(name, args, 2)?,
            );
            let total = super::host_index_u64((size as u64).saturating_mul(count as u64));
            if total == 0 {
                return Ok(0);
            }
            let s = stream(mem, name, arg(name, args, 3)?)?;
            let text = line(s, host, None, total).unwrap_or_default();
            mem.write_checked(super::host_index(buf), &text)?;
            Ok((text.len() / super::host_index(size)) as i64)
        }
        // POSIX.1-2008: the line through `delim` into `*lineptr`, grown as
        // glibc grows it, from 120 bytes, doubling.
        "getline" | "getdelim" => {
            let (lineptr, np) = (
                super::host_index(arg(name, args, 0)?),
                super::host_index(arg(name, args, 1)?),
            );
            let (delim, file) = if name == "getline" {
                (b'\n', arg(name, args, 2)?)
            } else {
                (arg(name, args, 2)? as u8, arg(name, args, 3)?)
            };
            let s = stream(mem, name, file)?;
            let Some(mut text) = line(s, host, Some(delim), usize::MAX) else {
                return Ok(-1);
            };
            let len = text.len() as i64;
            text.push(0);
            mem.check_data_access(lineptr, 8, AccessKind::Read)?;
            mem.check_data_access(np, 8, AccessKind::Read)?;
            let mut buf = load_from_memory(mem, lineptr, LoadKind::I64)?;
            let mut cap = load_from_memory(mem, np, LoadKind::I64)? as u64;
            if buf == 0 || cap < text.len() as u64 {
                cap = cap.max(120);
                while cap < text.len() as u64 {
                    cap *= 2;
                }
                buf = super::dispatch_callext("realloc", &[buf, cap as i64], mem, host)?;
                if buf == 0 {
                    return Ok(-1);
                }
                mem.write_checked(lineptr, &buf.to_le_bytes())?;
                mem.write_checked(np, &cap.to_le_bytes())?;
            }
            mem.write_checked(super::host_index(buf), &text)?;
            Ok(len)
        }
        // A true indicator is glibc's and Apple's 1, msvcrt's flag bit:
        // `_IOEOF` 0x10, `_IOERR` 0x20.
        "feof" | "ferror" => {
            let windows = Libc::of(mem.target) == Libc::Ucrt;
            let s = stream(mem, name, arg(name, args, 0)?)?;
            let (set, bit) = if name == "feof" {
                (s.eof, 0x10)
            } else {
                (s.error, 0x20)
            };
            Ok(if !set {
                0
            } else if windows {
                bit
            } else {
                1
            })
        }
        "clearerr" => {
            let s = stream(mem, name, arg(name, args, 0)?)?;
            s.eof = false;
            s.error = false;
            Ok(0)
        }
        // C99 7.19.9.2: pushed-back characters are discarded, and the
        // position is the file's less what was read ahead.
        "fseek" | "fseeko" | "_fseeki64" | "rewind" => {
            let file = arg(name, args, 0)?;
            let (offset, whence) = if name == "rewind" {
                (0, 0)
            } else {
                (long_offset(arg(name, args, 1)?), arg(name, args, 2)? as i32)
            };
            let windows = Libc::of(mem.target) == Libc::Ucrt;
            let s = stream(mem, name, file)?;
            let ahead = if whence == 1 { s.ahead() } else { 0 };
            s.pending.clear();
            s.pushed = 0;
            s.eof = false;
            if name == "rewind" {
                s.error = false;
            }
            let fd = s.fd;
            // The flush before the seek sets errno; glibc and Apple's libc then do not
            // seek, and fseek fails, while msvcrt seeks.
            if let Some(e) = s.unflushed.take() {
                mem.set_errno(e);
                if !windows {
                    return Ok(if name == "rewind" { 0 } else { -1 });
                }
            }
            if host.seek(fd, offset - ahead, whence) < 0 {
                mem.set_errno(ESPIPE);
                return Ok(-1);
            }
            Ok(0)
        }
        "ftell" | "ftello" | "_ftelli64" => {
            let s = stream(mem, name, arg(name, args, 0)?)?;
            let ahead = s.ahead();
            let fd = s.fd;
            match host.seek(fd, 0, 1) {
                p if p < 0 => {
                    mem.set_errno(ESPIPE);
                    Ok(-1)
                }
                p => Ok(p - ahead),
            }
        }
        // setvbuf and setbuf: the interpreter's streams write through.
        _ => Ok(0),
    }
}
