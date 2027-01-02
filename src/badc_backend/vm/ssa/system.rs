//! `time`, `clock` and `difftime` (C99 7.23.2) over the host's clocks,
//! `rand` and `srand` (7.20.2) as each target's C library generates,
//! `strerror` and `perror` (7.21.6.2, 7.19.10.4) with its messages,
//! `signal` (7.14.1.1), and POSIX calls that ask for what a program run by
//! the interpreter does not have.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_backend::host::Host;
use crate::badc_codegen::error::C5Error;

use super::{Libc, Memory};

pub(super) const NAMES: &[&str] = &[
    "time",
    "clock",
    "clock_gettime",
    "clock_getres",
    "difftime",
    "rand",
    "srand",
    "strerror",
    "strerror_r",
    "__xpg_strerror_r",
    "perror",
    "CCRandomGenerateBytes",
    "BCryptGenRandom",
    "pthread_threadid_np",
    "GetCurrentThreadId",
    "syscall",
    "signal",
    "isatty",
    "_isatty",
    "sysconf",
    "getauxval",
    "sysctlbyname",
    "sched_getaffinity",
    "pthread_attr_init",
    "pthread_attr_setstacksize",
    "pthread_attr_destroy",
    "pthread_create",
    "pthread_self",
    "pthread_equal",
    "__pthread_register_cancel",
    "__pthread_unregister_cancel",
];

/// The generator `rand` draws from, in the target's C library's form.
pub(super) enum Rand {
    /// glibc's additive feedback generator `random()`, of degree 31.
    Glibc { r: [u32; 31], f: usize, b: usize },
    /// Apple's libc: Park and Miller's minimal standard generator.
    Apple(u64),
    /// msvcrt's linear congruential generator.
    Msvcrt(u32),
}

impl Rand {
    /// The generator as seeded with 1, the seed before any `srand`.
    pub(super) fn new(libc: Libc) -> Self {
        let mut g = match libc {
            Libc::Glibc => Rand::Glibc {
                r: [0; 31],
                f: 3,
                b: 0,
            },
            Libc::Apple => Rand::Apple(1),
            Libc::Ucrt => Rand::Msvcrt(1),
        };
        g.seed(1);
        g
    }

    fn seed(&mut self, seed: u32) {
        match self {
            // glibc's srandom_r: the state from the minimal standard
            // generator, then 310 values discarded.
            Rand::Glibc { r, f, b } => {
                let mut word = i64::from(seed.max(1));
                r[0] = word as u32;
                for slot in r.iter_mut().skip(1) {
                    word = 16807 * (word % 127773) - 2836 * (word / 127773);
                    if word < 0 {
                        word += 2147483647;
                    }
                    *slot = word as u32;
                }
                (*f, *b) = (3, 0);
                for _ in 0..310 {
                    self.next();
                }
            }
            Rand::Apple(next) => *next = u64::from(seed),
            Rand::Msvcrt(hold) => *hold = seed,
        }
    }

    fn next(&mut self) -> i64 {
        match self {
            Rand::Glibc { r, f, b } => {
                r[*f] = r[*f].wrapping_add(r[*b]);
                let v = r[*f] >> 1;
                *f = (*f + 1) % 31;
                *b = (*b + 1) % 31;
                i64::from(v)
            }
            Rand::Apple(next) => {
                let x = if *next == 0 { 123459876 } else { *next as i64 };
                let mut x = 16807 * (x % 127773) - 2836 * (x / 127773);
                if x < 0 {
                    x += 0x7fff_ffff;
                }
                *next = x as u64;
                x % 0x8000_0000
            }
            Rand::Msvcrt(hold) => {
                *hold = hold.wrapping_mul(214013).wrapping_add(2531011);
                i64::from(*hold >> 16 & 0x7fff)
            }
        }
    }
}

/// The message `strerror` gives for `errnum`, in the target's C library's
/// words; the C libraries number most errors alike up to `ERANGE`.
fn message(libc: Libc, errnum: i32) -> String {
    let shared = [
        "Operation not permitted",
        "No such file or directory",
        "No such process",
        "Interrupted system call",
        "Input/output error",
        "No such device or address",
        "Argument list too long",
        "Exec format error",
        "Bad file descriptor",
        "No child processes",
        "Resource temporarily unavailable",
        "Cannot allocate memory",
        "Permission denied",
        "Bad address",
        "Block device required",
        "Device or resource busy",
        "File exists",
        "Invalid cross-device link",
        "No such device",
        "Not a directory",
        "Is a directory",
        "Invalid argument",
        "Too many open files in system",
        "Too many open files",
        "Inappropriate ioctl for device",
        "Text file busy",
        "File too large",
        "No space left on device",
        "Illegal seek",
        "Read-only file system",
        "Too many links",
        "Broken pipe",
        "Numerical argument out of domain",
        "Numerical result out of range",
    ];
    let known = |table: &[&str], first: i32| {
        usize::try_from(errnum - first)
            .ok()
            .and_then(|i| table.get(i))
            .map(|s| String::from(*s))
    };
    let text = match libc {
        Libc::Glibc => match errnum {
            0 => Some("Success".into()),
            1..=34 => known(&shared, 1),
            // TODO: glibc's messages past ELOOP.
            _ => known(
                &[
                    "Resource deadlock avoided",
                    "File name too long",
                    "No locks available",
                    "Function not implemented",
                    "Directory not empty",
                    "Too many levels of symbolic links",
                ],
                35,
            ),
        },
        Libc::Apple => match errnum {
            0 => Some("Undefined error: 0".into()),
            6 => Some("Device not configured".into()),
            11 => Some("Resource deadlock avoided".into()),
            12 => Some("Cannot allocate memory".into()),
            16 => Some("Resource busy".into()),
            18 => Some("Cross-device link".into()),
            19 => Some("Operation not supported by device".into()),
            29 => Some("Illegal seek".into()),
            34 => Some("Result too large".into()),
            1..=34 => known(&shared, 1),
            _ => known(APPLE_PAST_ERANGE, 35),
        },
        Libc::Ucrt => known(MSVCRT, 0),
    };
    text.unwrap_or_else(|| match libc {
        Libc::Glibc => format!("Unknown error {errnum}"),
        Libc::Apple => format!("Unknown error: {errnum}"),
        Libc::Ucrt => "Unknown error".into(),
    })
}

/// Apple's libc's messages from `EAGAIN` (35), measured natively.
const APPLE_PAST_ERANGE: &[&str] = &[
    "Resource temporarily unavailable",
    "Operation now in progress",
    "Operation already in progress",
    "Socket operation on non-socket",
    "Destination address required",
    "Message too long",
    "Protocol wrong type for socket",
    "Protocol not available",
    "Protocol not supported",
    "Socket type not supported",
    "Operation not supported",
    "Protocol family not supported",
    "Address family not supported by protocol family",
    "Address already in use",
    "Can't assign requested address",
    "Network is down",
    "Network is unreachable",
    "Network dropped connection on reset",
    "Software caused connection abort",
    "Connection reset by peer",
    "No buffer space available",
    "Socket is already connected",
    "Socket is not connected",
    "Can't send after socket shutdown",
    "Too many references: can't splice",
    "Operation timed out",
    "Connection refused",
    "Too many levels of symbolic links",
    "File name too long",
    "Host is down",
    "No route to host",
    "Directory not empty",
    "Too many processes",
    "Too many users",
    "Disc quota exceeded",
    "Stale NFS file handle",
    "Too many levels of remote in path",
    "RPC struct is bad",
    "RPC version wrong",
    "RPC prog. not avail",
    "Program version wrong",
    "Bad procedure for program",
    "No locks available",
    "Function not implemented",
    "Inappropriate file type or format",
    "Authentication error",
    "Need authenticator",
    "Device power is off",
    "Device error",
    "Value too large to be stored in data type",
    "Bad executable (or shared library)",
    "Bad CPU type in executable",
    "Shared library version mismatch",
    "Malformed Mach-o file",
    "Operation canceled",
    "Identifier removed",
    "No message of desired type",
    "Illegal byte sequence",
    "Attribute not found",
    "Bad message",
    "EMULTIHOP (Reserved)",
    "No message available on STREAM",
    "ENOLINK (Reserved)",
    "No STREAM resources",
    "Not a STREAM",
    "Protocol error",
    "STREAM ioctl timeout",
    "Operation not supported on socket",
    "Policy not found",
    "State not recoverable",
    "Previous owner died",
    "Interface output queue is full",
    "Capabilities insufficient",
];

/// msvcrt's `_sys_errlist`.
const MSVCRT: &[&str] = &[
    "No error",
    "Operation not permitted",
    "No such file or directory",
    "No such process",
    "Interrupted function call",
    "Input/output error",
    "No such device or address",
    "Arg list too long",
    "Exec format error",
    "Bad file descriptor",
    "No child processes",
    "Resource temporarily unavailable",
    "Not enough space",
    "Permission denied",
    "Bad address",
    "Unknown error",
    "Resource device",
    "File exists",
    "Improper link",
    "No such device",
    "Not a directory",
    "Is a directory",
    "Invalid argument",
    "Too many open files in system",
    "Too many open files",
    "Inappropriate I/O control operation",
    "Unknown error",
    "File too large",
    "No space left on device",
    "Invalid seek",
    "Read-only file system",
    "Too many links",
    "Broken pipe",
    "Domain error",
    "Result too large",
    "Unknown error",
    "Resource deadlock avoided",
    "Unknown error",
    "Filename too long",
    "No locks available",
    "Function not implemented",
    "Directory not empty",
    "Illegal byte sequence",
];

pub(super) fn arg(name: &str, args: &[i64], i: usize) -> Result<i64, C5Error> {
    (args.get(i).copied())
        .ok_or_else(|| C5Error::Runtime(format!("vm_ssa: {name}: missing argument {}", i + 1)))
}

/// The address of the message for `errnum`, which is installed once and
/// stays where it is.
fn message_address(mem: &mut Memory, errnum: i32) -> i64 {
    if let Some(&at) = mem.messages.get(&errnum) {
        return at as i64;
    }
    let text = message(Libc::of(mem.target), errnum);
    let at = mem.install_cstring(text.as_bytes());
    mem.messages.insert(errnum, at);
    at as i64
}

pub(super) fn call<H: Host>(
    name: &str,
    args: &[i64],
    mem: &mut Memory,
    host: &mut H,
) -> Option<Result<i64, C5Error>> {
    if !NAMES.contains(&name) {
        return None;
    }
    Some((|| match name {
        // C99 7.23.2.4: the calendar time, also stored through a non-null
        // argument; (time_t)-1 where the host has none.
        "time" => {
            let now = host.time();
            let out = arg(name, args, 0)?;
            if out != 0 {
                mem.write_checked(super::host_index(out), &now.to_le_bytes())?;
            }
            Ok(now)
        }
        // The processor time's approximation: the host's time since the run
        // began, in the target's CLOCKS_PER_SEC: msvcrt's 32-bit count of
        // milliseconds, 1000000 elsewhere.
        "clock" => Ok(match Libc::of(mem.target) {
            Libc::Ucrt => (host.elapsed_micros() / 1000) as i32 as i64,
            _ => host.elapsed_micros(),
        }),
        // POSIX: the calendar time for a realtime clock, and the time since
        // the run began for a monotonic or CPU-time one, numbered as the
        // target's <time.h> numbers them; EINVAL for another id. The
        // resolution is that of the host's time, a microsecond.
        "clock_gettime" | "clock_getres" => {
            let id = arg(name, args, 0)?;
            let (realtime, elapsed): (&[i64], &[i64]) = match Libc::of(mem.target) {
                Libc::Glibc => (&[0], &[1, 2, 3, 4, 7]),
                Libc::Apple => (&[0], &[4, 5, 6, 8, 9, 12, 16]),
                Libc::Ucrt => (&[0, 4], &[1, 2, 3]),
            };
            let time = if !realtime.contains(&id) && !elapsed.contains(&id) {
                mem.set_errno(super::strtox::EINVAL);
                return Ok(-1);
            } else if name == "clock_getres" {
                1000
            } else if realtime.contains(&id) {
                host.time_nanos()
            } else {
                host.elapsed_micros() * 1000
            };
            let (sec, nsec) = (time / 1_000_000_000, time % 1_000_000_000);
            let out = super::host_index(arg(name, args, 1)?);
            if name == "clock_getres" && out == 0 {
                return Ok(0);
            }
            mem.write_checked(out, &sec.to_le_bytes())?;
            let long = mem.target.long_width_bytes();
            mem.write_checked(out + 8, &nsec.to_le_bytes()[..long])?;
            Ok(0)
        }
        "difftime" => {
            let d = arg(name, args, 0)?.wrapping_sub(arg(name, args, 1)?);
            Ok((d as f64).to_bits() as i64)
        }
        "rand" => Ok(mem.rand.next()),
        "srand" => {
            mem.rand.seed(arg(name, args, 0)? as u32);
            Ok(0)
        }
        "CCRandomGenerateBytes" => {
            let (at, count) = (arg(name, args, 0)?, arg(name, args, 1)?);
            const CC_RNG_FAILURE: i64 = -4307;
            let is_filled = fill_random(mem, host, at, count)?;
            Ok(if is_filled { 0 } else { CC_RNG_FAILURE })
        }
        "BCryptGenRandom" => {
            let (at, count) = (arg(name, args, 1)?, arg(name, args, 2)?);
            const STATUS_UNSUCCESSFUL: i32 = 0xc000_0001_u32 as i32;
            let is_filled = fill_random(mem, host, at, i64::from(count as u32))?;
            Ok(if is_filled {
                0
            } else {
                i64::from(STATUS_UNSUCCESSFUL)
            })
        }
        // Linux: `getrandom` is the one system call there is.
        // The interpreter has one thread, with this number.
        "GetCurrentThreadId" => Ok(1),
        "pthread_threadid_np" => {
            let out = super::host_index(arg(name, args, 1)?);
            mem.write_checked(out, &1u64.to_le_bytes())?;
            Ok(0)
        }
        "syscall" => {
            const ENOSYS: i32 = 38;
            let (getrandom, gettid) = match mem.target.is_aarch64() {
                true => (278, 178),
                false => (318, 186),
            };
            if arg(name, args, 0)? == gettid {
                return Ok(1);
            }
            if arg(name, args, 0)? == getrandom {
                let (at, count) = (arg(name, args, 1)?, arg(name, args, 2)?);
                if fill_random(mem, host, at, count)? {
                    return Ok(count);
                }
            }
            mem.set_errno(ENOSYS);
            Ok(-1)
        }
        // C17 7.14.1.1: no signal is delivered, so the request to handle one
        // is not honored; the dispositions SIG_DFL and SIG_IGN are kept.
        "signal" => {
            const EINVAL: i32 = 22;
            const SIG_ERR: i64 = -1;
            let (signal, disposition) = (arg(name, args, 0)? as i32, arg(name, args, 1)?);
            if !(1..=64).contains(&signal) || !matches!(disposition, 0 | 1) {
                mem.set_errno(EINVAL);
                return Ok(SIG_ERR);
            }
            Ok(mem.signals.insert(signal, disposition).unwrap_or(0))
        }
        // The streams of a program are the caller's, and no terminals.
        "isatty" | "_isatty" => {
            const ENOTTY: i32 = 25;
            mem.set_errno(ENOTTY);
            Ok(0)
        }
        "sysconf" => {
            const EINVAL: i32 = 22;
            let (page_size, processors) = match Libc::of(mem.target) {
                Libc::Apple => (29, [57, 58]),
                _ => (30, [83, 84]),
            };
            match arg(name, args, 0)? {
                n if n == page_size => Ok(4096),
                n if processors.contains(&n) => Ok(1),
                _ => {
                    mem.set_errno(EINVAL);
                    Ok(-1)
                }
            }
        }
        // The program runs on no processor that a system could describe.
        "getauxval" | "sysctlbyname" => {
            const ENOENT: i32 = 2;
            mem.set_errno(ENOENT);
            Ok(if name == "getauxval" { 0 } else { -1 })
        }
        "sched_getaffinity" => {
            const ENOSYS: i32 = 38;
            mem.set_errno(ENOSYS);
            Ok(-1)
        }
        "pthread_attr_init" | "pthread_attr_setstacksize" | "pthread_attr_destroy" => Ok(0),
        // The one thread's record; <pthread.h> has its cleanup handlers there on macOS.
        "pthread_self" => {
            const BYTES: u64 = 64;
            if mem.thread == 0 {
                mem.thread = mem.heap_alloc(BYTES);
                if mem.thread != 0 {
                    mem.bytes[mem.thread..][..BYTES as usize].fill(0);
                }
            }
            Ok(mem.thread as i64)
        }
        "pthread_equal" => Ok(i64::from(arg(name, args, 0)? == arg(name, args, 1)?)),
        // glibc's cleanup handlers, which run when a thread is cancelled or leaves.
        "__pthread_register_cancel" | "__pthread_unregister_cancel" => Ok(0),
        // POSIX: `EAGAIN` if the system has no resources for another thread.
        "pthread_create" => Ok(match Libc::of(mem.target) {
            Libc::Apple => 35,
            _ => 11,
        }),
        // POSIX's function. That of glibc with the name returns the text.
        "strerror_r" if Libc::of(mem.target) != Libc::Apple => {
            Ok(message_address(mem, arg(name, args, 0)? as i32))
        }
        "strerror_r" | "__xpg_strerror_r" => {
            const ERANGE: i64 = 34;
            let (errnum, to) = (arg(name, args, 0)? as i32, arg(name, args, 1)?);
            let size = super::host_index(arg(name, args, 2)?);
            let mut text = message(Libc::of(mem.target), errnum).into_bytes();
            let is_cut = text.len() >= size;
            if size > 0 {
                text.truncate(size - 1);
                text.push(0);
                mem.write_checked(super::host_index(to), &text)?;
            }
            Ok(if is_cut { ERANGE } else { 0 })
        }
        "strerror" => Ok(message_address(mem, arg(name, args, 0)? as i32)),
        _ => {
            let errno = super::load_from_memory(
                mem,
                mem.stdio() + super::STDIO_ERRNO,
                super::LoadKind::I32,
            )? as i32;
            let mut line = match arg(name, args, 0)? {
                0 => Vec::new(),
                s => mem.c_string(super::host_index(s))?,
            };
            if !line.is_empty() {
                line.extend_from_slice(b": ");
            }
            line.extend_from_slice(message(Libc::of(mem.target), errno).as_bytes());
            line.push(b'\n');
            let stderr = mem.std_stream(2);
            super::stream::put(mem, host, name, stderr, &line)?;
            Ok(0)
        }
    })())
}

/// Fills `count` bytes at `at` with random ones, if the host has them.
fn fill_random(
    mem: &mut Memory,
    host: &mut impl Host,
    at: i64,
    count: i64,
) -> Result<bool, C5Error> {
    let mut at = super::host_index(at);
    let mut left = usize::try_from(count).unwrap_or(0);
    let mut bytes = [0u8; 256];
    while left > 0 {
        let part = &mut bytes[..left.min(256)];
        if !host.random(part) {
            return Ok(false);
        }
        mem.write_checked(at, part)?;
        at += part.len();
        left -= part.len();
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rand_draws_each_library_s_sequence() {
        let draw = |libc| {
            let mut g = Rand::new(libc);
            [g.next(), g.next(), g.next()]
        };
        assert_eq!(draw(Libc::Glibc), [1804289383, 846930886, 1681692777]);
        assert_eq!(draw(Libc::Apple), [16807, 282475249, 1622650073]);
        assert_eq!(draw(Libc::Ucrt), [41, 18467, 6334]);
        let mut apple = Rand::new(Libc::Apple);
        apple.seed(0);
        assert_eq!(apple.next(), 520932930);
    }
}
