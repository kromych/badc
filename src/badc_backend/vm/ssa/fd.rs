//! Descriptors (POSIX `<fcntl.h>`, `<unistd.h>`, `<stdlib.h>`): `open`
//! with the target's flags, path operations, `mkstemp`, `mkostemp`, and
//! `ftruncate` with msvcrt's `_chsize_s`. The interpreter starts no process,
//! so `O_CLOEXEC` changes nothing here.
//!
//! A Windows target's descriptor not opened or set binary is in the Microsoft
//! CRT's text mode: a write puts CR before LF, and a read takes CR LF as LF
//! and ends at CTRL+Z, except on a character device.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_backend::host::{Host, OpenHow, S_IFCHR, S_IFMT, StatOf};
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::target::Target;

use super::Memory;

pub(super) const NAMES: &[&str] = &[
    "open",
    "unlink",
    "mkdir",
    "rmdir",
    "remove",
    "rename",
    "mkstemp",
    "mkostemp",
    "ftruncate",
    "_chsize_s",
    "_setmode",
];

/// msvcrt's translation modes: text, binary, and the Unicode ones.
const O_TEXT: i64 = 0x4000;
const O_BINARY: i64 = 0x8000;
const O_UNICODE: i64 = 0x7_0000;

pub(super) const CTRL_Z: u8 = 0x1a;

pub(super) fn is_device<H: Host>(host: &mut H, fd: i64) -> bool {
    matches!(host.stat(StatOf::Fd(fd)), Ok(st) if st.mode & S_IFMT == S_IFCHR)
}

/// Write `bytes` to `fd`: the count of `bytes` written whole, and the
/// `errno` value of a failure.
pub(super) fn write_all<H: Host>(
    host: &mut H,
    fd: i64,
    bytes: &[u8],
    text: bool,
) -> (usize, Option<i32>) {
    if !text || !bytes.contains(&b'\n') {
        return super::stream::write_all(host, fd, bytes);
    }
    let mut out = Vec::with_capacity(bytes.len() * 2);
    for &c in bytes {
        if c == b'\n' {
            out.push(b'\r');
        }
        out.push(c);
    }
    let (done, failed) = super::stream::write_all(host, fd, &out);
    let whole = (bytes.iter())
        .scan(0, |at, &c| {
            *at += 1 + usize::from(c == b'\n');
            Some(*at)
        })
        .take_while(|&at| at <= done)
        .count();
    (whole, failed)
}

/// Return `bytes` read from `fd` to it: a file seeks back over them, and a
/// pipe or device keeps the first for the next read.
fn unread<H: Host>(mem: &mut Memory, host: &mut H, fd: i64, bytes: &[u8]) {
    if host.seek(fd, -(bytes.len() as i64), 1) < 0 {
        mem.fd_lookahead.insert(fd, bytes[0]);
    }
}

/// Up to `n` characters from the text-mode descriptor `fd`, or minus the
/// `errno` value of a failure. A CTRL+Z a pipe met ends each later read.
pub(super) fn read_text<H: Host>(
    mem: &mut Memory,
    host: &mut H,
    fd: i64,
    n: usize,
) -> Result<Vec<u8>, i64> {
    let mut raw = alloc::vec![0u8; n];
    let mut got = 0;
    match mem.fd_lookahead.get(&fd) {
        Some(&CTRL_Z) => return Ok(Vec::new()),
        Some(&c) => {
            raw[0] = c;
            got = 1;
            mem.fd_lookahead.remove(&fd);
        }
        None => {}
    }
    match host.read(fd, &mut raw[got..]) {
        r if r < 0 && got == 0 => return Err(r),
        r => got += super::host_index(r.max(0)),
    }
    raw.truncate(got);
    let mut out = Vec::with_capacity(got);
    let mut i = 0;
    while let Some(&c) = raw.get(i) {
        i += 1;
        match c {
            CTRL_Z if !is_device(host, fd) => {
                unread(mem, host, fd, &raw[i - 1..]);
                break;
            }
            b'\r' if raw.get(i) == Some(&b'\n') => {
                out.push(b'\n');
                i += 1;
            }
            b'\r' if i == raw.len() => {
                let mut next = [0u8];
                let peeked = host.read(fd, &mut next) == 1;
                if peeked && next[0] == b'\n' {
                    out.push(b'\n');
                } else {
                    out.push(b'\r');
                    if peeked {
                        unread(mem, host, fd, &next);
                    }
                }
            }
            c => out.push(c),
        }
    }
    Ok(out)
}

/// `errno` values, as every target numbers them.
const EBADF: i64 = 9;
const EEXIST: i64 = 17;
const EINVAL: i32 = 22;

/// The letters `mkstemp` puts in place of the template's `XXXXXX`.
const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

fn arg(name: &str, args: &[i64], i: usize) -> Result<i64, C5Error> {
    (args.get(i).copied())
        .ok_or_else(|| C5Error::Runtime(format!("vm_ssa: {name}: missing argument {}", i + 1)))
}

/// `open`'s `flags` decoded: `O_APPEND`, `O_CREAT`, `O_TRUNC` and `O_EXCL`
/// as the target's `<fcntl.h>` numbers them, msvcrt's `_O_*` on Windows.
/// The WASI header numbers them as Linux does. `None` for an access mode
/// other than read, write, or both.
fn decode(target: Target, flags: i64) -> Option<OpenHow> {
    let bits: [i64; 4] = match target {
        Target::ElfX64(_)
        | Target::ElfAarch64(_)
        | Target::Wasm32
        | Target::Wasm32Wasi
        | Target::Wasm64
        | Target::Wasm64Wasi => [0o2000, 0o100, 0o1000, 0o200],
        Target::MacOSAarch64 => [0x8, 0x200, 0x400, 0x800],
        Target::WindowsX64 | Target::WindowsAarch64 => [0x8, 0x100, 0x200, 0x400],
    };
    let [append, create, truncate, exclusive] = bits.map(|bit| flags & bit != 0);
    let (read, write) = match flags & 3 {
        0 => (true, false),
        1 => (false, true),
        2 => (true, true),
        _ => return None,
    };
    Some(OpenHow {
        read,
        write,
        append,
        create,
        truncate,
        exclusive,
    })
}

fn path(mem: &Memory, addr: i64) -> Result<String, C5Error> {
    let bytes = mem.c_string(super::host_index(addr))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Create the file `template` names with its trailing `XXXXXX` replaced,
/// as `how` asks, and write the name back.
fn make_temp<H: Host>(
    mem: &mut Memory,
    host: &mut H,
    template: i64,
    how: OpenHow,
) -> Result<i64, C5Error> {
    let at = super::host_index(template);
    let mut name = mem.c_string(at)?;
    let Some(stem) = (name.len().checked_sub(6)).filter(|&n| name[n..] == *b"XXXXXX") else {
        mem.set_errno(EINVAL);
        return Ok(-1);
    };
    let mut seed = (host.elapsed_micros() as u64) ^ (template as u64).rotate_left(32);
    for _ in 0..100 {
        for b in &mut name[stem..] {
            seed = (seed.wrapping_mul(6_364_136_223_846_793_005))
                .wrapping_add(1_442_695_040_888_963_407);
            *b = LETTERS[(seed >> 33) as usize % LETTERS.len()];
        }
        let fd = host.open_how(&String::from_utf8_lossy(&name), how);
        if fd == -EEXIST {
            continue;
        }
        if fd < 0 {
            mem.set_errno(-fd as i32);
            return Ok(-1);
        }
        mem.write_checked(at + stem, &name[stem..])?;
        mem.set_text_mode(fd, false);
        return Ok(fd);
    }
    mem.set_errno(EEXIST as i32);
    Ok(-1)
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
    Some((|| {
        let rc = match name {
            "open" => {
                let flags = arg(name, args, 1)?;
                match decode(mem.target, flags) {
                    Some(how) => {
                        let fd = host.open_how(&path(mem, arg(name, args, 0)?)?, how);
                        mem.set_text_mode(fd, flags & O_BINARY == 0);
                        fd
                    }
                    None => -i64::from(EINVAL),
                }
            }
            "mkdir" => {
                let mode = if mem.target.is_windows() {
                    0o777
                } else {
                    arg(name, args, 1)? as u32
                };
                host.mkdir(&path(mem, arg(name, args, 0)?)?, mode)
            }
            "rmdir" => host.rmdir(&path(mem, arg(name, args, 0)?)?),
            "rename" => {
                let from = path(mem, arg(name, args, 0)?)?;
                let to = path(mem, arg(name, args, 1)?)?;
                host.rename(&from, &to)
            }
            "unlink" | "remove" => {
                let file = path(mem, arg(name, args, 0)?)?;
                let rc = host.remove(&file);
                // POSIX remove also accepts an empty directory. unlink
                // and the Microsoft CRT's remove only remove files.
                if rc == -21 && name == "remove" && !mem.target.is_windows() {
                    host.rmdir(&file)
                } else {
                    rc
                }
            }
            "mkstemp" | "mkostemp" => {
                let flags = if name == "mkostemp" {
                    arg(name, args, 1)?
                } else {
                    0
                };
                let how = decode(mem.target, (flags & !3) | 2).unwrap_or_default();
                let how = OpenHow {
                    create: true,
                    exclusive: true,
                    ..how
                };
                return make_temp(mem, host, arg(name, args, 0)?, how);
            }
            "_setmode" => {
                let (fd, mode) = (arg(name, args, 0)?, arg(name, args, 1)? as i32 as i64);
                if mode & O_UNICODE != 0 {
                    return Err(C5Error::Runtime(
                        "vm_ssa: _setmode: a Unicode translation mode is not interpreted".into(),
                    ));
                }
                if fd < 0 || (fd > 2 && host.stat(StatOf::Fd(fd)).is_err()) {
                    -EBADF
                } else if mode != O_TEXT && mode != O_BINARY {
                    -i64::from(EINVAL)
                } else {
                    let old = if mem.text_mode(fd) { O_TEXT } else { O_BINARY };
                    mem.set_text_mode(fd, mode == O_TEXT);
                    old
                }
            }
            "ftruncate" | "_chsize_s" => match arg(name, args, 1)? {
                len if len < 0 => -i64::from(EINVAL),
                len => host.truncate(arg(name, args, 0)?, len),
            },
            _ => unreachable!("{name}"),
        };
        if rc < 0 {
            let errno = if rc == -crate::badc_backend::host::ENOTEMPTY {
                match super::Libc::of(mem.target) {
                    super::Libc::Apple => 66,
                    super::Libc::Ucrt => 41,
                    super::Libc::Glibc => 39,
                }
            } else {
                -rc as i32
            };
            mem.set_errno(errno);
            // `_chsize_s` returns the `errno` value.
            return Ok(if name == "_chsize_s" { -rc } else { -1 });
        }
        Ok(rc)
    })())
}
