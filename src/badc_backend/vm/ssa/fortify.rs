//! GCC's object-size checking functions (`__memcpy_chk` and the rest): each
//! makes its plain function's call when the write fits the object size it
//! is passed, and otherwise ends the program as glibc's `__chk_fail` does.
use alloc::vec::Vec;

use super::{Memory, dispatch_callext};
use crate::badc_backend::host::Host;
use crate::badc_codegen::error::C5Error;

/// The checking functions by name; `None` for any other name.
pub(super) fn call<H: Host>(
    name: &str,
    args: &[i64],
    mem: &mut Memory,
    host: &mut H,
) -> Option<Result<i64, C5Error>> {
    let plain = name.strip_prefix("__")?.strip_suffix("_chk")?;
    // The object size's position (none for the stream forms), and the
    // arguments the plain call does not take.
    let (size_at, dropped): (Option<usize>, &[usize]) = match plain {
        "memcpy" | "memmove" | "mempcpy" | "memset" | "strncpy" | "stpncpy" | "strncat"
        | "strlcpy" | "strlcat" => (Some(3), &[3]),
        "memccpy" => (Some(4), &[4]),
        "strcpy" | "stpcpy" | "strcat" => (Some(2), &[2]),
        "sprintf" | "vsprintf" => (Some(2), &[1, 2]),
        "snprintf" | "vsnprintf" => (Some(3), &[2, 3]),
        "printf" | "vprintf" => (None, &[0]),
        "fprintf" | "vfprintf" => (None, &[1]),
        _ => return None,
    };
    Some(run(plain, args, (size_at, dropped), mem, host))
}

fn run<H: Host>(
    plain: &str,
    args: &[i64],
    (size_at, dropped): (Option<usize>, &[usize]),
    mem: &mut Memory,
    host: &mut H,
) -> Result<i64, C5Error> {
    let get = |i: usize| {
        (args.get(i).copied()).ok_or_else(|| {
            C5Error::Runtime(alloc::format!(
                "vm_ssa: __{plain}_chk: missing argument {}",
                i + 1
            ))
        })
    };
    let mut call: Vec<i64> = (args.iter().enumerate())
        .filter(|(i, _)| !dropped.contains(i))
        .map(|(_, &v)| v)
        .collect();
    let Some(size_at) = size_at else {
        return dispatch_callext(plain, &call, mem, host);
    };
    let os = get(size_at)? as u64;
    let str_len = |at: usize, max: usize| -> Result<u64, C5Error> {
        let p = usize::try_from(get(at)?).unwrap_or(usize::MAX);
        Ok(mem.c_strnlen(p, max)? as u64)
    };
    // The bytes the call writes, where they are known before it runs.
    let needs = match plain {
        "memccpy" => Some(get(3)? as u64),
        "strcpy" | "stpcpy" => Some(str_len(1, usize::MAX)? + 1),
        "strcat" => Some(str_len(0, usize::MAX)? + str_len(1, usize::MAX)? + 1),
        "strncat" => {
            let n = usize::try_from(get(2)? as u64).unwrap_or(usize::MAX);
            Some(str_len(0, usize::MAX)? + str_len(1, n)? + 1)
        }
        "snprintf" | "vsnprintf" => Some(get(1)? as u64),
        "sprintf" | "vsprintf" => None,
        _ => Some(get(2)? as u64),
    };
    if needs.is_some_and(|n| n > os) {
        return fail(mem, host);
    }
    if needs.is_some() || os == u64::MAX {
        return dispatch_callext(plain, &call, mem, host);
    }
    // sprintf's output length is known once it is formatted: format with
    // the object size as the bound and fail when the output reached it.
    call.insert(1, os as i64);
    let bounded = if plain == "sprintf" {
        "snprintf"
    } else {
        "vsnprintf"
    };
    let r = dispatch_callext(bounded, &call, mem, host)?;
    if r >= 0 && r as u64 >= os {
        return fail(mem, host);
    }
    Ok(r)
}

fn fail<H: Host>(mem: &mut Memory, host: &mut H) -> Result<i64, C5Error> {
    host.write(2, b"*** buffer overflow detected ***: terminated\n");
    dispatch_callext("abort", &[], mem, host)
}
