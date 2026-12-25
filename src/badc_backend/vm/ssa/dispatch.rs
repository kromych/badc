//! Library symbol lookup and external call dispatch.

use super::{
    AccessKind, Allocation, C5Error, Host, HostCall, LoadKind, Memory, STDIO_ERRNO,
    STDIO_FILE_BYTES, StoreKind, ToString, Vec, VmMemory, alloc_size, ended_signal, exit_signal,
    fd, format, fortify, guest_alloc, host_index, host_index_u64, libc_size, libc_three_arg,
    load_from_memory, locale, math, printf, read_cstring, scan, stat, std_stream_object,
    store_to_memory, stream, stream_fd, string, strtox, system, win32, win32_process,
};

/// The exports of a platform's C library that [`dispatch_callext`] runs as
/// the function of another name, which the bundled headers bind to them.
const ALIASES: &[(&str, &str)] = &[
    ("__error", "errno_location"),
    ("__errno_location", "errno_location"),
    ("_errno", "errno_location"),
    ("__isoc99_scanf", "scanf"),
    ("__isoc99_fscanf", "fscanf"),
    ("__isoc99_sscanf", "sscanf"),
    ("__isoc99_vscanf", "vscanf"),
    ("__isoc99_vfscanf", "vfscanf"),
    ("__isoc99_vsscanf", "vsscanf"),
    ("__isascii", "isascii"),
    ("__toascii", "toascii"),
    ("_hypot", "hypot"),
    ("_hypotf", "hypotf"),
    ("_nextafter", "nextafter"),
    ("strtok_s", "strtok_r"),
    ("_stat", "_stat64i32"),
    ("_fstat", "_fstat64i32"),
    ("_fdopen", "fdopen"),
    ("_open", "open"),
    ("_close", "close"),
    ("_unlink", "unlink"),
    ("_mkdir", "mkdir"),
    ("_rmdir", "rmdir"),
];

/// The name [`dispatch_callext`] runs the export `name` by.
fn library_name(name: &str) -> &str {
    ALIASES
        .iter()
        .find(|(a, _)| *a == name)
        .map_or(name, |(_, f)| f)
}

/// Whether [`dispatch_callext`] defines `name`: a call to a function the
/// unit declares but neither defines nor binds runs that definition, as a
/// native link takes the one its C library offers.
pub(in super::super) fn interp_supplies(name: &str) -> bool {
    let name = library_name(name);
    strtox::NAMES.contains(&name)
        || fenv_name(name)
        || math::NAMES.contains(&name)
        || string::NAMES.contains(&name)
        || printf::NAMES.contains(&name)
        || scan::NAMES.contains(&name)
        || locale::NAMES.contains(&name)
        || stream::NAMES.contains(&name)
        || fd::NAMES.contains(&name)
        || stat::NAMES.contains(&name)
        || super::engine::runs(name)
        || system::NAMES.contains(&name)
        || win32::NAMES.contains(&name)
        || win32_process::NAMES.contains(&name)
        || matches!(
            name,
            "exit"
                | "_Exit"
                | "_exit"
                | "abort"
                | "atexit"
                | "memcpy"
                | "memmove"
                | "memset"
                | "memcmp"
                | "write"
                | "_write"
                | "read"
                | "_read"
                | "pread"
                | "pwrite"
                | "lseek"
                | "lseek64"
                | "_lseek"
                | "_lseeki64"
                | "copy_file_range"
                | "close"
                | "malloc"
                | "calloc"
                | "realloc"
                | "posix_memalign"
                | "free"
                | "__iob_func"
                | "__acrt_iob_func"
                | "errno_location"
                | "fileno"
                | "_fileno"
                | "getenv"
                | "setenv"
                | "_putenv_s"
                | "dlopen"
                | "dlsym"
                | "dlclose"
                | "dlerror"
        )
}

fn fenv_name(name: &str) -> bool {
    matches!(
        name,
        "fegetround"
            | "fesetround"
            | "feclearexcept"
            | "feraiseexcept"
            | "fetestexcept"
            | "fegetexceptflag"
            | "fesetexceptflag"
            | "fegetenv"
            | "feholdexcept"
            | "fesetenv"
            | "feupdateenv"
            | "rint"
            | "rintf"
            | "nearbyint"
            | "nearbyintf"
            | "lrint"
            | "lrintf"
            | "llrint"
            | "llrintf"
    )
}

/// The `<fenv.h>` functions and the `<math.h>` functions that round in
/// the current direction (C99 7.6, 7.12.9.3-5), over the program's
/// floating-point environment; `None` for any other name. A `long double`
/// variant is the `double` one where the two types share a format.
fn fenv_call(name: &str, args: &[i64], mem: &mut Memory) -> Option<Result<i64, C5Error>> {
    let arg = |i: usize| {
        (args.get(i).copied())
            .ok_or_else(|| C5Error::Runtime(format!("vm_ssa: {name}: missing argument")))
    };
    let narrow_long_double =
        mem.target.long_double() == crate::badc_codegen::target::LongDoubleKind::F64;
    let call = || -> Result<i64, C5Error> {
        let fp = &mut mem.fp;
        Ok(match name {
            "fegetround" => i64::from(fp.get_round()),
            "fesetround" => i64::from(!fp.set_round(arg(0)? as i32)),
            "feclearexcept" => {
                fp.clear(arg(0)? as i32);
                0
            }
            "feraiseexcept" => {
                fp.raise(arg(0)? as i32);
                0
            }
            "fetestexcept" => i64::from(fp.test(arg(0)? as i32)),
            "fegetexceptflag" => {
                let raised = fp.test(arg(1)? as i32).to_le_bytes();
                let n = fp.except_size();
                mem.write_bytes(host_index(arg(0)?), &raised[..n])?;
                0
            }
            "fesetexceptflag" => {
                let n = fp.except_size();
                let mut b = [0u8; 4];
                b[..n].copy_from_slice(mem.read_bytes(host_index(arg(0)?), n)?);
                let fp = &mut mem.fp;
                let excepts = fp.flags_of(arg(1)? as i32);
                fp.flags = fp.flags & !excepts | fp.flags_of(i32::from_le_bytes(b)) & excepts;
                0
            }
            "fegetenv" | "feholdexcept" => {
                let img = fp.env_image();
                if name == "feholdexcept" {
                    fp.flags = 0;
                }
                mem.write_bytes(host_index(arg(0)?), &img)?;
                0
            }
            "fesetenv" | "feupdateenv" => {
                let raised = if name == "feupdateenv" { fp.flags } else { 0 };
                let (env, n) = (arg(0)?, fp.env_size());
                // glibc's FE_DFL_ENV is `(const fenv_t *)-1`.
                if env == -1 {
                    fp.set_default_env();
                } else {
                    let img = mem.read_bytes(host_index(env), n)?.to_vec();
                    mem.fp.set_env_image(&img);
                }
                mem.fp.flags |= raised;
                0
            }
            "rint" | "rintf" | "rintl" => fp.round_integral(arg(0)? as u64, true) as i64,
            "nearbyint" | "nearbyintf" | "nearbyintl" => {
                fp.round_integral(arg(0)? as u64, false) as i64
            }
            "lrint" | "lrintf" | "lrintl" => {
                fp.lrint(arg(0)? as u64, mem.target.long_width_bytes() as u32 * 8)
            }
            "llrint" | "llrintf" | "llrintl" => fp.lrint(arg(0)? as u64, 64),
            _ => unreachable!("{name} is no fenv_call name"),
        })
    };
    let known = fenv_name(name)
        || (narrow_long_double && matches!(name, "rintl" | "nearbyintl" | "lrintl" | "llrintl"));
    known.then(call)
}

/// Dispatch a libc binding by name. Implementations land here
/// as they're ported off the `Vm<H>` host-bridge into the
/// byte-addressed `Memory` model. Unimplemented bindings
/// return a runtime error so the caller sees which shim needs
/// writing next.
pub(super) fn dispatch_callext<H: Host>(
    name: &str,
    args: &[i64],
    mem: &mut Memory,
    host: &mut H,
) -> Result<i64, C5Error> {
    let name = library_name(name);
    if let Some(r) = fenv_call(name, args, mem) {
        return r;
    }
    if let Some(r) = math::call(name, args, mem) {
        return r;
    }
    if let Some(r) = strtox::call(name, args, mem) {
        return r;
    }
    if let Some(r) = string::call(name, args, mem) {
        return r;
    }
    if let Some(r) = scan::call(name, args, mem, host) {
        return r;
    }
    if let Some(r) = system::call(name, args, mem, host) {
        return r;
    }
    if let Some(r) = win32::call(name, args, mem, host) {
        return r;
    }
    if let Some(r) = win32_process::call(name, args, mem, host) {
        return r;
    }
    if let Some(r) = stream::call(name, args, mem, host) {
        return r;
    }
    if let Some(r) = fd::call(name, args, mem, host) {
        return r;
    }
    if let Some(r) = stat::call(name, args, mem, host) {
        return r;
    }
    if let Some(r) = locale::call(name, args, mem) {
        return r;
    }
    if let Some(r) = printf::call(name, args, mem, host) {
        return r;
    }
    if let Some(r) = fortify::call(name, args, mem, host) {
        return r;
    }
    match name {
        // `exit(int code)` terminates the hosted program (C99
        // 7.20.4.3). The Err ends the engine's run, whose driver
        // converts the sentinel back into the exit status.
        "exit" => {
            let code = args.first().copied().unwrap_or(0);
            Err(exit_signal(code))
        }
        "_Exit" | "_exit" => Err(ended_signal(args.first().copied().unwrap_or(0))),
        // `abort()` ends the program abnormally (C17 7.22.4.1), with the
        // status a shell reports for a process SIGABRT ends (128 + 6) and
        // the C runtime's on Windows (3). The interpreter's own process
        // goes on: it may be a library's.
        "abort" => Err(ended_signal(if mem.target.is_windows() { 3 } else { 134 })),
        // `int atexit(void (*func)(void))` (C17 7.22.4.2): `exit` and the
        // return from `main` call the function.
        "atexit" => {
            let f = args
                .first()
                .copied()
                .ok_or_else(|| C5Error::Runtime(format!("vm_ssa: {name} expects 1 arg")))?;
            mem.at_exit.push(f);
            Ok(0)
        }
        // `void *memcpy(void *dst, const void *src, size_t n)`.
        // c5's cdecl pushes args right-to-left; the walker
        // delivers them to `Inst::CallExt::args` in declared
        // order, so `args[0] = dst`, `args[1] = src`, `args[2] = n`.
        "memcpy" => {
            let (dst, src, n) = libc_three_arg(name, args)?;
            mem.check_data_access(src, n, AccessKind::Read)?;
            mem.check_data_access(dst, n, AccessKind::Write)?;
            mem.copy_within(dst, src, n)?;
            Ok(dst as i64)
        }
        // `void *memmove(void *dst, const void *src, size_t n)`
        // (C99 7.21.2.2): as memcpy, but defined when the objects
        // overlap. `copy_within` already moves.
        "memmove" => {
            let (dst, src, n) = libc_three_arg(name, args)?;
            mem.check_data_access(src, n, AccessKind::Read)?;
            mem.check_data_access(dst, n, AccessKind::Write)?;
            mem.copy_within(dst, src, n)?;
            Ok(dst as i64)
        }
        // `void *memset(void *dst, int val, size_t n)`. C99
        // 7.21.6.1 narrows `val` to `unsigned char` before
        // writing.
        "memset" => {
            let dst = args
                .first()
                .copied()
                .ok_or_else(|| C5Error::Runtime("vm_ssa: memset: missing dst".to_string()))?;
            let val = args.get(1).copied().unwrap_or(0) as u8;
            let n = libc_size(name, args.get(2).copied())?;
            if dst < 0 {
                return Err(C5Error::Runtime(format!(
                    "vm_ssa: memset: negative dst 0x{:x}",
                    host_index(dst),
                )));
            }
            mem.check_data_access(host_index(dst), n, AccessKind::Write)?;
            mem.fill_bytes(host_index(dst), val, n)?;
            Ok(dst)
        }
        // `int memcmp(const void *s1, const void *s2, size_t n)`.
        // C99 7.21.4.1: returns negative/zero/positive on the
        // first byte that differs, comparing as `unsigned char`.
        "memcmp" => {
            let (s1, s2, n) = libc_three_arg(name, args)?;
            mem.check_data_access(s1, n, AccessKind::Read)?;
            mem.check_data_access(s2, n, AccessKind::Read)?;
            for i in 0..n {
                let a = mem.read_bytes(s1 + i, 1)?[0];
                let b = mem.read_bytes(s2 + i, 1)?[0];
                if a != b {
                    return Ok(a as i64 - b as i64);
                }
            }
            Ok(0)
        }
        // `ssize_t write(int fd, const void *buf, size_t count)`, and the
        // Microsoft C runtime's `int _write(int, const void *, unsigned)`.
        // Routes through `host.write`; fd 1 / 2 land on stdout /
        // stderr by convention.
        "write" | "_write" => {
            if args.len() < 3 {
                return Err(C5Error::Runtime("vm_ssa: write expects 3 args".to_string()));
            }
            let fd = args[0];
            let buf_addr = args[1];
            let n = libc_size(name, Some(args[2]))?;
            if buf_addr < 0 {
                return Err(C5Error::Runtime(format!(
                    "vm_ssa: write: negative buf addr 0x{buf_addr:x}",
                )));
            }
            let owned = mem.read_bytes(host_index(buf_addr), n)?.to_vec();
            if mem.text_mode(fd) {
                return Ok(match fd::write_all(host, fd, &owned, true) {
                    (0, Some(e)) => host_written(-i64::from(e), mem),
                    (done, _) => done as i64,
                });
            }
            Ok(host_written(host.write(fd, &owned), mem))
        }
        // `ssize_t read(int fd, void *buf, size_t count)`, and `_read`.
        "read" | "_read" => {
            if args.len() < 3 {
                return Err(C5Error::Runtime("vm_ssa: read expects 3 args".to_string()));
            }
            let fd = args[0];
            let buf_addr = args[1];
            let n = libc_size(name, Some(args[2]))?;
            if buf_addr < 0 {
                return Err(C5Error::Runtime(format!(
                    "vm_ssa: read: negative buf addr 0x{buf_addr:x}",
                )));
            }
            // POSIX: a read of zero bytes returns 0 and has no other result.
            if n == 0 {
                return Ok(0);
            }
            // No more can arrive than the memory past `buf` holds.
            let n = n.min(mem.bytes.len().saturating_sub(host_index(buf_addr)));
            if mem.text_mode(fd) {
                return match fd::read_text(mem, host, fd, n) {
                    Ok(text) => {
                        mem.write_bytes(host_index(buf_addr), &text)?;
                        Ok(text.len() as i64)
                    }
                    Err(e) => Ok(host_written(e, mem)),
                };
            }
            let mut buf = alloc::vec![0u8; n];
            let read_bytes = host.read(fd, &mut buf);
            if read_bytes < 0 {
                return Ok(host_written(read_bytes, mem));
            }
            let actual = host_index(read_bytes).min(n);
            mem.write_bytes(host_index(buf_addr), &buf[..actual])?;
            Ok(read_bytes)
        }
        // `pread` / `pwrite` (POSIX): the transfer at `offset`, the
        // descriptor's own position left where it was; a descriptor that
        // cannot seek fails with ESPIPE.
        "pread" | "pwrite" => {
            if args.len() < 4 {
                return Err(C5Error::Runtime(format!("vm_ssa: {name} expects 4 args")));
            }
            let (fd, buf_addr, offset) = (args[0], host_index(args[1]), args[3]);
            let n = libc_size(name, Some(args[2]))?;
            let here = host.seek(fd, 0, 1);
            if here < 0 || host.seek(fd, offset, 0) < 0 {
                mem.set_errno(29);
                return Ok(-1);
            }
            let done = if name == "pread" {
                let n = n.min(mem.bytes.len().saturating_sub(buf_addr));
                let mut buf = alloc::vec![0u8; n];
                let got = host.read(fd, &mut buf);
                if got > 0 {
                    mem.write_bytes(buf_addr, &buf[..host_index(got).min(n)])?;
                }
                got
            } else {
                let owned = mem.read_bytes(buf_addr, n)?.to_vec();
                host_written(host.write(fd, &owned), mem)
            };
            host.seek(fd, here, 0);
            Ok(done)
        }
        // `lseek` and its Windows and large-file spellings: the new position,
        // or -1 with ESPIPE for a descriptor that cannot seek. `_lseek`
        // takes and returns a 32-bit `long`.
        "lseek" | "lseek64" | "_lseek" | "_lseeki64" => {
            if args.len() < 3 {
                return Err(C5Error::Runtime(format!("vm_ssa: {name} expects 3 args")));
            }
            let offset = match name {
                "_lseek" => args[1] as i32 as i64,
                _ => args[1],
            };
            let at = host.seek(args[0], offset, args[2] as i32);
            mem.fd_lookahead.remove(&args[0]);
            if at < 0 {
                mem.set_errno(29);
            }
            Ok(at)
        }
        // Linux `copy_file_range`: up to `len` bytes from `fd_in` to
        // `fd_out`. A null offset pointer names the descriptor's own
        // position, which the copy advances; a non-null one names the
        // start, leaves the descriptor alone and advances by the count.
        "copy_file_range" => {
            if args.len() < 6 {
                return Err(C5Error::Runtime(
                    "vm_ssa: copy_file_range expects 6 args".into(),
                ));
            }
            let (fd_in, off_in, fd_out, off_out) = (args[0], args[1], args[2], args[3]);
            let len = libc_size(name, Some(args[4]))?;
            let mut moved = Vec::new();
            for (fd, ptr) in [(fd_in, off_in), (fd_out, off_out)] {
                let here = host.seek(fd, 0, 1);
                let start = match ptr {
                    0 => here,
                    p => load_from_memory(mem, host_index(p), LoadKind::I64)?,
                };
                if here < 0 || host.seek(fd, start, 0) < 0 {
                    mem.set_errno(29);
                    return Ok(-1);
                }
                moved.push((fd, ptr, here, start));
            }
            let mut buf = alloc::vec![0u8; len];
            let got = host.read(fd_in, &mut buf);
            let done = if got > 0 {
                host_written(host.write(fd_out, &buf[..host_index(got)]), mem)
            } else {
                got
            };
            for &(fd, ptr, here, start) in &moved {
                if ptr != 0 {
                    host.seek(fd, here, 0);
                    if done > 0 {
                        store_to_memory(mem, host_index(ptr), start + done, StoreKind::I64)?;
                    }
                }
            }
            Ok(done)
        }
        // `int close(int fd)` -- pure host bridge.
        "close" => {
            let fd = args.first().copied().unwrap_or(-1);
            mem.closed(fd);
            Ok(host.close(fd))
        }
        // `void *malloc(size_t n)` -- bump-pointer heap. A null pointer
        // with `errno` set to ENOMEM when the space cannot be allocated
        // (C99 7.20.3), as the C libraries do.
        "malloc" => {
            let n = alloc_size(name, args, 0)?;
            Ok(guest_alloc(mem, Some(n)))
        }
        // `void *calloc(size_t nmemb, size_t size)` (C99 7.20.3.1): a
        // product past `size_t` is space that cannot be allocated. The
        // heap hands out zeroed bytes.
        "calloc" => {
            let n = alloc_size(name, args, 0)?.checked_mul(alloc_size(name, args, 1)?);
            Ok(guest_alloc(mem, n))
        }
        // `void *realloc(void *ptr, size_t size)` (C99 7.20.3.4): a new
        // object holding the old one's bytes up to the lesser size; when
        // it cannot be allocated, a null pointer, and the old object
        // stays as it was.
        "realloc" => {
            let ptr = args.first().copied().unwrap_or(0);
            let n = alloc_size(name, args, 1)?;
            if ptr == 0 {
                return Ok(guest_alloc(mem, Some(n)));
            }
            let p = host_index(ptr);
            let Some(old) = mem.allocation_at(p) else {
                return Err(C5Error::Runtime(format!(
                    "realloc of unknown pointer 0x{p:x} (not returned by malloc)"
                )));
            };
            let Allocation { len, freed, id, .. } = mem.allocations[old];
            if freed && mem.track_pointers {
                return Err(C5Error::Runtime(format!(
                    "realloc of allocation #{id} at 0x{p:x} after it was freed"
                )));
            }
            let base = guest_alloc(mem, Some(n));
            if base != 0 {
                mem.copy_within(host_index(base), p, len.min(host_index_u64(n)))?;
                if !freed {
                    mem.release(old);
                }
            }
            Ok(base)
        }
        "posix_memalign" => {
            let out_ptr = args.first().copied().unwrap_or(0);
            let align = alloc_size(name, args, 1)?;
            let n = alloc_size(name, args, 2)?;
            if !align.is_power_of_two() || align < 8 {
                return Ok(22);
            }
            let base = mem.heap_alloc_aligned(n, align);
            if base == 0 {
                return Ok(12);
            }
            mem.write_bytes(host_index(out_ptr), &(base as u64).to_le_bytes())?;
            Ok(0)
        }
        "free" => mem
            .free(host_index(args.first().copied().unwrap_or(0)))
            .map(|()| 0),
        // The bundled headers reach a stream through its data symbol (`dlsym`
        // below) or `__acrt_iob_func(n)`, and `errno` through `errno_location()`.
        "__iob_func" => Ok(mem.stdio() as i64),
        "__acrt_iob_func" => match args.first().copied().unwrap_or(0) {
            n @ 0..=2 => Ok((mem.stdio() + host_index(n) * STDIO_FILE_BYTES) as i64),
            n => Err(C5Error::Runtime(format!(
                "`__acrt_iob_func({n})` names no standard stream"
            ))),
        },
        "errno_location" => Ok((mem.stdio() + STDIO_ERRNO) as i64),
        "fileno" | "_fileno" => stream_fd(name, args, 0, mem),
        // `char *getenv(const char *name)` -- on hit, the host's
        // value is copied into the heap so the returned pointer
        // stays valid through subsequent allocations (the host's
        // own buffer may not).
        "getenv" => {
            let name_addr = args
                .first()
                .copied()
                .ok_or_else(|| C5Error::Runtime("vm_ssa: getenv: missing name".to_string()))?;
            if name_addr < 0 {
                return Err(C5Error::Runtime(format!(
                    "vm_ssa: getenv: bad name addr 0x{name_addr:x}",
                )));
            }
            let env_name = read_cstring(mem, host_index(name_addr))?;
            Ok(match host.getenv(&env_name) {
                Some(value) => mem.install_cstring(value.as_bytes()) as i64,
                None => 0,
            })
        }
        // `int setenv(const char *name, const char *value, int overwrite)`.
        // C99 doesn't standardize setenv; this matches POSIX.
        // The `int overwrite` is normalized through the `Overwrite`
        // enum at the trait boundary.
        "setenv" => {
            if args.len() < 3 {
                return Err(C5Error::Runtime(
                    "vm_ssa: setenv expects 3 args".to_string(),
                ));
            }
            let name_addr = args[0];
            let val_addr = args[1];
            let overwrite = if args[2] != 0 {
                crate::badc_backend::host::Overwrite::Force
            } else {
                crate::badc_backend::host::Overwrite::Skip
            };
            if name_addr < 0 || val_addr < 0 {
                return Err(C5Error::Runtime(format!(
                    "vm_ssa: setenv: bad addrs name=0x{name_addr:x} val=0x{val_addr:x}",
                )));
            }
            let env_name = read_cstring(mem, host_index(name_addr))?;
            let env_val = read_cstring(mem, host_index(val_addr))?;
            host.setenv(&env_name, &env_val, overwrite);
            Ok(0)
        }
        // `int _putenv_s(const char *name, const char *value)` -- msvcrt's
        // 2-argument setter, always replacing. The Windows `<stdlib.h>`
        // setenv wrapper calls it after its own overwrite check, so the
        // bridge forces the write.
        "_putenv_s" => {
            if args.len() < 2 {
                return Err(C5Error::Runtime(
                    "vm_ssa: _putenv_s expects 2 args".to_string(),
                ));
            }
            let name_addr = args[0];
            let val_addr = args[1];
            if name_addr < 0 || val_addr < 0 {
                return Err(C5Error::Runtime(format!(
                    "vm_ssa: _putenv_s: bad addrs name=0x{name_addr:x} val=0x{val_addr:x}",
                )));
            }
            let env_name = read_cstring(mem, host_index(name_addr))?;
            let env_val = read_cstring(mem, host_index(val_addr))?;
            host.setenv(
                &env_name,
                &env_val,
                crate::badc_backend::host::Overwrite::Force,
            );
            Ok(0)
        }
        // `void *dlopen(const char *filename, int flags)` -- a NULL
        // filename maps to `Option::None` so the host can produce
        // dlopen(NULL, ...) (the global symbol table).
        "dlopen" => {
            if args.len() < 2 {
                return Err(C5Error::Runtime(
                    "vm_ssa: dlopen expects 2 args".to_string(),
                ));
            }
            let path_addr = args[0];
            let flags = args[1];
            let path = if path_addr == 0 {
                None
            } else if path_addr < 0 {
                return Err(C5Error::Runtime(format!(
                    "vm_ssa: dlopen: bad path addr 0x{path_addr:x}",
                )));
            } else {
                Some(read_cstring(mem, host_index(path_addr))?)
            };
            Ok(host.dlopen(path.as_deref(), flags))
        }
        // `void *dlsym(void *handle, const char *name)` -- the address
        // `&name` gives for a function the interpreter or the host
        // supplies, under any handle; else the host's, which the program
        // cannot call.
        "dlsym" => {
            if args.len() < 2 {
                return Err(C5Error::Runtime("vm_ssa: dlsym expects 2 args".to_string()));
            }
            let handle = args[0];
            let name_addr = args[1];
            if name_addr < 0 {
                return Err(C5Error::Runtime(format!(
                    "vm_ssa: dlsym: bad name addr 0x{name_addr:x}",
                )));
            }
            let sym = read_cstring(mem, host_index(name_addr))?;
            if let Some(at) = std_stream_object(mem.stdio(), &sym) {
                return Ok(at as i64);
            }
            if interp_supplies(&sym) || host.supplies_ext(&sym) {
                return Ok(mem.proc_address(&sym));
            }
            Ok(host.dlsym(handle, &sym))
        }
        // `int dlclose(void *handle)` -- pure host bridge.
        "dlclose" => {
            let handle = args.first().copied().unwrap_or(0);
            Ok(host.dlclose(handle))
        }
        // `char *dlerror(void)` -- copy the most recent loader
        // error into the heap so the returned pointer outlives
        // any subsequent dl-family call (whose host-side static
        // buffer would otherwise be clobbered).
        "dlerror" => Ok(match host.dlerror() {
            Some(msg) => mem.install_cstring(msg.as_bytes()) as i64,
            None => 0,
        }),
        // TODO: the library surface bound here is partial; `strcpy`,
        // `abs` and `atoi` are among the calls with no binding.
        _ => {
            let mut vm_mem = VmMemory::new(mem);
            if let Some(res) = host.call_ext(name, args, &mut vm_mem) {
                return match res? {
                    HostCall::Return(v) => Ok(v),
                    HostCall::Suspend(tag) => Err(C5Error::Runtime(format!(
                        "vm_ssa: host call `{name}` suspended (tag {tag}) in a non-suspendable context",
                    ))),
                };
            }
            Err(C5Error::Runtime(format!(
                "vm_ssa: library call `{name}` is not implemented under --interp",
            )))
        }
    }
}

/// Dispatch an external call in an engine context where cooperative host
/// suspension is supported. Built-in C library symbols take precedence over
/// [`Host::call_ext`].
pub(in super::super) fn dispatch_host_or_lib<H: Host>(
    name: &str,
    args: &[i64],
    mem: &mut Memory,
    host: &mut H,
) -> Result<HostCall, C5Error> {
    if !interp_supplies(name) {
        let mut vm_mem = VmMemory::new(mem);
        if let Some(res) = host.call_ext(name, args, &mut vm_mem) {
            return res;
        }
    }
    dispatch_callext(name, args, mem, host).map(HostCall::Return)
}

/// The result of `write` for the host's `wrote`: the count, or -1 with `errno` set.
fn host_written(wrote: i64, mem: &mut Memory) -> i64 {
    if wrote < 0 {
        mem.set_errno(-wrote as i32);
        return -1;
    }
    wrote
}
