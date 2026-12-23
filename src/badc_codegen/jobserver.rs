//! GNU make's jobserver ("Sharing Job Slots with GNU make"): a compile holds
//! one implicit job slot, and each thread it lends beyond that takes a token
//! make shares with its other jobs, returned when the thread finishes.

use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

/// Where a lent thread's token comes from.
pub(crate) trait Tokens: Sync {
    fn try_take(&self) -> bool;
    fn give(&self);
}

/// A jobserver named but not usable from here: no thread is lent.
struct Refused;

impl Tokens for Refused {
    fn try_take(&self) -> bool {
        false
    }
    fn give(&self) {}
}

pub(crate) struct Jobserver {
    port: Port,
    held: Mutex<Vec<u8>>,
    /// Set at exit: no token is taken once the held ones went back.
    closed: AtomicBool,
}

impl Tokens for Jobserver {
    fn try_take(&self) -> bool {
        let mut held = self.held.lock().unwrap_or_else(|e| e.into_inner());
        if self.closed.load(Ordering::Acquire) {
            return false;
        }
        self.port.take().map(|b| held.push(b)).is_some()
    }

    fn give(&self) {
        let mut held = self.held.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(b) = held.pop() {
            self.port.put(b);
        }
    }
}

impl Jobserver {
    /// Return every held token. A thread stopped while holding the lock
    /// keeps it taken, so the wait for it is bounded.
    fn release_all(&self) {
        self.closed.store(true, Ordering::Release);
        for _ in 0..1000 {
            if let Ok(mut held) = self.held.try_lock() {
                for b in held.drain(..) {
                    self.port.put(b);
                }
                return;
            }
            std::thread::yield_now();
        }
    }
}

/// The last `--jobserver-auth=` (or make 4.1's `--jobserver-fds=`) option
/// of `MAKEFLAGS`, ahead of the variable overrides after `--`.
pub(crate) fn auth(makeflags: &str) -> Option<&str> {
    (makeflags.split_whitespace())
        .take_while(|w| *w != "--")
        .filter_map(|w| {
            (w.strip_prefix("--jobserver-auth=")).or_else(|| w.strip_prefix("--jobserver-fds="))
        })
        .last()
}

static JOBSERVER: OnceLock<Option<Jobserver>> = OnceLock::new();

/// Bound the threads compiles lend by the jobserver `makeflags` names: no
/// thread when it cannot be used from here, the budget alone when none is
/// named. Tokens held at exit, or at a panic that aborts, go back to make.
pub fn use_jobserver(makeflags: &str) {
    let Some(auth) = auth(makeflags) else {
        return;
    };
    let js = JOBSERVER.get_or_init(|| {
        let js = Port::open(auth).map(|port| Jobserver {
            port,
            held: Mutex::new(Vec::new()),
            closed: AtomicBool::new(false),
        });
        if js.is_some() {
            release_at_exit();
        }
        js
    });
    crate::badc_codegen::threads::set_tokens(match js {
        Some(js) => js,
        None => &Refused,
    });
}

fn release_held() {
    if let Some(Some(js)) = JOBSERVER.get() {
        js.release_all();
    }
}

/// `std::process::exit` calls `exit`, which runs the `atexit` handlers, on
/// POSIX, and `ExitProcess`, which runs the TLS callbacks, on Windows.
fn release_at_exit() {
    #[cfg(unix)]
    {
        extern "C" fn release() {
            release_held();
        }
        unsafe extern "C" {
            fn atexit(f: extern "C" fn()) -> i32;
        }
        unsafe { atexit(release) };
    }
    if cfg!(panic = "abort") {
        let prev = std::panic::take_hook();
        std::panic::set_hook(alloc::boxed::Box::new(move |info| {
            release_held();
            prev(info);
        }));
    }
}

/// PE format, "The TLS Callback Functions".
#[cfg(windows)]
#[used]
#[unsafe(link_section = ".CRT$XLB")]
static ON_EXIT: unsafe extern "system" fn(*mut core::ffi::c_void, u32, *mut core::ffi::c_void) =
    on_exit;

#[cfg(windows)]
unsafe extern "system" fn on_exit(
    _: *mut core::ffi::c_void,
    reason: u32,
    _: *mut core::ffi::c_void,
) {
    const DLL_PROCESS_DETACH: u32 = 0;
    if reason == DLL_PROCESS_DETACH {
        release_held();
    }
}

/// Make's token pipe or fifo. The read end is a description of its own,
/// opened `O_NONBLOCK`, so a read never waits and make's flags stay.
#[cfg(unix)]
struct Port {
    read: std::fs::File,
    write: std::fs::File,
}

#[cfg(target_os = "linux")]
const O_NONBLOCK: Option<i32> = Some(0o4000);
#[cfg(target_vendor = "apple")]
const O_NONBLOCK: Option<i32> = Some(0x4);
#[cfg(all(unix, not(any(target_os = "linux", target_vendor = "apple"))))]
const O_NONBLOCK: Option<i32> = None;

#[cfg(unix)]
impl Port {
    /// `fifo:PATH`, or `R,W` descriptors, which only Linux opens anew; make
    /// closes those for a command it does not count as recursive.
    fn open(auth: &str) -> Option<Port> {
        use std::os::unix::fs::{FileTypeExt, OpenOptionsExt};
        let nonblock = O_NONBLOCK?;
        let (r, w) = match auth.strip_prefix("fifo:") {
            Some(path) => (path.into(), path.into()),
            None if cfg!(target_os = "linux") => {
                let (r, w) = auth.split_once(',')?;
                let (r, w): (u32, u32) = (r.parse().ok()?, w.parse().ok()?);
                (
                    alloc::format!("/proc/self/fd/{r}"),
                    alloc::format!("/proc/self/fd/{w}"),
                )
            }
            None => return None,
        };
        let fifo =
            |p: &alloc::string::String| std::fs::metadata(p).is_ok_and(|m| m.file_type().is_fifo());
        if !fifo(&r) || !fifo(&w) {
            return None;
        }
        let read = (std::fs::OpenOptions::new().read(true))
            .custom_flags(nonblock)
            .open(&r)
            .ok()?;
        let write = std::fs::OpenOptions::new().write(true).open(&w).ok()?;
        Some(Port { read, write })
    }

    fn take(&self) -> Option<u8> {
        use std::io::Read;
        let mut b = [0u8];
        loop {
            match (&self.read).read(&mut b) {
                Ok(1) => return Some(b[0]),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                _ => return None,
            }
        }
    }

    fn put(&self, b: u8) {
        use std::io::Write;
        while let Err(e) = (&self.write).write_all(&[b]) {
            if e.kind() != std::io::ErrorKind::Interrupted {
                return;
            }
        }
    }
}

/// Make for Windows's named semaphore, by its handle, which stays open.
#[cfg(windows)]
struct Port(usize);

#[cfg(windows)]
unsafe extern "system" {
    fn OpenSemaphoreW(access: u32, inherit: i32, name: *const u16) -> *mut core::ffi::c_void;
    fn WaitForSingleObject(handle: *mut core::ffi::c_void, milliseconds: u32) -> u32;
    fn ReleaseSemaphore(handle: *mut core::ffi::c_void, count: i32, previous: *mut i32) -> i32;
}

#[cfg(windows)]
impl Port {
    fn open(auth: &str) -> Option<Port> {
        const SYNCHRONIZE: u32 = 0x0010_0000;
        const SEMAPHORE_MODIFY_STATE: u32 = 0x2;
        let name: Vec<u16> = auth.encode_utf16().chain([0]).collect();
        let h = unsafe { OpenSemaphoreW(SYNCHRONIZE | SEMAPHORE_MODIFY_STATE, 0, name.as_ptr()) };
        (!h.is_null()).then_some(Port(h as usize))
    }

    fn take(&self) -> Option<u8> {
        const WAIT_OBJECT_0: u32 = 0;
        (unsafe { WaitForSingleObject(self.0 as *mut _, 0) } == WAIT_OBJECT_0).then_some(0)
    }

    fn put(&self, _: u8) {
        unsafe { ReleaseSemaphore(self.0 as *mut _, 1, core::ptr::null_mut()) };
    }
}

#[cfg(not(any(unix, windows)))]
struct Port;

#[cfg(not(any(unix, windows)))]
impl Port {
    fn open(_: &str) -> Option<Port> {
        None
    }
    fn take(&self) -> Option<u8> {
        None
    }
    fn put(&self, _: u8) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_jobserver_option_before_the_overrides_names_it() {
        assert_eq!(auth("kj --jobserver-auth=3,4"), Some("3,4"));
        assert_eq!(auth(" -j8 --jobserver-fds=5,6 -l4"), Some("5,6"));
        let both =
            "--jobserver-auth=3,4 --jobserver-auth=fifo:/tmp/GMfifo9 -- X=--jobserver-auth=7,8";
        assert_eq!(auth(both), Some("fifo:/tmp/GMfifo9"));
        assert_eq!(
            auth("-j4 --jobserver-auth=gmake_semaphore_12"),
            Some("gmake_semaphore_12")
        );
        assert_eq!((auth("k -j"), auth("")), (None, None));
    }

    /// `k` of `port`'s tokens and no more are taken; given back, and at
    /// exit, each goes back to make as it was read.
    fn takes_and_returns(port: Port, k: usize, make_holds: impl Fn() -> usize) {
        let js = Jobserver {
            port,
            held: Mutex::new(Vec::new()),
            closed: AtomicBool::new(false),
        };
        assert_eq!((0..k + 3).filter(|_| js.try_take()).count(), k);
        assert_eq!(make_holds(), 0);
        js.give();
        assert_eq!(make_holds(), 1);
        assert_eq!((0..k).filter(|_| js.try_take()).count(), 1);
        js.release_all();
        assert_eq!(make_holds(), k);
        assert!(!js.try_take());
    }

    #[cfg(unix)]
    unsafe extern "C" {
        fn mkfifo(path: *const core::ffi::c_char, mode: u32) -> i32;
        #[cfg(target_os = "linux")]
        fn pipe(fds: *mut i32) -> i32;
    }

    /// The tokens waiting in the pipe or fifo at `path`, read through a
    /// description of their own and written back.
    #[cfg(unix)]
    fn waiting(path: &str) -> usize {
        use std::io::{Read, Write};
        use std::os::unix::fs::OpenOptionsExt;
        let mut r = (std::fs::OpenOptions::new().read(true))
            .custom_flags(O_NONBLOCK.unwrap())
            .open(path)
            .unwrap();
        let mut b = [0u8; 64];
        let n = r.read(&mut b).unwrap_or(0);
        assert!(b[..n].iter().all(|&t| t == b'+'));
        let mut w = std::fs::OpenOptions::new().write(true).open(path).unwrap();
        w.write_all(&b[..n]).unwrap();
        n
    }

    #[cfg(unix)]
    #[test]
    fn a_fifo_jobserver_lends_its_tokens_and_gets_them_back() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(std::format!("badc-js-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("fifo");
        let path = path.to_str().unwrap();
        let c = std::ffi::CString::new(path).unwrap();
        // SAFETY: `c` is a NUL-terminated path.
        assert_eq!(unsafe { mkfifo(c.as_ptr(), 0o600) }, 0);
        // Make holds the fifo open for reading and writing.
        let make = (std::fs::OpenOptions::new().read(true).write(true))
            .open(path)
            .unwrap();
        (&make).write_all(b"+++").unwrap();
        let port = Port::open(&std::format!("fifo:{path}")).unwrap();
        takes_and_returns(port, 3, || waiting(path));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn inherited_descriptors_lend_their_tokens_and_get_them_back() {
        use std::io::Write;
        use std::os::fd::FromRawFd;
        let mut fds = [0i32; 2];
        // SAFETY: `fds` has room for the two descriptors.
        assert_eq!(unsafe { pipe(fds.as_mut_ptr()) }, 0);
        // SAFETY: `pipe` opened both; each is owned once.
        let (r, w) = unsafe {
            (
                std::fs::File::from_raw_fd(fds[0]),
                std::fs::File::from_raw_fd(fds[1]),
            )
        };
        (&w).write_all(b"++").unwrap();
        let port = Port::open(&std::format!("{},{}", fds[0], fds[1])).unwrap();
        takes_and_returns(port, 2, || {
            waiting(&std::format!("/proc/self/fd/{}", fds[0]))
        });
        drop((r, w));
    }

    #[cfg(windows)]
    #[test]
    fn a_semaphore_jobserver_lends_its_tokens_and_gets_them_back() {
        unsafe extern "system" {
            fn CreateSemaphoreW(
                attrs: *mut core::ffi::c_void,
                initial: i32,
                max: i32,
                name: *const u16,
            ) -> *mut core::ffi::c_void;
            fn CloseHandle(handle: *mut core::ffi::c_void) -> i32;
        }
        let name = std::format!("badc_js_{}", std::process::id());
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // SAFETY: `wide` is NUL-terminated UTF-16.
        let h = unsafe { CreateSemaphoreW(core::ptr::null_mut(), 2, 8, wide.as_ptr()) };
        assert!(!h.is_null());
        let make = Port(h as usize);
        let waiting = || {
            let n = core::iter::from_fn(|| make.take()).count();
            (0..n).for_each(|_| make.put(0));
            n
        };
        takes_and_returns(Port::open(&name).unwrap(), 2, waiting);
        // SAFETY: `h` came from `CreateSemaphoreW`.
        unsafe { CloseHandle(h) };
    }
}
