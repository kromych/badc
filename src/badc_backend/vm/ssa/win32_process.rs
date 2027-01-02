//! What a Windows program asks about its process, thread, time and
//! environment, for one with a single thread and no console, and `ReadFile`.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::badc_backend::host::{Host, Overwrite, windows_command_line};
use crate::badc_codegen::error::C5Error;

use super::system::arg;
use super::win32::fd_of;
use super::{Memory, host_index};

pub(super) const NAMES: &[&str] = &[
    "CompareStringOrdinal",
    "CreateThread",
    "FlsAlloc",
    "FlsGetValue",
    "FlsSetValue",
    "FormatMessageW",
    "FreeEnvironmentStringsW",
    "GetCommandLineW",
    "GetConsoleMode",
    "GetConsoleOutputCP",
    "GetCurrentProcess",
    "GetCurrentProcessId",
    "IsProcessorFeaturePresent",
    "GetCurrentThread",
    "GetEnvironmentStringsW",
    "GetEnvironmentVariableW",
    "GetLastError",
    "GetModuleFileNameW",
    "GetProcessTimes",
    "GetSystemInfo",
    "GetSystemTimeAsFileTime",
    "GetSystemTimePreciseAsFileTime",
    "GetThreadTimes",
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
];

const ERROR_ACCESS_DENIED: u32 = 5;
const ERROR_INVALID_HANDLE: u32 = 6;
const ERROR_NOT_ENOUGH_MEMORY: u32 = 8;
const ERROR_INVALID_PARAMETER: u32 = 87;
const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
const ERROR_MOD_NOT_FOUND: u32 = 126;
const ERROR_ENVVAR_NOT_FOUND: u32 = 203;
const ERROR_MR_MID_NOT_FOUND: u32 = 317;
const ERROR_TIMEOUT: u32 = 1460;
const INFINITE: u32 = u32::MAX;
/// The time from 1601 to 1970 in units of 100 ns.
const UNITS_UNTIL_1970: i64 = 11_644_473_600 * 10_000_000;

#[derive(Default)]
pub(super) struct State {
    pub(super) args: Vec<String>,
    /// The address of the command line, once the program asked for it.
    command_line: Option<i64>,
    last_error: u32,
    /// The values of the fiber-local slots.
    slots: Vec<i64>,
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

/// The UTF-16 text at `addr` with `len` units, or up to a zero if that is
/// negative.
fn units(mem: &Memory, addr: usize, len: i32) -> Result<Vec<u16>, C5Error> {
    let Ok(len) = usize::try_from(len) else {
        return Ok(wide(mem, addr)?.encode_utf16().collect());
    };
    let bytes = mem.read_bytes(addr, 2 * len)?;
    let (units, _) = bytes.as_chunks::<2>();
    Ok(units.iter().map(|&u| u16::from_le_bytes(u)).collect())
}

/// The capital letter for `unit`, if that is one unit as well.
fn capital(unit: u16) -> u16 {
    let mut upper = char::from_u32(unit.into())
        .into_iter()
        .flat_map(char::to_uppercase);
    match (upper.next(), upper.next()) {
        (Some(c), None) => u16::try_from(u32::from(c)).unwrap_or(unit),
        _ => unit,
    }
}

pub(super) fn call<H: Host>(
    name: &str,
    args: &[i64],
    mem: &mut Memory,
    host: &mut H,
) -> Option<Result<i64, C5Error>> {
    NAMES.contains(&name).then(|| run(name, args, mem, host))
}

/// The result of a function that failed with `error`.
fn fail(mem: &mut Memory, error: u32) -> Result<i64, C5Error> {
    mem.process.last_error = error;
    Ok(0)
}

fn run<H: Host>(name: &str, args: &[i64], mem: &mut Memory, host: &mut H) -> Result<i64, C5Error> {
    let arg = |i| arg(name, args, i);
    let address = |i| arg(i).map(host_index);
    let number = |i| arg(i).map(|v| v as u32);
    match name {
        "GetLastError" => Ok(mem.process.last_error.into()),
        "SetLastError" => {
            mem.process.last_error = number(0)?;
            Ok(0)
        }
        "GetCommandLineW" => {
            if let Some(at) = mem.process.command_line {
                return Ok(at);
            }
            let line = windows_command_line(&mem.process.args);
            let bytes: Vec<u8> = line.iter().flat_map(|unit| unit.to_le_bytes()).collect();
            let at = mem.heap_alloc(bytes.len() as u64);
            if at == 0 {
                return fail(mem, ERROR_NOT_ENOUGH_MEMORY);
            }
            mem.write_bytes(at, &bytes)?;
            let at = at as i64;
            mem.process.command_line = Some(at);
            Ok(at)
        }
        "CompareStringOrdinal" => {
            let mut a = units(mem, address(0)?, arg(1)? as i32)?;
            let mut b = units(mem, address(2)?, arg(3)? as i32)?;
            if number(4)? != 0 {
                a.iter_mut().chain(&mut b).for_each(|u| *u = capital(*u));
            }
            // CSTR_LESS_THAN, CSTR_EQUAL, or CSTR_GREATER_THAN.
            Ok(a.cmp(&b) as i64 + 2)
        }
        "GetModuleFileNameW" => {
            if arg(0)? != 0 {
                return fail(mem, ERROR_MOD_NOT_FOUND);
            }
            let program = mem.process.args.first().cloned().unwrap_or_default();
            let mut path: Vec<u16> = program.encode_utf16().chain([0]).collect();
            let room = number(2)? as usize;
            let is_cut = path.len() > room;
            if is_cut {
                path.truncate(room);
                path.pop();
                path.push(0);
            }
            mem.process.last_error = if is_cut { ERROR_INSUFFICIENT_BUFFER } else { 0 };
            let bytes: Vec<u8> = path.iter().flat_map(|u| u.to_le_bytes()).collect();
            mem.write_checked(address(1)?, &bytes)?;
            Ok(if is_cut { room } else { path.len() - 1 } as i64)
        }
        "GetConsoleMode" => fail(mem, ERROR_INVALID_HANDLE),
        "GetConsoleOutputCP" => Ok(65001),
        "ReadFile" => {
            let Some(fd) = fd_of(arg(0)?) else {
                return fail(mem, ERROR_INVALID_HANDLE);
            };
            let to = address(1)?;
            let room = mem.bytes.len().saturating_sub(to);
            let mut bytes = alloc::vec![0; room.min(number(2)? as usize)];
            let Ok(read) = u32::try_from(host.read(fd, &mut bytes)) else {
                return fail(mem, ERROR_ACCESS_DENIED);
            };
            mem.write_bytes(to, &bytes[..read as usize])?;
            mem.write_checked(address(3)?, &read.to_le_bytes())?;
            Ok(1)
        }
        "FormatMessageW" => fail(mem, ERROR_MR_MID_NOT_FOUND),
        "GetCurrentProcess" => Ok(-1),
        "GetCurrentThread" => Ok(-2),
        "GetCurrentProcessId" => Ok(4),
        "IsProcessorFeaturePresent" => Ok(0),
        "FlsAlloc" => {
            mem.process.slots.push(0);
            Ok(mem.process.slots.len() as i64 - 1)
        }
        "FlsGetValue" => match mem.process.slots.get(number(0)? as usize) {
            Some(&value) => {
                mem.process.last_error = 0;
                Ok(value)
            }
            None => fail(mem, ERROR_INVALID_PARAMETER),
        },
        "FlsSetValue" => {
            let (index, value) = (number(0)? as usize, arg(1)?);
            match mem.process.slots.get_mut(index) {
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
            let now = host.time_nanos() / 100 + UNITS_UNTIL_1970;
            mem.write_checked(address(0)?, &now.to_le_bytes())?;
            Ok(0)
        }
        // The times of creation, of the exit, in the system, and in the
        // program, which has all the time since the run began.
        "GetProcessTimes" | "GetThreadTimes" => {
            let worked = host.elapsed_micros() * 10;
            let created = host.time_nanos() / 100 + UNITS_UNTIL_1970 - worked;
            for (i, time) in [created, 0, 0, worked].into_iter().enumerate() {
                mem.write_checked(address(i + 1)?, &time.to_le_bytes())?;
            }
            Ok(1)
        }
        // The strings `NAME=value`, each with a zero after it, and one more zero.
        "GetEnvironmentStringsW" => {
            let mut block: Vec<u16> = Vec::new();
            for variable in host.environment() {
                block.extend(variable.encode_utf16().chain([0]));
            }
            block.resize((block.len() + 1).max(2), 0);
            let bytes: Vec<u8> = block.iter().flat_map(|u| u.to_le_bytes()).collect();
            let at = mem.heap_alloc(bytes.len() as u64);
            if at == 0 {
                return fail(mem, ERROR_NOT_ENOUGH_MEMORY);
            }
            mem.write_bytes(at, &bytes)?;
            Ok(at as i64)
        }
        "FreeEnvironmentStringsW" => mem.free(address(0)?).map(|()| 1),
        // The length without the zero, or the size needed with it.
        "GetEnvironmentVariableW" => {
            let name = wide(mem, address(0)?)?;
            let Some(value) = host.getenv(&name) else {
                return fail(mem, ERROR_ENVVAR_NOT_FOUND);
            };
            mem.process.last_error = 0;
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
