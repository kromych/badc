//! kernel32.dll's `GetStdHandle` and `WriteFile` over the host's standard
//! streams: the console output a Windows program writes without the C
//! runtime.

use alloc::format;
use alloc::vec::Vec;

use crate::c5::error::C5Error;
use crate::c5::host::Host;

use super::Memory;

pub(super) const NAMES: &[&str] = &["GetStdHandle", "WriteFile"];

/// `STD_INPUT_HANDLE`, `STD_OUTPUT_HANDLE` and `STD_ERROR_HANDLE`, which
/// are also the handles of descriptors 0, 1 and 2 here.
const STD_HANDLES: [i64; 3] = [-10, -11, -12];

fn fd_of(handle: i64) -> Option<i64> {
    (STD_HANDLES.iter().position(|&h| h == handle)).map(|fd| fd as i64)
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
            Ok(fd_of(which).map_or(-1, |_| which))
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
        _ => unreachable!("{name}"),
    })())
}
