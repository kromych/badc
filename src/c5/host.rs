//! Host bridge -- the trait that abstracts every system-level service the
//! VM's intrinsic layer needs (file IO, env, real stdio).
//!
//! The split is what makes the rest of the library `no_std`-clean: the
//! VM is generic over `H: Host`, and concrete impls (`StdHost`) carry
//! the host-specific state (`fd_table`, `next_fd`). Embedded /
//! sandboxed consumers can plug in their own impl that, e.g., stubs
//! out file IO or routes `printf` over a UART.
//!
//! Method semantics mirror POSIX:
//!  - `open` returns a non-negative fd or `-1` on failure
//!  - `read` / `write` return bytes processed or `-1`
//!  - `close` returns 0 / `-1`
//!  - `getenv` returns `Some(String)` on hit, `None` on miss
//!  - `setenv` takes an [`Overwrite`] enum (was previously `i64`,
//!    inherited from the C-side calling convention)
//!
//! fd 0 is conventionally stdin, fd 1 stdout, fd 2 stderr; the VM
//! special-cases them in intrinsics but the trait hides whether they map
//! to host streams, in-memory buffers, or are just refused.

/// Whether the platform's `std` reads a clock. `wasm32-unknown-unknown`'s
/// does not: `SystemTime::now` and `Instant::now` panic there, so a time is
/// the embedder's to supply.
pub(crate) const STD_HAS_CLOCK: bool = !cfg!(all(target_family = "wasm", target_os = "unknown"));

/// Whether the platform's `std` starts threads. `wasm32-unknown-unknown`'s
/// does not: `thread::spawn` panics there.
pub(crate) const STD_HAS_THREADS: bool = !cfg!(all(target_family = "wasm", target_os = "unknown"));

use alloc::string::String;
use alloc::vec::Vec;

/// The access and creation an open asks for: `open`'s flags (POSIX) or
/// `fopen`'s mode (C99 7.19.5.3), decoded.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OpenHow {
    pub read: bool,
    pub write: bool,
    pub append: bool,
    pub create: bool,
    pub truncate: bool,
    /// Fail when the file exists (`O_EXCL`, `fopen`'s `x`).
    pub exclusive: bool,
}

impl OpenHow {
    /// `fopen`'s `mode`: `r` reads, `w` creates or truncates, `a` appends,
    /// `+` adds the other direction, and `x` fails when the file exists
    /// (C11 7.21.5.3p5). `None` for another first letter.
    pub fn of_fopen_mode(mode: &str) -> Option<Self> {
        let plus = mode.contains('+');
        let how = match mode.as_bytes().first()? {
            b'r' => Self {
                read: true,
                write: plus,
                ..Self::default()
            },
            b'w' => Self {
                read: plus,
                write: true,
                create: true,
                truncate: true,
                ..Self::default()
            },
            b'a' => Self {
                read: plus,
                write: true,
                append: true,
                create: true,
                ..Self::default()
            },
            _ => return None,
        };
        Some(Self {
            exclusive: mode.contains('x'),
            ..how
        })
    }
}

/// Whether [`Host::setenv`] should replace an existing value.
///
/// Mirrors POSIX `setenv`'s third argument, but as a typed enum so the
/// trait signature can't be passed an arbitrary integer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overwrite {
    /// Leave the existing value alone if `name` is already set.
    Skip,
    /// Replace any existing value.
    Force,
}

/// Outcome of a host-supplied external function call ([`Host::call_ext`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostCall {
    /// Call completed synchronously with scalar return value `val`.
    Return(i64),
    /// Suspend the interpreter cooperatively with host-defined `tag`;
    /// the embedder later delivers the call's return value via
    /// [`crate::c5::vm::VmSession::resume_with`] or
    /// [`crate::c5::vm::VmDebugger::resume_after_host`].
    Suspend(u64),
}

/// The last component of `path`, split at `/` or `\`: the object writer
/// and the linker name files after paths either host spells.
pub(crate) fn path_base_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

pub trait Host {
    /// Open `name` for reading. Returns a fresh non-negative fd or `-1`.
    fn open(&mut self, name: &str) -> i64;

    /// Close `fd`. Returns 0 on success, `-1` if `fd` wasn't open.
    fn close(&mut self, fd: i64) -> i64;

    /// Read up to `buf.len()` bytes from `fd` into `buf`. Returns the
    /// number of bytes read, or `-1` on failure. fd 0 reads stdin.
    fn read(&mut self, fd: i64, buf: &mut [u8]) -> i64;

    /// Write `buf` to `fd`. Returns bytes written, or `-1` on failure.
    /// fd 1 -> stdout, fd 2 -> stderr.
    fn write(&mut self, fd: i64, buf: &[u8]) -> i64;

    /// Look up `name` in the host environment. None on miss.
    fn getenv(&mut self, name: &str) -> Option<String>;

    /// Set `name` to `value`, honoring `overwrite`.
    fn setenv(&mut self, name: &str, value: &str, overwrite: Overwrite);

    /// The environment as `NAME=value` strings, what `getenv` reads.
    fn environment(&mut self) -> Vec<String> {
        Vec::new()
    }

    /// `dlopen` -- load a shared library at runtime. `path = None`
    /// is POSIX `dlopen(NULL, ...)` (the global symbol table). Return
    /// value is an opaque handle the host gets to interpret -- 0
    /// signals failure, anything else is a valid handle. Host impls
    /// that don't support runtime loading return 0 and `dlerror`
    /// returns a "not supported" message.
    fn dlopen(&mut self, path: Option<&str>, flags: i64) -> i64;

    /// `dlsym` -- look up `name` in `handle`. Returns the symbol's
    /// native address (as an integer) or 0 on miss / unsupported.
    fn dlsym(&mut self, handle: i64, name: &str) -> i64;

    /// `dlclose` -- unload a previously dlopened handle. Returns 0
    /// on success, non-zero on failure.
    fn dlclose(&mut self, handle: i64) -> i64;

    /// `dlerror` -- the most recent loader error message (or None
    /// if no error has occurred since the last call). Mirrors POSIX:
    /// fetching the error consumes it.
    fn dlerror(&mut self) -> Option<String>;

    /// Open `name` as `how` asks. Returns a fresh fd, or minus the `errno`
    /// value of the failure, as every target numbers it. The default opens
    /// a read through [`Self::open`] and fails a write with `EROFS`.
    fn open_how(&mut self, name: &str, how: OpenHow) -> i64 {
        if !how.write && !how.create {
            let fd = self.open(name);
            return if fd >= 0 { fd } else { -ENOENT };
        }
        -EROFS
    }

    /// Remove the file named `name` (C99 7.19.4.1). Returns 0 on success or
    /// minus an `errno` value on failure; the default refuses writes.
    fn remove(&mut self, _name: &str) -> i64 {
        -EROFS
    }

    /// A temporary file open for update and removed when it is closed or
    /// the program ends (C99 7.19.4.3). Returns a fresh fd, or minus the
    /// `errno` value of the failure; the default has no files to write.
    fn tmpfile(&mut self) -> i64 {
        -EROFS
    }

    /// Move `fd`'s file position as `lseek` does, from the start, the
    /// current position or the end for `whence` 0, 1 or 2. Returns the new
    /// position, or -1; the default cannot seek.
    fn seek(&mut self, _fd: i64, _offset: i64, _whence: i32) -> i64 {
        -1
    }

    /// The calendar time in seconds since 1970-01-01 UTC, or -1 where the
    /// host has no clock (C99 7.23.2.4).
    fn time(&mut self) -> i64 {
        -1
    }

    /// Microseconds since the host was made, or -1 where it cannot tell.
    fn elapsed_micros(&mut self) -> i64 {
        -1
    }

    /// Whether this host supplies the external symbol `name` for interpreted
    /// calls. Checked during VM linking alongside the interpreter's C library.
    fn supplies_ext(&self, _name: &str) -> bool {
        false
    }

    /// Invoke a host-supplied external function. Arguments arrive in scalar
    /// SSA register form (`f32` values use [`crate::c5::vm::vm_arg_f32`]).
    /// Returns `None` if `name` is not handled by this host.
    fn call_ext(
        &mut self,
        _name: &str,
        _args: &[i64],
        _mem: &mut crate::c5::vm::VmMemory<'_>,
    ) -> Option<Result<HostCall, crate::c5::error::C5Error>> {
        None
    }
}

/// The `errno` values [`Host::open_how`] reports, the same on every target.
const ENOENT: i64 = 2;
const EROFS: i64 = 30;

#[cfg(feature = "std")]
mod std_host {
    use super::{Host, OpenHow, Overwrite};
    use crate::hash::HashMap;
    use alloc::string::String;
    use std::fs::File;
    use std::io::{Read, Write as IoWrite};

    /// Default [`Host`] impl, available when the `std` feature is on
    /// (the default). File IO goes through `std::fs` and stdio through
    /// `std::io::{stdin, stdout, stderr}`. The guest reads the process
    /// environment and writes its own overlay of it, so a guest run never
    /// changes the environment of the process that hosts it.
    pub struct StdHost {
        fd_table: HashMap<i64, File>,
        next_fd: i64,
        started: std::time::Instant,
        /// The handles the loader returned and has not closed, each with
        /// the opens it stands for. A program's `dlsym` and `dlclose` name
        /// one of these: the host loader dereferences what it is given.
        libraries: HashMap<i64, u32>,
        /// The failure of a call refused here, for the next `dlerror`.
        loader_error: Option<String>,
        /// The variables the guest set, over the process environment.
        env: HashMap<String, String>,
    }

    impl Default for StdHost {
        fn default() -> Self {
            // Start fds at 3: 0/1/2 are stdin/stdout/stderr (never in
            // the table; the trait's read/write special-case them).
            Self {
                fd_table: HashMap::default(),
                next_fd: 3,
                started: std::time::Instant::now(),
                libraries: HashMap::default(),
                loader_error: None,
                env: HashMap::default(),
            }
        }
    }

    /// The handles `dlsym` takes that no `dlopen` returns: `RTLD_DEFAULT`
    /// and `RTLD_NEXT`, and on macOS `RTLD_SELF` and `RTLD_MAIN_ONLY`.
    #[cfg(target_os = "macos")]
    const PSEUDO_HANDLES: &[i64] = &[-1, -2, -3, -5];
    #[cfg(all(unix, not(target_os = "macos")))]
    const PSEUDO_HANDLES: &[i64] = &[0, -1];
    #[cfg(windows)]
    const PSEUDO_HANDLES: &[i64] = &[];

    impl StdHost {
        /// Record a handle the loader returned.
        fn opened(&mut self, handle: i64) -> i64 {
            if handle != 0 {
                *self.libraries.entry(handle).or_insert(0) += 1;
            }
            handle
        }

        /// Whether `handle` is one the loader returned and has not closed
        /// (POSIX `dlsym`: a handle "returned from a call to dlopen()").
        fn is_open(&mut self, handle: i64, call: &str) -> bool {
            let open = self.libraries.contains_key(&handle);
            if !open {
                self.loader_error = Some(format!("{call}: invalid handle {handle:#x}"));
            }
            open
        }

        /// Drop one open of `handle`.
        fn closed(&mut self, handle: i64) {
            if let Some(opens) = self.libraries.get_mut(&handle) {
                *opens -= 1;
                if *opens == 0 {
                    self.libraries.remove(&handle);
                }
            }
        }

        fn install(&mut self, file: File) -> i64 {
            let fd = self.next_fd;
            self.next_fd += 1;
            self.fd_table.insert(fd, file);
            fd
        }
    }

    /// The `errno` value of an open failure, numbered as on every target.
    fn errno_of(e: &std::io::Error) -> i64 {
        use std::io::ErrorKind;
        match e.kind() {
            ErrorKind::NotFound => 2,
            ErrorKind::PermissionDenied => 13,
            ErrorKind::AlreadyExists => 17,
            ErrorKind::NotADirectory => 20,
            ErrorKind::IsADirectory => 21,
            ErrorKind::InvalidInput => 22,
            _ => 5,
        }
    }

    impl Host for StdHost {
        fn open(&mut self, name: &str) -> i64 {
            match File::open(name) {
                Ok(file) => self.install(file),
                Err(_) => -1,
            }
        }

        fn open_how(&mut self, name: &str, how: OpenHow) -> i64 {
            let mut options = std::fs::OpenOptions::new();
            (options.read(how.read).write(how.write).append(how.append))
                .truncate(how.truncate)
                .create(how.create)
                .create_new(how.create && how.exclusive);
            match options.open(name) {
                Ok(file) => self.install(file),
                Err(e) => -errno_of(&e),
            }
        }

        fn remove(&mut self, name: &str) -> i64 {
            match std::fs::remove_file(name) {
                Ok(()) => 0,
                Err(e) => -errno_of(&e),
            }
        }

        fn tmpfile(&mut self) -> i64 {
            let dir = std::env::temp_dir();
            for k in 0..64 {
                let name = format!("badc-tmpfile-{}-{}-{k}", std::process::id(), self.next_fd);
                let path = dir.join(name);
                let mut options = std::fs::OpenOptions::new();
                options.read(true).write(true).create_new(true);
                // Windows removes the file when its handle closes; other
                // hosts unlink the name once the file is open.
                #[cfg(windows)]
                {
                    use std::os::windows::fs::OpenOptionsExt;
                    const FILE_FLAG_DELETE_ON_CLOSE: u32 = 0x0400_0000;
                    options
                        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
                        .share_mode(7);
                }
                match options.open(&path) {
                    Ok(file) => {
                        #[cfg(not(windows))]
                        let _ = std::fs::remove_file(&path);
                        return self.install(file);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(e) => return -errno_of(&e),
                }
            }
            -17
        }

        fn time(&mut self) -> i64 {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
            now.map_or(-1, |d| d.as_secs() as i64)
        }

        fn elapsed_micros(&mut self) -> i64 {
            self.started.elapsed().as_micros() as i64
        }

        fn seek(&mut self, fd: i64, offset: i64, whence: i32) -> i64 {
            use std::io::{Seek, SeekFrom};
            let pos = match whence {
                0 => SeekFrom::Start(offset as u64),
                1 => SeekFrom::Current(offset),
                2 => SeekFrom::End(offset),
                _ => return -1,
            };
            match self.fd_table.get_mut(&fd) {
                Some(file) => file.seek(pos).map_or(-1, |p| p as i64),
                None => -1,
            }
        }

        fn close(&mut self, fd: i64) -> i64 {
            if self.fd_table.remove(&fd).is_some() {
                0
            } else {
                -1
            }
        }

        fn read(&mut self, fd: i64, buf: &mut [u8]) -> i64 {
            let res = if fd == 0 {
                std::io::stdin().read(buf)
            } else {
                let Some(file) = self.fd_table.get_mut(&fd) else {
                    return -1;
                };
                file.read(buf)
            };
            res.map(|n| n as i64).unwrap_or(-1)
        }

        fn write(&mut self, fd: i64, buf: &[u8]) -> i64 {
            let res = match fd {
                1 => std::io::stdout().write(buf),
                2 => std::io::stderr().write(buf),
                _ => match self.fd_table.get_mut(&fd) {
                    Some(file) => file.write(buf),
                    None => return -1,
                },
            };
            res.map(|n| n as i64).unwrap_or(-1)
        }

        fn getenv(&mut self, name: &str) -> Option<String> {
            (self.env.get(name).cloned()).or_else(|| std::env::var(name).ok())
        }

        fn setenv(&mut self, name: &str, value: &str, overwrite: Overwrite) {
            if overwrite == Overwrite::Force || self.getenv(name).is_none() {
                self.env.insert(String::from(name), String::from(value));
            }
        }

        fn environment(&mut self) -> Vec<String> {
            let host = std::env::vars_os()
                .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)));
            let host: Vec<(String, String)> =
                host.filter(|(k, _)| !self.env.contains_key(k)).collect();
            let set = self.env.iter().map(|(k, v)| (k.clone(), v.clone()));
            (host.into_iter().chain(set))
                .map(|(k, v)| format!("{k}={v}"))
                .collect()
        }

        // ---- libdl bridge. POSIX has `dlopen` / `dlsym` /
        // `dlclose` / `dlerror`; Windows ships analogous functions
        // (`LoadLibraryA` / `GetProcAddress` / `FreeLibrary` /
        // `GetLastError`) under different names in `kernel32`. The
        // two cfg arms below pick the right one per host. We don't
        // link the `libloading` crate -- avoiding a Cargo dependency
        // keeps the no_std story clean.

        #[cfg(unix)]
        fn dlopen(&mut self, path: Option<&str>, flags: i64) -> i64 {
            unsafe extern "C" {
                fn dlopen(
                    filename: *const std::os::raw::c_char,
                    flags: std::os::raw::c_int,
                ) -> *mut std::os::raw::c_void;
            }
            let flags_c = flags as std::os::raw::c_int;
            match path {
                Some(s) => {
                    let cs = match std::ffi::CString::new(s) {
                        Ok(cs) => cs,
                        // Embedded NUL -- not a legal path. POSIX
                        // would also refuse, just sets dlerror; we
                        // mirror that with a 0 handle.
                        Err(_) => return 0,
                    };
                    let handle = unsafe { dlopen(cs.as_ptr(), flags_c) as i64 };
                    self.opened(handle)
                }
                None => {
                    let handle = unsafe { dlopen(std::ptr::null(), flags_c) as i64 };
                    self.opened(handle)
                }
            }
        }

        #[cfg(unix)]
        fn dlsym(&mut self, handle: i64, name: &str) -> i64 {
            unsafe extern "C" {
                fn dlsym(
                    handle: *mut std::os::raw::c_void,
                    name: *const std::os::raw::c_char,
                ) -> *mut std::os::raw::c_void;
            }
            let cs = match std::ffi::CString::new(name) {
                Ok(cs) => cs,
                Err(_) => return 0,
            };
            if !PSEUDO_HANDLES.contains(&handle) && !self.is_open(handle, "dlsym") {
                return 0;
            }
            unsafe { dlsym(handle as *mut _, cs.as_ptr()) as i64 }
        }

        #[cfg(unix)]
        fn dlclose(&mut self, handle: i64) -> i64 {
            unsafe extern "C" {
                fn dlclose(handle: *mut std::os::raw::c_void) -> std::os::raw::c_int;
            }
            if !self.is_open(handle, "dlclose") {
                return -1;
            }
            self.closed(handle);
            unsafe { dlclose(handle as *mut _) as i64 }
        }

        #[cfg(unix)]
        fn dlerror(&mut self) -> Option<String> {
            unsafe extern "C" {
                fn dlerror() -> *const std::os::raw::c_char;
            }
            if let Some(refused) = self.loader_error.take() {
                return Some(refused);
            }
            let ptr = unsafe { dlerror() };
            if ptr.is_null() {
                None
            } else {
                // The pointer is valid until the *next* dlerror
                // call; copy out before returning so callers can
                // hold the message past further dl* operations.
                Some(
                    unsafe { std::ffi::CStr::from_ptr(ptr) }
                        .to_string_lossy()
                        .into_owned(),
                )
            }
        }

        // ---- Windows. `LoadLibraryA` / `GetProcAddress` /
        // `FreeLibrary` map cleanly to dlopen / dlsym / dlclose. For
        // dlopen(NULL) we return `GetModuleHandleA(NULL)` -- the
        // main process handle -- which lets `GetProcAddress` look up
        // symbols in the executable itself. POSIX's "search every
        // loaded library" behavior is not reproduced; callers that
        // need a libc symbol should `dlopen("ucrtbase.dll")`
        // explicitly. dlerror is approximated via `GetLastError +
        // FormatMessageA`.

        #[cfg(windows)]
        fn dlopen(&mut self, path: Option<&str>, _flags: i64) -> i64 {
            type Hmodule = *mut std::os::raw::c_void;
            unsafe extern "system" {
                fn LoadLibraryA(name: *const std::os::raw::c_char) -> Hmodule;
                fn GetModuleHandleA(name: *const std::os::raw::c_char) -> Hmodule;
            }
            match path {
                Some(s) => {
                    let cs = match std::ffi::CString::new(s) {
                        Ok(cs) => cs,
                        Err(_) => return 0,
                    };
                    let handle = unsafe { LoadLibraryA(cs.as_ptr()) as i64 };
                    self.opened(handle)
                }
                None => {
                    let handle = unsafe { GetModuleHandleA(std::ptr::null()) as i64 };
                    self.opened(handle)
                }
            }
        }

        #[cfg(windows)]
        fn dlsym(&mut self, handle: i64, name: &str) -> i64 {
            type Hmodule = *mut std::os::raw::c_void;
            unsafe extern "system" {
                fn GetProcAddress(
                    handle: Hmodule,
                    name: *const std::os::raw::c_char,
                ) -> *mut std::os::raw::c_void;
            }
            if !PSEUDO_HANDLES.contains(&handle) && !self.is_open(handle, "dlsym") {
                return 0;
            }
            let cs = match std::ffi::CString::new(name) {
                Ok(cs) => cs,
                Err(_) => return 0,
            };
            unsafe { GetProcAddress(handle as Hmodule, cs.as_ptr()) as i64 }
        }

        #[cfg(windows)]
        fn dlclose(&mut self, handle: i64) -> i64 {
            type Hmodule = *mut std::os::raw::c_void;
            unsafe extern "system" {
                fn FreeLibrary(h: Hmodule) -> std::os::raw::c_int;
            }
            if !self.is_open(handle, "dlclose") {
                return -1;
            }
            self.closed(handle);
            // FreeLibrary returns nonzero on success, zero on
            // failure -- the inverse of POSIX dlclose. Translate.
            let r = unsafe { FreeLibrary(handle as Hmodule) };
            if r != 0 { 0 } else { -1 }
        }

        #[cfg(not(any(unix, windows)))]
        fn dlopen(&mut self, _path: Option<&str>, _flags: i64) -> i64 {
            self.loader_error = Some(String::from("dlopen: the platform has no dynamic loader"));
            0
        }

        #[cfg(not(any(unix, windows)))]
        fn dlsym(&mut self, _handle: i64, name: &str) -> i64 {
            self.loader_error = Some(format!("dlsym: {name}: the platform has no dynamic loader"));
            0
        }

        #[cfg(not(any(unix, windows)))]
        fn dlclose(&mut self, _handle: i64) -> i64 {
            -1
        }

        #[cfg(not(any(unix, windows)))]
        fn dlerror(&mut self) -> Option<String> {
            self.loader_error.take()
        }

        #[cfg(windows)]
        fn dlerror(&mut self) -> Option<String> {
            if let Some(refused) = self.loader_error.take() {
                return Some(refused);
            }
            unsafe extern "system" {
                fn GetLastError() -> u32;
                fn FormatMessageA(
                    flags: u32,
                    src: *const std::os::raw::c_void,
                    msg_id: u32,
                    lang_id: u32,
                    buf: *mut std::os::raw::c_char,
                    size: u32,
                    args: *mut *mut std::os::raw::c_void,
                ) -> u32;
            }
            const FORMAT_MESSAGE_FROM_SYSTEM: u32 = 0x0000_1000;
            const FORMAT_MESSAGE_IGNORE_INSERTS: u32 = 0x0000_0200;
            let err = unsafe { GetLastError() };
            if err == 0 {
                return None;
            }
            let mut buf = [0u8; 512];
            let n = unsafe {
                FormatMessageA(
                    FORMAT_MESSAGE_FROM_SYSTEM | FORMAT_MESSAGE_IGNORE_INSERTS,
                    std::ptr::null(),
                    err,
                    0,
                    buf.as_mut_ptr() as *mut _,
                    buf.len() as u32,
                    std::ptr::null_mut(),
                )
            };
            if n == 0 {
                return Some(format!("Windows error {err}"));
            }
            let slice = &buf[..n as usize];
            Some(String::from_utf8_lossy(slice).trim_end().to_string())
        }
    }
}

#[cfg(feature = "std")]
pub use std_host::StdHost;

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::{Host, Overwrite, StdHost};

    /// A guest's `setenv` writes its host's overlay: its own `getenv` sees
    /// the value, the process environment and another host do not, and a
    /// set that does not overwrite keeps what the process holds.
    #[test]
    fn setenv_writes_the_hosts_overlay_not_the_process() {
        let name = "BADC_STDHOST_OVERLAY_PROBE";
        let mut a = StdHost::default();
        a.setenv(name, "1", Overwrite::Skip);
        assert_eq!(a.getenv(name).as_deref(), Some("1"));
        a.setenv(name, "2", Overwrite::Skip);
        assert_eq!(a.getenv(name).as_deref(), Some("1"));
        a.setenv(name, "3", Overwrite::Force);
        assert_eq!(a.getenv(name).as_deref(), Some("3"));
        assert!(std::env::var(name).is_err());
        assert_eq!(StdHost::default().getenv(name), None);
        let path = std::env::var("PATH").ok();
        a.setenv("PATH", "/nowhere", Overwrite::Skip);
        assert_eq!(a.getenv("PATH"), path);
    }
}
