//! Descriptors (POSIX `<fcntl.h>`, `<unistd.h>`, `<stdlib.h>`): `open`
//! with the target's flags, `unlink`, `mkstemp`, `mkostemp`, and
//! `ftruncate` with msvcrt's `_chsize_s`. The interpreter starts no process,
//! so `O_CLOEXEC` changes nothing here.

use alloc::format;
use alloc::string::String;

use crate::c5::codegen::Target;
use crate::c5::error::C5Error;
use crate::c5::host::{Host, OpenHow};

use super::Memory;

pub(super) const NAMES: &[&str] = &[
    "open",
    "unlink",
    "mkstemp",
    "mkostemp",
    "ftruncate",
    "_chsize_s",
];

/// `errno` values, as every target numbers them.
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
/// `None` for an access mode other than read, write, or both.
fn decode(target: Target, flags: i64) -> Option<OpenHow> {
    let bits: [i64; 4] = match target {
        Target::LinuxX64 | Target::LinuxAarch64 => [0o2000, 0o100, 0o1000, 0o200],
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
            "open" => match decode(mem.target, arg(name, args, 1)?) {
                Some(how) => host.open_how(&path(mem, arg(name, args, 0)?)?, how),
                None => -i64::from(EINVAL),
            },
            "unlink" => host.remove(&path(mem, arg(name, args, 0)?)?),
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
            "ftruncate" | "_chsize_s" => match arg(name, args, 1)? {
                len if len < 0 => -i64::from(EINVAL),
                len => host.truncate(arg(name, args, 0)?, len),
            },
            _ => unreachable!("{name}"),
        };
        if rc < 0 {
            mem.set_errno(-rc as i32);
            // `_chsize_s` returns the `errno` value.
            return Ok(if name == "_chsize_s" { -rc } else { -1 });
        }
        Ok(rc)
    })())
}
