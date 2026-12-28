//! `<sys/stat.h>`'s `stat`, `fstat` and `lstat` through [`Host::stat`]: each
//! fills the target's `struct stat` at the offsets the bundled header gives
//! it. On the Windows targets `stat` and `fstat` are msvcrt's `_stat64i32`
//! and `_fstat64i32`, with msvcrt's values.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::badc_backend::host::{FileStat, Host, S_IFCHR, S_IFDIR, S_IFIFO, S_IFMT, StatOf};
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::target::Target;

use super::Memory;

pub(super) const NAMES: &[&str] = &["stat", "fstat", "lstat", "_stat64i32", "_fstat64i32"];

/// msvcrt's `EOVERFLOW`: a size `_stat64i32` cannot hold.
const EOVERFLOW_MSVCRT: i32 = 132;

fn arg(name: &str, args: &[i64], i: usize) -> Result<i64, C5Error> {
    (args.get(i).copied())
        .ok_or_else(|| C5Error::Runtime(format!("vm_ssa: {name}: missing argument {}", i + 1)))
}

fn put(buf: &mut [u8], at: usize, n: usize, v: u64) {
    buf[at..at + n].copy_from_slice(&v.to_le_bytes()[..n]);
}

fn put_time(buf: &mut [u8], at: usize, (secs, nsecs): (i64, i64)) {
    put(buf, at, 8, secs as u64);
    put(buf, at + 8, 8, nsecs as u64);
}

/// `st` as a POSIX target's `struct stat`.
fn posix_layout(target: Target, st: &FileStat) -> Vec<u8> {
    let mut b;
    match target {
        Target::MacOSAarch64 => {
            b = vec![0; 144];
            put(&mut b, 0, 4, st.dev);
            put(&mut b, 4, 2, u64::from(st.mode));
            put(&mut b, 6, 2, st.nlink);
            put(&mut b, 8, 8, st.ino);
            put(&mut b, 16, 4, u64::from(st.uid));
            put(&mut b, 20, 4, u64::from(st.gid));
            put(&mut b, 24, 4, st.rdev);
            put_time(&mut b, 32, st.atime);
            put_time(&mut b, 48, st.mtime);
            put_time(&mut b, 64, st.ctime);
            put_time(&mut b, 80, st.birthtime);
            put(&mut b, 96, 8, st.size as u64);
            put(&mut b, 104, 8, st.blocks as u64);
            put(&mut b, 112, 4, st.blksize as u64);
        }
        Target::ElfX64(_) => {
            b = vec![0; 144];
            put(&mut b, 0, 8, st.dev);
            put(&mut b, 8, 8, st.ino);
            put(&mut b, 16, 8, st.nlink);
            put(&mut b, 24, 4, u64::from(st.mode));
            put(&mut b, 28, 4, u64::from(st.uid));
            put(&mut b, 32, 4, u64::from(st.gid));
            put(&mut b, 40, 8, st.rdev);
            put(&mut b, 48, 8, st.size as u64);
            put(&mut b, 56, 8, st.blksize as u64);
            put(&mut b, 64, 8, st.blocks as u64);
            put_time(&mut b, 72, st.atime);
            put_time(&mut b, 88, st.mtime);
            put_time(&mut b, 104, st.ctime);
        }
        _ => {
            b = vec![0; 128];
            put(&mut b, 0, 8, st.dev);
            put(&mut b, 8, 8, st.ino);
            put(&mut b, 16, 4, u64::from(st.mode));
            put(&mut b, 20, 4, st.nlink);
            put(&mut b, 24, 4, u64::from(st.uid));
            put(&mut b, 28, 4, u64::from(st.gid));
            put(&mut b, 32, 8, st.rdev);
            put(&mut b, 48, 8, st.size as u64);
            put(&mut b, 56, 4, st.blksize as u64);
            put(&mut b, 64, 8, st.blocks as u64);
            put_time(&mut b, 72, st.atime);
            put_time(&mut b, 88, st.mtime);
            put_time(&mut b, 104, st.ctime);
        }
    }
    b
}

/// The drive msvcrt numbers a path's file on, 0 for `A:`: the path's own,
/// else that of the host's current directory, else `C:` on a host with no
/// drives.
fn drive_of<H: Host>(path: &str, host: &mut H) -> u32 {
    let letter = |p: &str| match p.as_bytes() {
        [d, b':', ..] if d.is_ascii_alphabetic() => Some(u32::from(d.to_ascii_uppercase() - b'A')),
        _ => None,
    };
    (letter(path).or_else(|| host.current_dir().as_deref().and_then(letter))).unwrap_or(2)
}

/// `st` as msvcrt's `_stat64i32`, of the file on drive `dev` (`stat`) or
/// open on descriptor `dev` (`fstat`, 0 for a disk file): no inode, one
/// link, no owner, and for a disk file read permission, write permission
/// unless the file is read-only, and execute permission for a directory or
/// an `exe`, `com`, `bat` or `cmd` name, each for the owner, group and
/// others alike. `None` for a size past `i32`.
fn msvcrt_layout(st: &FileStat, dev: u32, path: Option<&str>) -> Option<Vec<u8>> {
    let kind = st.mode & S_IFMT;
    let device = kind == S_IFCHR || kind == S_IFIFO;
    let size = if device {
        0
    } else {
        i32::try_from(st.size).ok()?
    };
    let exec = kind == S_IFDIR
        || path.is_some_and(|p| {
            let ext = p.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
            p.contains('.') && matches!(ext.as_str(), "exe" | "com" | "bat" | "cmd")
        });
    let write = if st.mode & 0o200 != 0 { 0o222 } else { 0 };
    let mode = if device {
        kind
    } else {
        kind | 0o444 | write | if exec { 0o111 } else { 0 }
    };
    let mut b = vec![0; 48];
    put(&mut b, 0, 4, u64::from(dev));
    put(&mut b, 6, 2, u64::from(mode));
    put(&mut b, 8, 2, 1);
    put(&mut b, 16, 4, u64::from(dev));
    put(&mut b, 20, 4, size as u32 as u64);
    put(&mut b, 24, 8, st.atime.0 as u64);
    put(&mut b, 32, 8, st.mtime.0 as u64);
    put(&mut b, 40, 8, st.ctime.0 as u64);
    Some(b)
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
        let windows = mem.target.is_windows();
        let first = arg(name, args, 0)?;
        let path = |mem: &Memory| -> Result<String, C5Error> {
            let bytes = mem.c_string(super::host_index(first))?;
            Ok(String::from_utf8_lossy(&bytes).into_owned())
        };
        let (st, layout) = match name {
            "fstat" | "_fstat64i32" => (host.stat(StatOf::Fd(first)), None),
            "lstat" if !windows => {
                let p = path(mem)?;
                (host.stat(StatOf::Link(&p)), Some(p))
            }
            "lstat" => {
                return Err(C5Error::Runtime(format!(
                    "vm_ssa: {name}: msvcrt defines no `lstat`"
                )));
            }
            _ => {
                let p = path(mem)?;
                (host.stat(StatOf::Path(&p)), Some(p))
            }
        };
        let st = match st {
            Ok(st) => st,
            Err(e) => {
                mem.set_errno(-e as i32);
                return Ok(-1);
            }
        };
        let bytes = if windows {
            let kind = st.mode & S_IFMT;
            let dev = match &layout {
                Some(p) => drive_of(p, host),
                None if kind == S_IFCHR || kind == S_IFIFO => first as u32,
                None => 0,
            };
            let Some(b) = msvcrt_layout(&st, dev, layout.as_deref()) else {
                mem.set_errno(EOVERFLOW_MSVCRT);
                return Ok(-1);
            };
            b
        } else {
            posix_layout(mem.target, &st)
        };
        mem.write_checked(super::host_index(arg(name, args, 1)?), &bytes)?;
        Ok(0)
    })())
}
