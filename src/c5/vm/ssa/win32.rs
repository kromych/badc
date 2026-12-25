//! Functions of the Windows API, for a program with one thread, the three
//! standard streams, and no console. The handle of a stream is a multiple
//! of 4, as all handles are.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::c5::error::C5Error;
use crate::c5::host::{Host, Overwrite};

use super::system::arg;
use super::{Memory, host_index};

pub(super) const NAMES: &[&str] = &[
    "CloseHandle",
    "CreateThread",
    "FlsAlloc",
    "FlsGetValue",
    "FlsSetValue",
    "FormatMessageW",
    "GetCommandLineW",
    "GetConsoleMode",
    "GetConsoleOutputCP",
    "GetCurrentProcess",
    "GetCurrentProcessId",
    "GetCurrentThread",
    "GetEnvironmentVariableW",
    "GetLastError",
    "GetModuleHandleW",
    "GetStdHandle",
    "GetSystemInfo",
    "GetSystemTimeAsFileTime",
    "GetSystemTimePreciseAsFileTime",
    "QueryPerformanceCounter",
    "QueryPerformanceFrequency",
    "ReadFile",
    "SetEnvironmentVariableW",
    "SetLastError",
    "SwitchToThread",
    "WaitForSingleObject",
    "WaitOnAddress",
    "WakeByAddressAll",
    "WakeByAddressSingle",
    "WriteFile",
];

const ERROR_ACCESS_DENIED: u32 = 5;
const ERROR_INVALID_HANDLE: u32 = 6;
const ERROR_NOT_ENOUGH_MEMORY: u32 = 8;
const ERROR_INVALID_PARAMETER: u32 = 87;
const ERROR_MOD_NOT_FOUND: u32 = 126;
const ERROR_ENVVAR_NOT_FOUND: u32 = 203;
const ERROR_MR_MID_NOT_FOUND: u32 = 317;
const ERROR_TIMEOUT: u32 = 1460;
const INFINITE: u32 = u32::MAX;

#[derive(Default)]
pub(super) struct State {
    pub(super) args: Vec<String>,
    /// The address of the command line, once the program asked for it.
    command_line: Option<i64>,
    last_error: u32,
    /// The values of the fiber-local slots.
    slots: Vec<i64>,
}

/// The descriptor of a standard stream by its handle.
fn stream(handle: i64) -> Option<i64> {
    matches!(handle, 4 | 8 | 12).then(|| handle / 4 - 1)
}

/// The command line that Windows takes apart to `args`: a backslash counts
/// as such unless a quotation mark follows.
fn command_line(args: &[String]) -> String {
    let mut line = String::new();
    for arg in args {
        line.push_str(if line.is_empty() { "\"" } else { " \"" });
        let mut backslashes = 0;
        for c in arg.chars() {
            if c == '"' {
                line.extend(core::iter::repeat_n('\\', backslashes + 1));
            }
            backslashes = if c == '\\' { backslashes + 1 } else { 0 };
            line.push(c);
        }
        line.extend(core::iter::repeat_n('\\', backslashes));
        line.push('"');
    }
    line
}

/// The UTF-16 string at `addr`, which ends before a zero.
fn wide(mem: &Memory, addr: usize) -> Result<String, C5Error> {
    let mut units = Vec::new();
    loop {
        let unit = mem.read_bytes(addr + 2 * units.len(), 2)?;
        match u16::from_le_bytes([unit[0], unit[1]]) {
            0 => return Ok(String::from_utf16_lossy(&units)),
            unit => units.push(unit),
        }
    }
}

pub(super) fn call<H: Host>(
    name: &str,
    args: &[i64],
    mem: &mut Memory,
    host: &mut H,
) -> Option<Result<i64, C5Error>> {
    if !mem.target.is_windows() || !NAMES.contains(&name) {
        return None;
    }
    Some(run(name, args, mem, host))
}

/// The result of a function that failed with `error`.
fn fail(mem: &mut Memory, error: u32) -> Result<i64, C5Error> {
    mem.win32.last_error = error;
    Ok(0)
}

fn run<H: Host>(name: &str, args: &[i64], mem: &mut Memory, host: &mut H) -> Result<i64, C5Error> {
    let arg = |i| arg(name, args, i);
    let address = |i| arg(i).map(host_index);
    let number = |i| arg(i).map(|v| v as u32);
    match name {
        "GetLastError" => Ok(mem.win32.last_error.into()),
        "SetLastError" => {
            mem.win32.last_error = number(0)?;
            Ok(0)
        }
        // The standard handles are numbered -10, -11, and -12.
        "GetStdHandle" => match arg(0)? as i32 {
            n @ -12..=-10 => Ok(i64::from(-9 - n) * 4),
            _ => fail(mem, ERROR_INVALID_HANDLE).map(|_| -1),
        },
        "GetCommandLineW" => {
            if let Some(at) = mem.win32.command_line {
                return Ok(at);
            }
            let line = command_line(&mem.win32.args);
            let bytes: Vec<u8> = line.encode_utf16().flat_map(u16::to_le_bytes).collect();
            // `install_cstring` ends the string with one zero byte of the two.
            let at = mem.install_cstring(&[&bytes[..], &[0]].concat()) as i64;
            mem.win32.command_line = Some(at);
            Ok(at)
        }
        "GetConsoleMode" => fail(mem, ERROR_INVALID_HANDLE),
        "GetConsoleOutputCP" => Ok(65001),
        "WriteFile" => {
            let Some(stream) = stream(arg(0)?) else {
                return fail(mem, ERROR_INVALID_HANDLE);
            };
            let bytes = mem.read_bytes(address(1)?, number(2)? as usize)?.to_vec();
            let Ok(written) = u32::try_from(host.write(stream, &bytes)) else {
                return fail(mem, ERROR_ACCESS_DENIED);
            };
            mem.write_checked(address(3)?, &written.to_le_bytes())?;
            Ok(1)
        }
        "ReadFile" => {
            let Some(stream) = stream(arg(0)?) else {
                return fail(mem, ERROR_INVALID_HANDLE);
            };
            let to = address(1)?;
            let room = mem.bytes.len().saturating_sub(to);
            let mut bytes = alloc::vec![0; room.min(number(2)? as usize)];
            let Ok(read) = u32::try_from(host.read(stream, &mut bytes)) else {
                return fail(mem, ERROR_ACCESS_DENIED);
            };
            mem.write_bytes(to, &bytes[..read as usize])?;
            mem.write_checked(address(3)?, &read.to_le_bytes())?;
            Ok(1)
        }
        "CloseHandle" => Ok(1),
        "FormatMessageW" => fail(mem, ERROR_MR_MID_NOT_FOUND),
        // The program itself has a handle; no library is loaded.
        "GetModuleHandleW" => match arg(0)? {
            0 => Ok(0x1_4000_0000),
            _ => fail(mem, ERROR_MOD_NOT_FOUND),
        },
        "GetCurrentProcess" => Ok(-1),
        "GetCurrentThread" => Ok(-2),
        "GetCurrentProcessId" => Ok(4),
        "FlsAlloc" => {
            mem.win32.slots.push(0);
            Ok(mem.win32.slots.len() as i64 - 1)
        }
        "FlsGetValue" => match mem.win32.slots.get(number(0)? as usize) {
            Some(&value) => {
                mem.win32.last_error = 0;
                Ok(value)
            }
            None => fail(mem, ERROR_INVALID_PARAMETER),
        },
        "FlsSetValue" => {
            let (index, value) = (number(0)? as usize, arg(1)?);
            match mem.win32.slots.get_mut(index) {
                Some(slot) => {
                    *slot = value;
                    Ok(1)
                }
                None => fail(mem, ERROR_INVALID_PARAMETER),
            }
        }
        "CreateThread" => fail(mem, ERROR_NOT_ENOUGH_MEMORY),
        "SwitchToThread" => Ok(0),
        // WAIT_FAILED: there is no object that the program could wait for.
        "WaitForSingleObject" => {
            fail(mem, ERROR_INVALID_HANDLE)?;
            Ok(u32::MAX.into())
        }
        "WakeByAddressAll" | "WakeByAddressSingle" => Ok(0),
        "WaitOnAddress" => {
            let size = address(2)?;
            let expected = mem.read_bytes(address(1)?, size)?.to_vec();
            if mem.read_bytes(address(0)?, size)? != expected {
                return Ok(1);
            }
            if number(3)? == INFINITE {
                return Err(C5Error::Runtime(
                    "vm_ssa: WaitOnAddress: there is no other thread to wait for".to_string(),
                ));
            }
            fail(mem, ERROR_TIMEOUT)
        }
        "GetSystemInfo" => {
            let mut info = [0u8; 48];
            info[4..8].copy_from_slice(&4096u32.to_le_bytes());
            info[32..36].copy_from_slice(&1u32.to_le_bytes());
            info[40..44].copy_from_slice(&65536u32.to_le_bytes());
            mem.write_checked(address(0)?, &info)?;
            Ok(0)
        }
        "QueryPerformanceFrequency" => {
            mem.write_checked(address(0)?, &1_000_000i64.to_le_bytes())?;
            Ok(1)
        }
        "QueryPerformanceCounter" => {
            let now = host.elapsed_micros();
            mem.write_checked(address(0)?, &now.to_le_bytes())?;
            Ok(1)
        }
        // Units of 100 ns since the year 1601.
        "GetSystemTimeAsFileTime" | "GetSystemTimePreciseAsFileTime" => {
            let now = (host.time() + 11_644_473_600) * 10_000_000;
            mem.write_checked(address(0)?, &now.to_le_bytes())?;
            Ok(0)
        }
        // The length without the zero, or the size needed with it.
        "GetEnvironmentVariableW" => {
            let name = wide(mem, address(0)?)?;
            let Some(value) = host.getenv(&name) else {
                return fail(mem, ERROR_ENVVAR_NOT_FOUND);
            };
            mem.win32.last_error = 0;
            let units: Vec<u16> = value.encode_utf16().chain([0]).collect();
            if units.len() > number(2)? as usize {
                return Ok(units.len() as i64);
            }
            let bytes: Vec<u8> = units.iter().flat_map(|u| u.to_le_bytes()).collect();
            mem.write_checked(address(1)?, &bytes)?;
            Ok(units.len() as i64 - 1)
        }
        // TODO: a null value removes the variable.
        "SetEnvironmentVariableW" => {
            let name = wide(mem, address(0)?)?;
            let value = match address(1)? {
                0 => String::new(),
                value => wide(mem, value)?,
            };
            host.setenv(&name, &value, Overwrite::Force);
            Ok(1)
        }
        _ => unreachable!("one of the names"),
    }
}
