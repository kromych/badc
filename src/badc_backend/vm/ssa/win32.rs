//! kernel32.dll's `GetStdHandle`, `WriteFile`, `SetHandleInformation`,
//! `CreateFileA` for an attributes-only open, `GetFileInformationByHandle`,
//! `GetFileType` and `CloseHandle`, and msvcrt's `_get_osfhandle`: a descriptor's handle is
//! its number, the standard streams' are the `STD_*_HANDLE` values, and an
//! attributes-only handle is one past [`PATH_HANDLES`] and names a path.
//! `GetModuleHandle`, `LoadLibrary`, `FreeLibrary` and `GetProcAddress` take
//! the [`MODULES`] whose functions the interpreter supplies.

use alloc::format;
use alloc::vec::Vec;

use crate::badc_backend::host::{FileStat, Host, S_IFCHR, S_IFDIR, S_IFIFO, S_IFMT, StatOf};
use crate::badc_codegen::error::C5Error;

use super::Memory;

pub(super) const NAMES: &[&str] = &[
    "GetStdHandle",
    "WriteFile",
    "SetHandleInformation",
    "_get_osfhandle",
    "CreateFileA",
    "GetFileInformationByHandle",
    "GetFileType",
    "CloseHandle",
    "GetModuleHandleA",
    "GetModuleHandleW",
    "LoadLibraryA",
    "LoadLibraryW",
    "FreeLibrary",
    "GetProcAddress",
];

/// The handle of the program's image; a module's is past it by one plus its
/// index in [`MODULES`].
const MODULE_HANDLES: i64 = 1 << 41;

/// The C runtime DLLs and kernel32.dll, with the DLLs every process loads
/// beside it. The `api-ms-win-crt-` API sets resolve to ucrtbase.dll.
const MODULES: [&str; 5] = ["kernel32", "kernelbase", "ntdll", "msvcrt", "ucrtbase"];

/// The handle of the module `path` names by its file name, in any case and
/// with or without `.dll`; 0 for one not in [`MODULES`].
fn module_handle(path: &[u8]) -> i64 {
    let file = path
        .rsplit(|&c| c == b'\\' || c == b'/')
        .next()
        .unwrap_or_default();
    let file = file.to_ascii_lowercase();
    let stem = file.strip_suffix(b".dll").unwrap_or(&file);
    let stem = if stem.starts_with(b"api-ms-win-crt-") {
        b"ucrtbase"
    } else {
        stem
    };
    (MODULES.iter().position(|m| m.as_bytes() == stem)).map_or(0, |i| MODULE_HANDLES + 1 + i as i64)
}

/// The string at `addr`, UTF-16 for a `W` function, as UTF-8.
fn module_name(mem: &Memory, addr: i64, wide: bool) -> Result<Vec<u8>, C5Error> {
    let at = super::host_index(addr);
    if !wide {
        return mem.c_string(at);
    }
    let mut units = Vec::new();
    loop {
        let unit = mem.read_checked(at + 2 * units.len(), 2)?;
        match u16::from_le_bytes([unit[0], unit[1]]) {
            0 => break,
            u => units.push(u),
        }
    }
    let text: alloc::string::String = (char::decode_utf16(units))
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect();
    Ok(text.into_bytes())
}

/// The first handle `CreateFileA` returns, past every descriptor.
const PATH_HANDLES: i64 = 1 << 40;

const OPEN_EXISTING: i64 = 3;
const FILE_FLAG_OPEN_REPARSE_POINT: i64 = 0x0020_0000;
const FILE_ATTRIBUTE_READONLY: u32 = 0x1;
const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
const FILE_ATTRIBUTE_ARCHIVE: u32 = 0x20;

/// A time as a `FILETIME`: 100-nanosecond intervals since 1601-01-01.
fn file_time((secs, nsecs): (i64, i64)) -> u64 {
    ((secs + 11_644_473_600) as u64) * 10_000_000 + (nsecs / 100) as u64
}

/// `st` as a `BY_HANDLE_FILE_INFORMATION`: the device and inode as the
/// volume serial number and file index.
fn handle_information(st: &FileStat) -> Vec<u8> {
    let mut attributes = if st.mode & S_IFMT == S_IFDIR {
        FILE_ATTRIBUTE_DIRECTORY
    } else {
        FILE_ATTRIBUTE_ARCHIVE
    };
    if st.mode & 0o200 == 0 {
        attributes |= FILE_ATTRIBUTE_READONLY;
    }
    let mut b = Vec::with_capacity(52);
    b.extend_from_slice(&attributes.to_le_bytes());
    for t in [st.birthtime, st.atime, st.mtime] {
        b.extend_from_slice(&file_time(t).to_le_bytes());
    }
    let size = st.size as u64;
    for v in [st.dev, size >> 32, size, st.nlink, st.ino >> 32, st.ino] {
        b.extend_from_slice(&(v as u32).to_le_bytes());
    }
    b
}

/// `STD_INPUT_HANDLE`, `STD_OUTPUT_HANDLE` and `STD_ERROR_HANDLE`, which
/// are also the handles of descriptors 0, 1 and 2 here.
const STD_HANDLES: [i64; 3] = [-10, -11, -12];

fn fd_of(handle: i64) -> Option<i64> {
    match STD_HANDLES.iter().position(|&h| h == handle) {
        Some(fd) => Some(fd as i64),
        None => (handle > 2).then_some(handle),
    }
}

fn arg(name: &str, args: &[i64], i: usize) -> Result<i64, C5Error> {
    (args.get(i).copied())
        .ok_or_else(|| C5Error::Runtime(format!("vm_ssa: {name}: missing argument {}", i + 1)))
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
        // A DWORD; INVALID_HANDLE_VALUE for one that names no stream.
        "GetStdHandle" => {
            let which = i64::from(arg(name, args, 0)? as u32 as i32);
            Ok(if STD_HANDLES.contains(&which) {
                which
            } else {
                -1
            })
        }
        // FALSE for a handle that is not a standard stream's; the count
        // written goes to a non-null fourth argument.
        "WriteFile" => {
            let Some(fd) = fd_of(arg(name, args, 0)?) else {
                return Ok(0);
            };
            let len = arg(name, args, 2)? as u32 as usize;
            let bytes: Vec<u8> = mem
                .read_bytes(super::host_index(arg(name, args, 1)?), len)?
                .to_vec();
            let wrote = host.write(fd, &bytes);
            let count = arg(name, args, 3)?;
            if count != 0 {
                let n = u32::try_from(wrote).unwrap_or(0);
                mem.write_checked(super::host_index(count), &n.to_le_bytes())?;
            }
            Ok(i64::from(wrote >= 0))
        }
        // INVALID_HANDLE_VALUE for a negative descriptor.
        "_get_osfhandle" => {
            let fd = arg(name, args, 0)?;
            Ok(usize::try_from(fd).map_or(-1, |i| STD_HANDLES.get(i).copied().unwrap_or(fd)))
        }
        // The interpreter starts no process, so no handle is inherited and
        // the flags change nothing.
        "SetHandleInformation" => Ok(i64::from(fd_of(arg(name, args, 0)?).is_some())),
        "CreateFileA" => {
            let (access, how) = (arg(name, args, 1)? as u32, arg(name, args, 4)? as u32);
            if access != 0 || i64::from(how) != OPEN_EXISTING {
                return Err(C5Error::Runtime(format!(
                    "vm_ssa: {name}: only an attributes-only open of an existing file is interpreted"
                )));
            }
            let bytes = mem.c_string(super::host_index(arg(name, args, 0)?))?;
            let path = alloc::string::String::from_utf8_lossy(&bytes).into_owned();
            let link = arg(name, args, 5)? & FILE_FLAG_OPEN_REPARSE_POINT != 0;
            let of = if link {
                StatOf::Link(&path)
            } else {
                StatOf::Path(&path)
            };
            if host.stat(of).is_err() {
                return Ok(-1);
            }
            let handle = (mem.path_handles.keys().next_back()).map_or(PATH_HANDLES, |h| h + 1);
            mem.path_handles.insert(handle, path);
            Ok(handle)
        }
        // FALSE for a handle that names no file, a pipe, or a character device.
        "GetFileInformationByHandle" => {
            let handle = arg(name, args, 0)?;
            let st = match mem.path_handles.get(&handle) {
                Some(path) => host.stat(StatOf::Path(&path.clone())),
                None => match fd_of(handle) {
                    Some(fd) => host.stat(StatOf::Fd(fd)),
                    None => return Ok(0),
                },
            };
            let Ok(st) = st else { return Ok(0) };
            if matches!(st.mode & S_IFMT, S_IFCHR | S_IFIFO) {
                return Ok(0);
            }
            mem.write_checked(
                super::host_index(arg(name, args, 1)?),
                &handle_information(&st),
            )?;
            Ok(1)
        }
        // FILE_TYPE_CHAR, FILE_TYPE_PIPE, or FILE_TYPE_DISK for another file;
        // FILE_TYPE_UNKNOWN for a handle that names none.
        "GetFileType" => {
            let st = match fd_of(arg(name, args, 0)?) {
                Some(fd) => host.stat(StatOf::Fd(fd)),
                None => return Ok(0),
            };
            Ok(match st.map(|st| st.mode & S_IFMT) {
                Ok(S_IFCHR) => 2,
                Ok(S_IFIFO) => 3,
                Ok(_) => 1,
                Err(_) => 0,
            })
        }
        "CloseHandle" => {
            let handle = arg(name, args, 0)?;
            if mem.path_handles.remove(&handle).is_some() || STD_HANDLES.contains(&handle) {
                return Ok(1);
            }
            Ok(i64::from(
                fd_of(handle).is_some_and(|fd| host.close(fd) == 0),
            ))
        }
        // The image's handle for a null name to `GetModuleHandle`. No module
        // outside [`MODULES`] loads: the interpreter runs no DLL's code.
        "GetModuleHandleA" | "GetModuleHandleW" | "LoadLibraryA" | "LoadLibraryW" => {
            let path = arg(name, args, 0)?;
            if path == 0 {
                return Ok(if name.starts_with("Get") {
                    MODULE_HANDLES
                } else {
                    0
                });
            }
            Ok(module_handle(&module_name(mem, path, name.ends_with('W'))?))
        }
        "FreeLibrary" => {
            let modules = MODULE_HANDLES..=MODULE_HANDLES + MODULES.len() as i64;
            Ok(i64::from(modules.contains(&arg(name, args, 0)?)))
        }
        // A function the interpreter supplies, by name from any of [`MODULES`]:
        // the lookup does not tell their exports apart. 0 for a name it does
        // not supply and for the image, which exports none. The name is never
        // an ordinal: the interpreter's data takes the low 64 KiB.
        "GetProcAddress" => {
            let (module, proc) = (arg(name, args, 0)?, arg(name, args, 1)?);
            let libraries = MODULE_HANDLES + 1..=MODULE_HANDLES + MODULES.len() as i64;
            if !libraries.contains(&module) {
                return Ok(0);
            }
            let symbol = mem.c_string(super::host_index(proc))?;
            let symbol = alloc::string::String::from_utf8_lossy(&symbol).into_owned();
            let supplied = super::interp_supplies(&symbol) || host.supplies_ext(&symbol);
            Ok(if supplied {
                mem.proc_address(&symbol)
            } else {
                0
            })
        }
        _ => unreachable!("{name}"),
    })())
}
