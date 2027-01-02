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
pub const STD_HAS_CLOCK: bool = !cfg!(all(target_family = "wasm", target_os = "unknown"));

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

/// The file [`Host::stat`] describes: an open descriptor's, or the one a
/// path names, through a final symbolic link (`Path`) or not (`Link`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatOf<'a> {
    Fd(i64),
    Path(&'a str),
    Link(&'a str),
}

/// A file's metadata as POSIX `struct stat` holds it (POSIX.1-2017
/// `<sys/stat.h>`): `mode` carries the `S_IF*` type bits and the permission
/// bits with the values every POSIX target gives them, and each time is
/// seconds and nanoseconds since 1970-01-01 UTC.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FileStat {
    pub dev: u64,
    pub ino: u64,
    pub mode: u32,
    pub nlink: u64,
    pub uid: u32,
    pub gid: u32,
    pub rdev: u64,
    pub size: i64,
    pub blksize: i64,
    pub blocks: i64,
    pub atime: (i64, i64),
    pub mtime: (i64, i64),
    pub ctime: (i64, i64),
    pub birthtime: (i64, i64),
}

/// `S_IFMT` and the file types in it, as every POSIX target numbers them.
pub const S_IFMT: u32 = 0o170_000;
pub const S_IFIFO: u32 = 0o010_000;
pub const S_IFCHR: u32 = 0o020_000;
pub const S_IFDIR: u32 = 0o040_000;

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
    /// [`crate::badc_backend::vm::VmSession::resume_with`] or
    /// [`crate::badc_backend::vm::VmDebugger::resume_after_host`].
    Suspend(u64),
}

/// The command line that Windows takes apart to `args`, in UTF-16 with a zero
/// at its end: a backslash counts as such unless a quotation mark follows.
pub(crate) fn windows_command_line(args: &[String]) -> Vec<u16> {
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
    line.encode_utf16().chain([0]).collect()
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

    /// Write `buf` to `fd`. Returns the bytes written, which may be fewer than `buf.len()`,
    /// or minus the `errno` value of the failure. fd 1 -> stdout, fd 2 -> stderr.
    fn write(&mut self, fd: i64, buf: &[u8]) -> i64;

    /// Deliver the output to `fd` that the host holds in a buffer. Returns 0, or minus the
    /// `errno` value of the failure; the default holds none.
    fn flush(&mut self, _fd: i64) -> i64 {
        0
    }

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

    /// Create one directory, applying the host's umask to the requested
    /// mode on Unix. Return zero or a negative errno.
    fn mkdir(&mut self, _name: &str, _mode: u32) -> i64 {
        -EROFS
    }

    /// Remove an empty directory. Return zero or a negative errno,
    /// using -39 for a nonempty directory.
    fn rmdir(&mut self, _name: &str) -> i64 {
        -EROFS
    }

    /// Move a file or directory. Return zero or a negative errno.
    fn rename(&mut self, _from: &str, _to: &str) -> i64 {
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

    /// Cut or extend the file of `fd` to `len` bytes, as `ftruncate` does; the position
    /// stays. Returns 0, or minus the `errno` value of the failure; the default refuses
    /// writes.
    fn truncate(&mut self, _fd: i64, _len: i64) -> i64 {
        -EROFS
    }

    /// The metadata of the file `of` names, or minus the `errno` value of the
    /// failure, as every target numbers it. The default has no files.
    fn stat(&mut self, of: StatOf<'_>) -> Result<FileStat, i64> {
        Err(if matches!(of, StatOf::Fd(_)) {
            -EBADF
        } else {
            -ENOENT
        })
    }

    /// The calendar time in seconds since 1970-01-01 UTC, or -1 where the
    /// host has no clock (C99 7.23.2.4).
    fn time(&mut self) -> i64 {
        -1
    }

    /// [`Host::time`] in nanoseconds, with the parts of a second that the
    /// host can tell.
    fn time_nanos(&mut self) -> i64 {
        self.time().saturating_mul(1_000_000_000)
    }

    /// The host's current directory, `None` where it has none.
    fn current_dir(&mut self) -> Option<String> {
        None
    }

    /// Microseconds since the host was made, or -1 where it cannot tell.
    fn elapsed_micros(&mut self) -> i64 {
        -1
    }

    /// Fills `out` with random bytes. False where the host has no source of
    /// them.
    fn random(&mut self, _out: &mut [u8]) -> bool {
        false
    }

    /// Whether this host supplies the external symbol `name` for interpreted
    /// calls. Checked during VM linking alongside the interpreter's C library.
    fn supplies_ext(&self, _name: &str) -> bool {
        false
    }

    /// Invoke a host-supplied external function. Arguments arrive in scalar
    /// SSA register form (`f32` values use [`crate::badc_backend::vm::vm_arg_f32`]).
    /// Returns `None` if `name` is not handled by this host.
    fn call_ext(
        &mut self,
        _name: &str,
        _args: &[i64],
        _mem: &mut crate::badc_backend::vm::VmMemory<'_>,
    ) -> Option<Result<HostCall, crate::badc_codegen::error::C5Error>> {
        None
    }
}

/// The `errno` values the host reports, the same on every target.
const ENOENT: i64 = 2;
pub(crate) const EBADF: i64 = 9;
const EROFS: i64 = 30;
/// The VM translates this host code to the guest's ENOTEMPTY.
pub(crate) const ENOTEMPTY: i64 = 39;

#[cfg(any(feature = "std", test))]
mod std_host {
    use super::{FileStat, Host, OpenHow, Overwrite, StatOf};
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

        /// The names `tmpfile` tries, in the system's temporary directory. They come from
        /// one sequence for every host in the process, so no name is made twice.
        pub(super) fn tmpfile_names(&self) -> impl Iterator<Item = std::path::PathBuf> + use<> {
            use core::sync::atomic::{AtomicU64, Ordering};
            static SEQ: AtomicU64 = AtomicU64::new(0);
            let (dir, pid) = (std::env::temp_dir(), std::process::id());
            (0..64).map(move |_| {
                let seq = SEQ.fetch_add(1, Ordering::Relaxed);
                dir.join(format!("badc-tmpfile-{pid}-{seq}"))
            })
        }

        /// The file open at `fd`.
        #[cfg(all(test, windows))]
        pub(super) fn fd_file(&self, fd: i64) -> Option<&File> {
            self.fd_table.get(&fd)
        }
    }

    /// The `errno` value of a failure, numbered as on every target.
    fn errno_of(e: &std::io::Error) -> i64 {
        use std::io::ErrorKind;
        match e.kind() {
            ErrorKind::NotFound => 2,
            ErrorKind::PermissionDenied => 13,
            ErrorKind::AlreadyExists => 17,
            ErrorKind::CrossesDevices => 18,
            ErrorKind::DirectoryNotEmpty => super::ENOTEMPTY,
            ErrorKind::NotADirectory => 20,
            ErrorKind::IsADirectory => 21,
            ErrorKind::InvalidInput => 22,
            ErrorKind::FileTooLarge => 27,
            ErrorKind::StorageFull => 28,
            ErrorKind::ReadOnlyFilesystem => 30,
            ErrorKind::BrokenPipe => 32,
            _ => 5,
        }
    }

    /// The metadata of `meta`'s file (Unix hosts).
    #[cfg(unix)]
    fn file_stat(meta: &std::fs::Metadata) -> FileStat {
        use std::os::unix::fs::MetadataExt;
        let birth = (meta.created().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| (d.as_secs() as i64, i64::from(d.subsec_nanos())));
        FileStat {
            dev: meta.dev(),
            ino: meta.ino(),
            mode: meta.mode(),
            nlink: meta.nlink(),
            uid: meta.uid(),
            gid: meta.gid(),
            rdev: meta.rdev(),
            size: meta.size() as i64,
            blksize: meta.blksize() as i64,
            blocks: meta.blocks() as i64,
            atime: (meta.atime(), meta.atime_nsec()),
            mtime: (meta.mtime(), meta.mtime_nsec()),
            ctime: (meta.ctime(), meta.ctime_nsec()),
            birthtime: birth.unwrap_or((meta.ctime(), meta.ctime_nsec())),
        }
    }

    /// The metadata of the open handle `h` (Windows hosts): the volume
    /// serial number and file index as the device and inode, a character
    /// device or a pipe by its type alone. `None` when Windows has none.
    #[cfg(windows)]
    fn handle_stat(h: std::os::windows::io::RawHandle) -> Option<FileStat> {
        #[repr(C)]
        #[derive(Default)]
        struct Info {
            attributes: u32,
            // FILETIMEs: two DWORDs each, so 4-byte aligned.
            times: [[u32; 2]; 3],
            volume: u32,
            size_high: u32,
            size_low: u32,
            links: u32,
            index_high: u32,
            index_low: u32,
        }
        const _: () = assert!(size_of::<Info>() == 52);
        unsafe extern "system" {
            fn GetFileInformationByHandle(
                h: std::os::windows::io::RawHandle,
                info: *mut Info,
            ) -> i32;
            fn GetFileType(h: std::os::windows::io::RawHandle) -> u32;
        }
        const FILE_TYPE_CHAR: u32 = 2;
        const FILE_TYPE_PIPE: u32 = 3;
        const FILE_ATTRIBUTE_READONLY: u32 = 0x1;
        const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
        const S_IFREG: u32 = 0o100_000;
        // 100-nanosecond intervals from 1601-01-01 to 1970-01-01.
        const EPOCH: u64 = 116_444_736_000_000_000;
        match unsafe { GetFileType(h) } {
            FILE_TYPE_CHAR => {
                return Some(FileStat {
                    mode: super::S_IFCHR | 0o666,
                    nlink: 1,
                    ..FileStat::default()
                });
            }
            FILE_TYPE_PIPE => {
                return Some(FileStat {
                    mode: super::S_IFIFO | 0o666,
                    nlink: 1,
                    ..FileStat::default()
                });
            }
            _ => {}
        }
        let mut info = Info::default();
        if unsafe { GetFileInformationByHandle(h, &mut info) } == 0 {
            return None;
        }
        let time = |[low, high]: [u32; 2]| {
            let t = (u64::from(high) << 32 | u64::from(low)).saturating_sub(EPOCH);
            ((t / 10_000_000) as i64, ((t % 10_000_000) * 100) as i64)
        };
        let kind = if info.attributes & FILE_ATTRIBUTE_DIRECTORY != 0 {
            super::S_IFDIR | 0o755
        } else if info.attributes & FILE_ATTRIBUTE_READONLY != 0 {
            S_IFREG | 0o444
        } else {
            S_IFREG | 0o644
        };
        let size = (u64::from(info.size_high) << 32 | u64::from(info.size_low)) as i64;
        Some(FileStat {
            dev: u64::from(info.volume),
            ino: u64::from(info.index_high) << 32 | u64::from(info.index_low),
            mode: kind,
            nlink: u64::from(info.links),
            size,
            blksize: 4096,
            blocks: (size + 511) / 512,
            atime: time(info.times[1]),
            mtime: time(info.times[2]),
            ctime: time(info.times[2]),
            birthtime: time(info.times[0]),
            ..FileStat::default()
        })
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
                // Some hosts report permission denied for directories.
                // POSIX remove must distinguish them from unwritable files.
                Err(e)
                    if e.kind() == std::io::ErrorKind::PermissionDenied
                        && std::fs::symlink_metadata(name).is_ok_and(|m| m.is_dir()) =>
                {
                    -21
                }
                Err(e) => -errno_of(&e),
            }
        }

        fn mkdir(&mut self, name: &str, mode: u32) -> i64 {
            #[cfg(unix)]
            let result = {
                use std::os::unix::fs::DirBuilderExt;
                std::fs::DirBuilder::new().mode(mode & 0o7777).create(name)
            };
            #[cfg(not(unix))]
            let result = {
                let _ = mode;
                std::fs::create_dir(name)
            };
            result.map_or_else(|e| -errno_of(&e), |()| 0)
        }

        fn rmdir(&mut self, name: &str) -> i64 {
            std::fs::remove_dir(name).map_or_else(|e| -errno_of(&e), |()| 0)
        }

        fn rename(&mut self, from: &str, to: &str) -> i64 {
            std::fs::rename(from, to).map_or_else(|e| -errno_of(&e), |()| 0)
        }

        fn tmpfile(&mut self) -> i64 {
            let mut err = -17;
            for path in self.tmpfile_names() {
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
                    Err(e) => {
                        use std::io::ErrorKind::{AlreadyExists, PermissionDenied};
                        err = -errno_of(&e);
                        // Windows refuses to create a name whose file is still being deleted.
                        if e.kind() != AlreadyExists
                            && !(cfg!(windows) && e.kind() == PermissionDenied)
                        {
                            return err;
                        }
                    }
                }
            }
            err
        }

        fn stat(&mut self, of: StatOf<'_>) -> Result<FileStat, i64> {
            #[cfg(unix)]
            {
                use std::os::fd::AsFd;
                let std_file = |fd: i64| -> std::io::Result<File> {
                    let owned = match fd {
                        0 => std::io::stdin().as_fd().try_clone_to_owned(),
                        1 => std::io::stdout().as_fd().try_clone_to_owned(),
                        _ => std::io::stderr().as_fd().try_clone_to_owned(),
                    };
                    owned.map(File::from)
                };
                let meta = match of {
                    StatOf::Fd(fd @ 0..=2) => std_file(fd).and_then(|f| f.metadata()),
                    StatOf::Fd(fd) => match self.fd_table.get(&fd) {
                        Some(file) => file.metadata(),
                        None => return Err(-super::EBADF),
                    },
                    StatOf::Path(name) => std::fs::metadata(name),
                    StatOf::Link(name) => std::fs::symlink_metadata(name),
                };
                meta.map(|m| file_stat(&m)).map_err(|e| -errno_of(&e))
            }
            #[cfg(windows)]
            {
                use std::os::windows::fs::OpenOptionsExt;
                use std::os::windows::io::AsRawHandle;
                const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
                const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
                let (file, link) = match of {
                    StatOf::Fd(fd @ 0..=2) => {
                        let h = match fd {
                            0 => std::io::stdin().as_raw_handle(),
                            1 => std::io::stdout().as_raw_handle(),
                            _ => std::io::stderr().as_raw_handle(),
                        };
                        return handle_stat(h).ok_or(-5);
                    }
                    StatOf::Fd(fd) => match self.fd_table.get(&fd) {
                        Some(file) => return handle_stat(file.as_raw_handle()).ok_or(-5),
                        None => return Err(-super::EBADF),
                    },
                    StatOf::Path(name) => (name, 0),
                    StatOf::Link(name) => (name, FILE_FLAG_OPEN_REPARSE_POINT),
                };
                let opened = std::fs::OpenOptions::new()
                    .access_mode(0)
                    .share_mode(7)
                    .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | link)
                    .open(file);
                match opened {
                    Ok(f) => handle_stat(f.as_raw_handle()).ok_or(-5),
                    Err(e) => Err(-errno_of(&e)),
                }
            }
            #[cfg(not(any(unix, windows)))]
            {
                let _ = of;
                Err(-super::ENOENT)
            }
        }

        fn current_dir(&mut self) -> Option<String> {
            (std::env::current_dir().ok()).map(|d| d.to_string_lossy().into_owned())
        }

        fn time(&mut self) -> i64 {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
            now.map_or(-1, |d| d.as_secs() as i64)
        }

        fn time_nanos(&mut self) -> i64 {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
            now.map_or(-1_000_000_000, |d| d.as_nanos() as i64)
        }

        fn elapsed_micros(&mut self) -> i64 {
            self.started.elapsed().as_micros() as i64
        }

        fn random(&mut self, out: &mut [u8]) -> bool {
            use std::hash::{BuildHasher, Hasher};
            // The keys of each state are random.
            for word in out.chunks_mut(8) {
                let state = std::collections::hash_map::RandomState::new();
                let bytes = state.build_hasher().finish().to_le_bytes();
                word.copy_from_slice(&bytes[..word.len()]);
            }
            true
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

        fn truncate(&mut self, fd: i64, len: i64) -> i64 {
            match self.fd_table.get_mut(&fd) {
                Some(file) => file
                    .set_len(len as u64)
                    .map_or_else(|e| -errno_of(&e), |()| 0),
                None => -super::EBADF,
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
                    None => return -super::EBADF,
                },
            };
            res.map_or_else(|e| -errno_of(&e), |n| n as i64)
        }

        /// Standard output is line buffered; the other descriptors write through.
        fn flush(&mut self, fd: i64) -> i64 {
            match fd {
                1 => std::io::stdout()
                    .flush()
                    .map_or_else(|e| -errno_of(&e), |()| 0),
                _ => 0,
            }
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

#[cfg(any(feature = "std", test))]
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

    /// Two hosts in one process name their temporary files apart.
    #[test]
    fn fresh_hosts_name_their_temporary_files_apart() {
        let (a, b) = (StdHost::default(), StdHost::default());
        assert_ne!(a.tmpfile_names().next(), b.tmpfile_names().next());
    }

    /// On Windows a temporary file that another open holds when its host closes it stays
    /// pending deletion, and creating its name again is refused: a fresh host makes its
    /// file under another name. The host's handle is not inheritable.
    #[test]
    #[cfg(windows)]
    fn a_name_pending_deletion_is_not_made_again() {
        use std::os::windows::ffi::OsStringExt;
        use std::os::windows::fs::OpenOptionsExt;
        use std::os::windows::io::AsRawHandle;
        type Handle = *mut core::ffi::c_void;
        unsafe extern "system" {
            fn GetHandleInformation(handle: Handle, flags: *mut u32) -> i32;
            fn GetFinalPathNameByHandleW(
                handle: Handle,
                buf: *mut u16,
                len: u32,
                flags: u32,
            ) -> u32;
        }
        const HANDLE_FLAG_INHERIT: u32 = 1;
        let mut a = StdHost::default();
        let fd = a.tmpfile();
        assert!(fd >= 0, "errno {}", -fd);
        let handle = a
            .fd_file(fd)
            .expect("the file of the descriptor")
            .as_raw_handle();
        let (mut flags, mut name) = (0, [0u16; 1024]);
        // SAFETY: the handle is open, and each buffer is as long as the call is told.
        let n = unsafe {
            assert_ne!(GetHandleInformation(handle, &mut flags), 0);
            GetFinalPathNameByHandleW(handle, name.as_mut_ptr(), 1024, 0)
        };
        assert_eq!(flags & HANDLE_FLAG_INHERIT, 0);
        assert!(n > 0 && n < 1024);
        let path = std::ffi::OsString::from_wide(&name[..n as usize]);
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(7)
            .open(&path)
            .expect("a second open of the file");
        assert_eq!(a.close(fd), 0);
        let mut b = StdHost::default();
        let fd = b.tmpfile();
        assert!(fd >= 0, "errno {}", -fd);
        assert_eq!(b.close(fd), 0);
        drop(held);
    }
}
