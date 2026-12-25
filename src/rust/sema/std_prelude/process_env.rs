#[cfg(not(badc_next))]
pub mod env {
    use crate::ffi::{CStr, CString, OsString};
    use crate::io::{Error, ErrorKind, Result as IoResult};
    use crate::option::Option;
    use crate::path::PathBuf;
    use crate::result::Result;
    use crate::string::String;

    #[unsafe(no_mangle)]
    pub static mut __badc_rs_argc: i32 = 0;
    #[unsafe(no_mangle)]
    pub static mut __badc_rs_argv: *const *const u8 = 0 as *const *const u8;

    #[cfg(not(windows))]
    unsafe extern "C" {
        fn getenv(name: *const crate::ffi::c_char) -> *const crate::ffi::c_char;
        fn setenv(name: *const crate::ffi::c_char, value: *const crate::ffi::c_char, overwrite: i32) -> i32;
        fn unsetenv(name: *const crate::ffi::c_char) -> i32;
        fn getcwd(buf: *mut crate::ffi::c_char, size: usize) -> *mut crate::ffi::c_char;
        fn chdir(path: *const crate::ffi::c_char) -> i32;
    }
    #[cfg(windows)]
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetEnvironmentVariableA(
            lpName: *const crate::ffi::c_char,
            lpBuffer: *mut crate::ffi::c_char,
            nSize: u32,
        ) -> u32;
        fn SetEnvironmentVariableA(
            lpName: *const crate::ffi::c_char,
            lpValue: *const crate::ffi::c_char,
        ) -> i32;
        fn GetCurrentDirectoryA(nBufferLength: u32, lpBuffer: *mut crate::ffi::c_char) -> u32;
        fn SetCurrentDirectoryA(lpPathName: *const crate::ffi::c_char) -> i32;
        fn GetModuleFileNameA(
            hModule: *mut u8,
            lpFilename: *mut crate::ffi::c_char,
            nSize: u32,
        ) -> u32;
        fn GetTempPathA(nBufferLength: u32, lpBuffer: *mut crate::ffi::c_char) -> u32;
        fn GetLastError() -> u32;
        fn GetEnvironmentStringsA() -> *mut crate::ffi::c_char;
        fn FreeEnvironmentStringsA(penv: *mut crate::ffi::c_char) -> i32;
    }

    #[derive(Clone, PartialEq, Eq, Debug)]
    pub enum VarError {
        NotPresent,
        NotUnicode(OsString),
    }
    impl crate::fmt::Display for VarError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            match self {
                VarError::NotPresent => crate::fmt::Write::write_str(f, "environment variable not found"),
                VarError::NotUnicode(_) => crate::fmt::Write::write_str(f, "environment variable was not valid unicode"),
            }
        }
    }
    impl crate::error::Error for VarError {}

    pub fn var<K: crate::convert::AsRef<crate::ffi::OsStr>>(key: K) -> Result<String, VarError> {
        let ks = <K as crate::convert::AsRef<crate::ffi::OsStr>>::as_ref(&key)
            .to_str()
            .unwrap_or("");
        let c = match CString::new(ks.as_bytes()) {
            Result::Ok(c) => c,
            Result::Err(_) => return Result::Err(VarError::NotPresent),
        };
        #[cfg(windows)]
        {
            let mut buf = crate::vec::Vec::<u8>::with_capacity(256);
            let mut cap: usize = 256;
            loop {
                buf.clear();
                let mut i: usize = 0;
                while i < cap {
                    buf.push(0);
                    i += 1;
                }
                let n = unsafe {
                    GetEnvironmentVariableA(
                        c.as_ptr(),
                        buf.as_mut_ptr() as *mut crate::ffi::c_char,
                        cap as u32,
                    )
                } as usize;
                if n == 0 {
                    if unsafe { GetLastError() } == 203 {
                        return Result::Err(VarError::NotPresent);
                    }
                    return Result::Ok(String::new());
                }
                if n < cap {
                    buf.truncate(n);
                    return match String::from_utf8(buf) {
                        Result::Ok(s) => Result::Ok(s),
                        Result::Err(_) => Result::Err(VarError::NotUnicode(OsString::new())),
                    };
                }
                cap = n + 1;
            }
        }
        #[cfg(not(windows))]
        {
            let p = unsafe { getenv(c.as_ptr()) };
            if (p as usize) == 0 {
                return Result::Err(VarError::NotPresent);
            }
            let cs = unsafe { CStr::from_ptr(p) };
            match cs.to_str() {
                Result::Ok(s) => Result::Ok(String::from(s)),
                Result::Err(_) => Result::Err(VarError::NotUnicode(OsString::new())),
            }
        }
    }

    pub fn var_os<K: crate::convert::AsRef<crate::ffi::OsStr>>(key: K) -> Option<OsString> {
        match var(key) {
            Result::Ok(s) => Option::Some(OsString::from(s.as_str())),
            Result::Err(_) => Option::None,
        }
    }

    pub fn home_dir() -> Option<PathBuf> {
        #[cfg(windows)]
        let key = "USERPROFILE";
        #[cfg(not(windows))]
        let key = "HOME";
        match var_os(key) {
            Option::Some(h) => Option::Some(PathBuf::from(h)),
            Option::None => Option::None,
        }
    }

    pub fn set_var<
        K: crate::convert::AsRef<crate::ffi::OsStr>,
        V: crate::convert::AsRef<crate::ffi::OsStr>,
    >(
        key: K,
        value: V,
    ) {
        let ks = <K as crate::convert::AsRef<crate::ffi::OsStr>>::as_ref(&key)
            .to_str()
            .unwrap_or("");
        let vs = <V as crate::convert::AsRef<crate::ffi::OsStr>>::as_ref(&value)
            .to_str()
            .unwrap_or("");
        if let Result::Ok(k) = CString::new(ks.as_bytes())
            && let Result::Ok(v) = CString::new(vs.as_bytes())
        {
            #[cfg(windows)]
            unsafe { let _ = SetEnvironmentVariableA(k.as_ptr(), v.as_ptr()); }
            #[cfg(not(windows))]
            unsafe { let _ = setenv(k.as_ptr(), v.as_ptr(), 1); }
        }
    }

    pub fn remove_var<K: crate::convert::AsRef<crate::ffi::OsStr>>(key: K) {
        let ks = <K as crate::convert::AsRef<crate::ffi::OsStr>>::as_ref(&key)
            .to_str()
            .unwrap_or("");
        if let Result::Ok(k) = CString::new(ks.as_bytes()) {
            #[cfg(windows)]
            unsafe { let _ = SetEnvironmentVariableA(k.as_ptr(), 0 as *const crate::ffi::c_char); }
            #[cfg(not(windows))]
            unsafe { let _ = unsetenv(k.as_ptr()); }
        }
    }

    pub fn current_dir() -> IoResult<PathBuf> {
        #[cfg(windows)]
        {
            let mut buf = [0u8; 4096];
            let n = unsafe {
                GetCurrentDirectoryA(4096, buf.as_mut_ptr() as *mut crate::ffi::c_char)
            } as usize;
            if n == 0 || n >= 4096 {
                return Result::Err(Error::last_os_error());
            }
            let s = String::from_utf8_lossy(&buf[..n]).into_owned();
            return Result::Ok(PathBuf::from(s));
        }
        #[cfg(not(windows))]
        {
            let mut buf = [0u8; 1024];
            let p = unsafe { getcwd(buf.as_mut_ptr() as *mut crate::ffi::c_char, 1024) };
            if (p as usize) == 0 {
                return Result::Err(Error::from(ErrorKind::Other));
            }
            let cs = unsafe { CStr::from_ptr(p as *const crate::ffi::c_char) };
            match cs.to_str() {
                Result::Ok(s) => Result::Ok(PathBuf::from(s)),
                Result::Err(_) => Result::Err(Error::from(ErrorKind::InvalidData)),
            }
        }
    }

    pub fn set_current_dir<P: crate::convert::AsRef<crate::path::Path>>(path: P) -> IoResult<()> {
        let cs = match CString::new(path.as_ref().as_os_str().as_encoded_bytes()) {
            Result::Ok(c) => c,
            Result::Err(_) => return Result::Err(Error::from(ErrorKind::InvalidInput)),
        };
        #[cfg(windows)]
        {
            if unsafe { SetCurrentDirectoryA(cs.as_ptr()) } != 0 {
                Result::Ok(())
            } else {
                Result::Err(Error::last_os_error())
            }
        }
        #[cfg(not(windows))]
        {
            if unsafe { chdir(cs.as_ptr()) } == 0 {
                Result::Ok(())
            } else {
                Result::Err(Error::last_os_error())
            }
        }
    }

    pub fn temp_dir() -> PathBuf {
        #[cfg(windows)]
        {
            let mut buf = [0u8; 1024];
            let n = unsafe { GetTempPathA(1024, buf.as_mut_ptr() as *mut crate::ffi::c_char) } as usize;
            if n > 0 && n < 1024 {
                return PathBuf::from(String::from_utf8_lossy(&buf[..n]).into_owned());
            }
            return PathBuf::from("C:\\Windows\\Temp");
        }
        #[cfg(not(windows))]
        {
            match var("TMPDIR") {
                Result::Ok(s) => PathBuf::from(s.as_str()),
                Result::Err(_) => PathBuf::from("/tmp"),
            }
        }
    }

    pub fn current_exe() -> IoResult<PathBuf> {
        #[cfg(windows)]
        {
            let mut buf = [0u8; 4096];
            let n = unsafe {
                GetModuleFileNameA(0 as *mut u8, buf.as_mut_ptr() as *mut crate::ffi::c_char, 4096)
            } as usize;
            if n == 0 || n >= 4096 {
                return Result::Err(Error::last_os_error());
            }
            return Result::Ok(PathBuf::from(String::from_utf8_lossy(&buf[..n]).into_owned()));
        }
        #[cfg(not(windows))]
        {
            match args().next() {
                Option::Some(s) => Result::Ok(PathBuf::from(s.as_str())),
                Option::None => Result::Err(Error::from(ErrorKind::NotFound)),
            }
        }
    }

    pub struct Args {
        idx: usize,
        len: usize,
        argv: *const *const u8,
    }
    impl Args {
        pub fn len(&self) -> usize {
            if self.idx >= self.len { 0 } else { self.len - self.idx }
        }
    }
    impl crate::iter::ExactSizeIterator for Args {
        fn len(&self) -> usize {
            if self.idx >= self.len { 0 } else { self.len - self.idx }
        }
    }
    impl crate::iter::Iterator for Args {
        type Item = String;
        fn next(&mut self) -> Option<String> {
            if self.idx >= self.len || (self.argv as usize) == 0 {
                return Option::None;
            }
            let i = self.idx;
            self.idx += 1;
            let ptr = unsafe { *self.argv.add(i) as *const crate::ffi::c_char };
            if (ptr as usize) == 0 {
                return Option::None;
            }
            let cs = unsafe { CStr::from_ptr(ptr) };
            match cs.to_str() {
                Result::Ok(s) => Option::Some(String::from(s)),
                Result::Err(_) => Option::Some(String::new()),
            }
        }
    }

    pub fn args() -> Args {
        let (len, argv) = unsafe {
            let c = if __badc_rs_argc > 0 { __badc_rs_argc as usize } else { 0 };
            (c, __badc_rs_argv)
        };
        Args { idx: 0, len, argv }
    }

    pub struct ArgsOs {
        inner: Args,
    }
    impl ArgsOs {
        pub fn len(&self) -> usize { self.inner.len() }
    }
    impl crate::iter::ExactSizeIterator for ArgsOs {
        fn len(&self) -> usize { self.inner.len() }
    }
    impl crate::iter::Iterator for ArgsOs {
        type Item = OsString;
        fn next(&mut self) -> Option<OsString> {
            match self.inner.next() {
                Option::Some(s) => Option::Some(OsString { inner: s }),
                Option::None => Option::None,
            }
        }
    }
    pub fn args_os() -> ArgsOs {
        ArgsOs { inner: args() }
    }

    pub struct Vars {
        done: bool,
    }
    impl crate::iter::Iterator for Vars {
        type Item = (String, String);
        fn next(&mut self) -> Option<(String, String)> {
            self.done = true;
            Option::None
        }
    }
    pub fn vars() -> Vars {
        Vars { done: false }
    }

    pub struct VarsOs {
        done: bool,
    }
    impl crate::iter::Iterator for VarsOs {
        type Item = (crate::ffi::OsString, crate::ffi::OsString);
        fn next(&mut self) -> Option<(crate::ffi::OsString, crate::ffi::OsString)> {
            self.done = true;
            Option::None
        }
    }
    pub fn vars_os() -> VarsOs {
        VarsOs { done: false }
    }

    pub struct SplitPaths {
        items: crate::vec::Vec<PathBuf>,
        idx: usize,
    }
    impl crate::iter::Iterator for SplitPaths {
        type Item = PathBuf;
        fn next(&mut self) -> Option<PathBuf> {
            if self.idx < self.items.len() {
                let p = self.items[self.idx].clone();
                self.idx += 1;
                Option::Some(p)
            } else {
                Option::None
            }
        }
    }
    pub fn split_paths<T: crate::convert::AsRef<crate::ffi::OsStr>>(unparsed: &T) -> SplitPaths {
        let s = <T as crate::convert::AsRef<crate::ffi::OsStr>>::as_ref(unparsed).to_str().unwrap_or("");
        let mut items: crate::vec::Vec<PathBuf> = crate::vec::Vec::new();
        #[cfg(windows)]
        let sep = ';';
        #[cfg(not(windows))]
        let sep = ':';
        if !s.is_empty() {
            let mut it = s.split(sep);
            while let Option::Some(part) = it.next() {
                items.push(PathBuf::from(part));
            }
        }
        SplitPaths { items, idx: 0 }
    }

    #[derive(Debug, Clone)]
    pub struct JoinPathsError {
        _priv: (),
    }
    impl crate::fmt::Display for JoinPathsError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("failed to join paths")
        }
    }
    impl crate::error::Error for JoinPathsError {}

    pub fn join_paths<I, T>(paths: I) -> crate::result::Result<crate::ffi::OsString, JoinPathsError>
    where
        I: crate::iter::IntoIterator<Item = T>,
        T: crate::convert::AsRef<crate::ffi::OsStr>,
    {
        #[cfg(windows)]
        let sep = ";";
        #[cfg(not(windows))]
        let sep = ":";
        let mut out = crate::string::String::new();
        let mut first = true;
        for p in paths {
            if !first {
                out.push_str(sep);
            }
            first = false;
            out.push_str(p.as_ref().to_str().unwrap_or(""));
        }
        crate::result::Result::Ok(crate::ffi::OsString::from(out))
    }

    pub mod consts {
        #[cfg(target_os = "macos")]
        pub const OS: &str = "macos";
        #[cfg(target_os = "linux")]
        pub const OS: &str = "linux";
        #[cfg(target_os = "windows")]
        pub const OS: &str = "windows";

        #[cfg(target_arch = "aarch64")]
        pub const ARCH: &str = "aarch64";
        #[cfg(target_arch = "x86_64")]
        pub const ARCH: &str = "x86_64";

        #[cfg(unix)]
        pub const FAMILY: &str = "unix";
        #[cfg(windows)]
        pub const FAMILY: &str = "windows";

        #[cfg(windows)]
        pub const DLL_PREFIX: &str = "";
        #[cfg(not(windows))]
        pub const DLL_PREFIX: &str = "lib";
        #[cfg(target_os = "macos")]
        pub const DLL_SUFFIX: &str = ".dylib";
        #[cfg(target_os = "linux")]
        pub const DLL_SUFFIX: &str = ".so";
        #[cfg(target_os = "windows")]
        pub const DLL_SUFFIX: &str = ".dll";
        #[cfg(target_os = "macos")]
        pub const DLL_EXTENSION: &str = "dylib";
        #[cfg(target_os = "linux")]
        pub const DLL_EXTENSION: &str = "so";
        #[cfg(target_os = "windows")]
        pub const DLL_EXTENSION: &str = "dll";
        #[cfg(windows)]
        pub const EXE_SUFFIX: &str = ".exe";
        #[cfg(not(windows))]
        pub const EXE_SUFFIX: &str = "";
        #[cfg(windows)]
        pub const EXE_EXTENSION: &str = "exe";
        #[cfg(not(windows))]
        pub const EXE_EXTENSION: &str = "";
    }
}

#[cfg(not(badc_next))]
pub mod process {
    use crate::convert::AsRef;
    use crate::ffi::CString;
    use crate::io::{Error, ErrorKind, Result as IoResult};
    use crate::option::Option;
    use crate::result::Result;
    use crate::string::String;
    use crate::vec::Vec;

    unsafe extern "C" {
        #[link_name = "exit"]
        fn c_exit(status: i32) -> !;
        #[link_name = "abort"]
        fn c_abort() -> !;
    }
    #[cfg(not(windows))]
    unsafe extern "C" {
        fn _exit(status: i32) -> !;
        fn getpid() -> i32;
        fn fork() -> i32;
        fn execvp(file: *const crate::ffi::c_char, argv: *const *const crate::ffi::c_char) -> i32;
        fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
        fn kill(pid: i32, sig: i32) -> i32;
        fn pipe(fds: *mut i32) -> i32;
        fn dup2(oldfd: i32, newfd: i32) -> i32;
        fn read(fd: i32, buf: *mut u8, count: usize) -> isize;
        #[link_name = "write"]
        fn c_write(fd: i32, buf: *const u8, count: usize) -> isize;
        fn open(path: *const crate::ffi::c_char, oflag: i32, ...) -> i32;
        fn close(fd: i32) -> i32;
        fn setenv(name: *const crate::ffi::c_char, value: *const crate::ffi::c_char, overwrite: i32) -> i32;
        fn unsetenv(name: *const crate::ffi::c_char) -> i32;
        fn chdir(path: *const crate::ffi::c_char) -> i32;
        fn signal(signum: i32, handler: usize) -> usize;
    }
    /// Programs do not expect the way in which `rt::lang_start` sets up this signal.
    #[cfg(not(windows))]
    unsafe fn default_sigpipe() {
        #[cfg(badc_next)]
        unsafe {
            signal(13, 0);
        }
    }
    #[cfg(windows)]
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcessId() -> u32;
        fn TerminateProcess(hProcess: *mut u8, uExitCode: u32) -> i32;
        fn WaitForSingleObject(hHandle: *mut u8, dwMilliseconds: u32) -> u32;
        fn GetExitCodeProcess(hProcess: *mut u8, lpExitCode: *mut u32) -> i32;
        fn CloseHandle(hObject: *mut u8) -> i32;
        fn CreatePipe(
            hReadPipe: *mut *mut u8,
            hWritePipe: *mut *mut u8,
            lpPipeAttributes: *mut u8,
            nSize: u32,
        ) -> i32;
        fn SetHandleInformation(hObject: *mut u8, dwMask: u32, dwFlags: u32) -> i32;
        fn GetStdHandle(nStdHandle: u32) -> *mut u8;
        fn ReadFile(
            hFile: *mut u8,
            lpBuffer: *mut u8,
            nNumberOfBytesToRead: u32,
            lpNumberOfBytesRead: *mut u32,
            lpOverlapped: *mut u8,
        ) -> i32;
        fn WriteFile(
            hFile: *mut u8,
            lpBuffer: *const u8,
            nNumberOfBytesToWrite: u32,
            lpNumberOfBytesWritten: *mut u32,
            lpOverlapped: *mut u8,
        ) -> i32;
        fn CreateFileA(
            lpFileName: *const crate::ffi::c_char,
            dwDesiredAccess: u32,
            dwShareMode: u32,
            lpSecurityAttributes: *mut u8,
            dwCreationDisposition: u32,
            dwFlagsAndAttributes: u32,
            hTemplateFile: *mut u8,
        ) -> *mut u8;
        fn CreateProcessA(
            lpApplicationName: *const crate::ffi::c_char,
            lpCommandLine: *mut crate::ffi::c_char,
            lpProcessAttributes: *mut u8,
            lpThreadAttributes: *mut u8,
            bInheritHandles: i32,
            dwCreationFlags: u32,
            lpEnvironment: *mut u8,
            lpCurrentDirectory: *const crate::ffi::c_char,
            lpStartupInfo: *mut u8,
            lpProcessInformation: *mut u8,
        ) -> i32;
        fn GetLastError() -> u32;
        fn GetEnvironmentStringsA() -> *mut crate::ffi::c_char;
        fn FreeEnvironmentStringsA(penv: *mut crate::ffi::c_char) -> i32;
    }

    pub fn exit(code: i32) -> ! {
        #[cfg(badc_next)]
        crate::thread::__at_exit::run();
        unsafe { c_exit(code) }
    }
    pub fn abort() -> ! {
        unsafe { c_abort() }
    }
    pub fn id() -> u32 {
        #[cfg(windows)]
        { unsafe { GetCurrentProcessId() } }
        #[cfg(not(windows))]
        { unsafe { getpid() as u32 } }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct ExitCode(pub(crate) u8);
    impl ExitCode {
        pub const SUCCESS: ExitCode = ExitCode(0);
        pub const FAILURE: ExitCode = ExitCode(1);
        #[unstable(feature = "exitcode_exit_method")]
        pub fn exit_process(self) -> ! { exit(self.0 as i32) }
    }
    impl crate::convert::From<u8> for ExitCode {
        fn from(code: u8) -> ExitCode {
            ExitCode(code)
        }
    }
    /// The types `main` may return.
    pub trait Termination {
        fn report(self) -> ExitCode;
    }
    impl Termination for () {
        fn report(self) -> ExitCode { ExitCode::SUCCESS }
    }
    impl Termination for ! {
        fn report(self) -> ExitCode { self }
    }
    impl Termination for ExitCode {
        fn report(self) -> ExitCode { self }
    }
    impl<T: Termination, E: crate::fmt::Debug> Termination for Result<T, E> {
        fn report(self) -> ExitCode {
            match self {
                Ok(value) => value.report(),
                Err(error) => {
                    eprintln!("Error: {error:?}");
                    ExitCode::FAILURE
                }
            }
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
    pub struct ExitStatus {
        raw: i32,
    }
    impl ExitStatus {
        pub fn __from_raw(raw: i32) -> ExitStatus { ExitStatus { raw } }
        pub fn __raw(&self) -> i32 { self.raw }
        pub fn success(&self) -> bool { self.raw == 0 }
        pub fn code(&self) -> Option<i32> {
            #[cfg(windows)]
            { Option::Some(self.raw) }
            #[cfg(not(windows))]
            {
                if (self.raw & 0x7f) == 0 {
                    Option::Some((self.raw >> 8) & 0xff)
                } else {
                    Option::None
                }
            }
        }
    }
    impl crate::fmt::Display for ExitStatus {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            match self.code() {
                Option::Some(c) => write!(f, "exit status: {}", c),
                Option::None => write!(f, "signal: {}", self.raw & 0x7f),
            }
        }
    }

    #[derive(Clone, Debug)]
    pub struct Output {
        pub status: ExitStatus,
        pub stdout: Vec<u8>,
        pub stderr: Vec<u8>,
    }

    pub struct Stdio {
        mode: u8,
        fd: i32,
        #[cfg(windows)]
        handle: *mut u8,
    }
    impl Stdio {
        pub fn inherit() -> Stdio {
            Stdio {
                mode: 0,
                fd: -1,
                #[cfg(windows)]
                handle: 0 as *mut u8,
            }
        }
        pub fn piped() -> Stdio {
            Stdio {
                mode: 1,
                fd: -1,
                #[cfg(windows)]
                handle: 0 as *mut u8,
            }
        }
        pub fn null() -> Stdio {
            Stdio {
                mode: 2,
                fd: -1,
                #[cfg(windows)]
                handle: 0 as *mut u8,
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    impl crate::convert::From<crate::io::PipeReader> for Stdio {
        fn from(r: crate::io::PipeReader) -> Stdio {
            Stdio { mode: 3, fd: crate::os::fd::IntoRawFd::into_raw_fd(r) }
        }
    }
    #[cfg(not(target_os = "windows"))]
    impl crate::convert::From<crate::io::PipeWriter> for Stdio {
        fn from(w: crate::io::PipeWriter) -> Stdio {
            Stdio { mode: 3, fd: crate::os::fd::IntoRawFd::into_raw_fd(w) }
        }
    }
    #[cfg(not(target_os = "windows"))]
    impl crate::convert::From<crate::fs::File> for Stdio {
        fn from(f: crate::fs::File) -> Stdio {
            Stdio { mode: 3, fd: crate::os::fd::IntoRawFd::into_raw_fd(f) }
        }
    }
    #[cfg(not(target_os = "windows"))]
    impl crate::convert::From<crate::os::fd::OwnedFd> for Stdio {
        fn from(fd: crate::os::fd::OwnedFd) -> Stdio {
            Stdio { mode: 3, fd: crate::os::fd::IntoRawFd::into_raw_fd(fd) }
        }
    }
    #[cfg(not(target_os = "windows"))]
    impl crate::convert::From<crate::io::Stdin> for Stdio {
        fn from(_: crate::io::Stdin) -> Stdio {
            unsafe extern "C" { fn dup(fd: i32) -> i32; }
            unsafe {
                let d = dup(0);
                if d >= 0 { Stdio { mode: 3, fd: d } } else { Stdio::inherit() }
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    impl crate::convert::From<crate::io::Stdout> for Stdio {
        fn from(_: crate::io::Stdout) -> Stdio {
            unsafe extern "C" { fn dup(fd: i32) -> i32; }
            unsafe {
                let d = dup(1);
                if d >= 0 { Stdio { mode: 3, fd: d } } else { Stdio::inherit() }
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    impl crate::convert::From<crate::io::Stderr> for Stdio {
        fn from(_: crate::io::Stderr) -> Stdio {
            unsafe extern "C" { fn dup(fd: i32) -> i32; }
            unsafe {
                let d = dup(2);
                if d >= 0 { Stdio { mode: 3, fd: d } } else { Stdio::inherit() }
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    impl crate::os::fd::FromRawFd for Stdio {
        unsafe fn from_raw_fd(fd: crate::os::fd::RawFd) -> Stdio {
            Stdio { mode: 3, fd }
        }
    }
    #[cfg(target_os = "windows")]
    impl crate::convert::From<crate::io::Stdin> for Stdio {
        fn from(_: crate::io::Stdin) -> Stdio { Stdio::inherit() }
    }
    #[cfg(target_os = "windows")]
    impl crate::convert::From<crate::io::Stdout> for Stdio {
        fn from(_: crate::io::Stdout) -> Stdio { Stdio::inherit() }
    }
    #[cfg(target_os = "windows")]
    impl crate::convert::From<crate::io::Stderr> for Stdio {
        fn from(_: crate::io::Stderr) -> Stdio { Stdio::inherit() }
    }
    #[cfg(target_os = "windows")]
    impl crate::convert::From<crate::io::PipeReader> for Stdio {
        fn from(r: crate::io::PipeReader) -> Stdio {
            Stdio { mode: 3, fd: -1, handle: crate::os::windows::io::IntoRawHandle::into_raw_handle(r) as *mut u8 }
        }
    }
    #[cfg(target_os = "windows")]
    impl crate::convert::From<crate::io::PipeWriter> for Stdio {
        fn from(w: crate::io::PipeWriter) -> Stdio {
            Stdio { mode: 3, fd: -1, handle: crate::os::windows::io::IntoRawHandle::into_raw_handle(w) as *mut u8 }
        }
    }
    #[cfg(target_os = "windows")]
    impl crate::convert::From<crate::fs::File> for Stdio {
        fn from(f: crate::fs::File) -> Stdio {
            Stdio { mode: 3, fd: -1, handle: crate::os::windows::io::IntoRawHandle::into_raw_handle(f) as *mut u8 }
        }
    }
    #[cfg(target_os = "windows")]
    impl crate::convert::From<crate::os::windows::io::OwnedHandle> for Stdio {
        fn from(h: crate::os::windows::io::OwnedHandle) -> Stdio {
            Stdio { mode: 3, fd: -1, handle: crate::os::windows::io::IntoRawHandle::into_raw_handle(h) as *mut u8 }
        }
    }
    impl crate::convert::From<ChildStdin> for Stdio {
        fn from(mut c: ChildStdin) -> Stdio {
            #[cfg(windows)]
            { let h = c.handle; c.handle = 0 as *mut u8; Stdio { mode: 3, fd: -1, handle: h } }
            #[cfg(not(windows))]
            { let fd = c.fd; c.fd = -1; Stdio { mode: 3, fd } }
        }
    }
    impl crate::convert::From<ChildStdout> for Stdio {
        fn from(mut c: ChildStdout) -> Stdio {
            #[cfg(windows)]
            { let h = c.handle; c.handle = 0 as *mut u8; Stdio { mode: 3, fd: -1, handle: h } }
            #[cfg(not(windows))]
            { let fd = c.fd; c.fd = -1; Stdio { mode: 3, fd } }
        }
    }
    impl crate::convert::From<ChildStderr> for Stdio {
        fn from(mut c: ChildStderr) -> Stdio {
            #[cfg(windows)]
            { let h = c.handle; c.handle = 0 as *mut u8; Stdio { mode: 3, fd: -1, handle: h } }
            #[cfg(not(windows))]
            { let fd = c.fd; c.fd = -1; Stdio { mode: 3, fd } }
        }
    }

    macro_rules! opaque_debug {
        ($($name:ident)*) => {$(
            impl crate::fmt::Debug for $name {
                fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
                    f.debug_struct(stringify!($name)).finish_non_exhaustive()
                }
            }
        )*};
    }
    opaque_debug!(ChildStdin ChildStdout ChildStderr Stdio);

    pub struct ChildStdin {
        fd: i32,
        #[cfg(windows)]
        handle: *mut u8,
    }
    impl crate::io::Write for ChildStdin {
        fn write(&mut self, buf: &[u8]) -> IoResult<usize> {
            #[cfg(windows)]
            {
                if (self.handle as usize) == 0 || (self.handle as isize) == -1 { return Result::Ok(buf.len()); }
                let to_write = if buf.len() > 0x7FFF_FFFFusize { 0x7FFF_FFFFu32 } else { buf.len() as u32 };
                let mut written: u32 = 0;
                if unsafe { WriteFile(self.handle, buf.as_ptr(), to_write, &mut written as *mut u32, 0 as *mut u8) } == 0 {
                    return Result::Err(Error::last_os_error());
                }
                return Result::Ok(written as usize);
            }
            #[cfg(not(windows))]
            {
                if self.fd < 0 { return Result::Ok(buf.len()); }
                let n = unsafe { c_write(self.fd, buf.as_ptr(), buf.len()) };
                if n < 0 { Result::Err(Error::last_os_error()) } else { Result::Ok(n as usize) }
            }
        }
        fn flush(&mut self) -> IoResult<()> { Result::Ok(()) }
    }
    impl crate::ops::Drop for ChildStdin {
        fn drop(&mut self) {
            #[cfg(windows)]
            {
                if (self.handle as usize) != 0 && (self.handle as isize) != -1 {
                    unsafe { let _ = CloseHandle(self.handle); }
                    self.handle = 0 as *mut u8;
                }
            }
            #[cfg(not(windows))]
            {
                if self.fd >= 0 { unsafe { let _ = close(self.fd); } self.fd = -1; }
            }
        }
    }
    #[cfg(not(windows))]
    impl crate::os::fd::AsRawFd for ChildStdin {
        fn as_raw_fd(&self) -> crate::os::fd::RawFd { self.fd }
    }
    #[cfg(not(windows))]
    impl crate::os::fd::IntoRawFd for ChildStdin {
        fn into_raw_fd(mut self) -> crate::os::fd::RawFd {
            let fd = self.fd;
            self.fd = -1;
            fd
        }
    }
    #[cfg(not(windows))]
    impl crate::os::fd::AsFd for ChildStdin {
        fn as_fd(&self) -> crate::os::fd::BorrowedFd {
            unsafe { crate::os::fd::BorrowedFd::borrow_raw(self.fd) }
        }
    }
    #[cfg(windows)]
    impl crate::os::windows::io::AsRawHandle for ChildStdin {
        fn as_raw_handle(&self) -> crate::os::windows::io::RawHandle {
            self.handle as crate::os::windows::io::RawHandle
        }
    }
    #[cfg(windows)]
    impl crate::os::windows::io::IntoRawHandle for ChildStdin {
        fn into_raw_handle(mut self) -> crate::os::windows::io::RawHandle {
            let h = self.handle as crate::os::windows::io::RawHandle;
            self.handle = 0 as *mut u8;
            h
        }
    }
    pub struct ChildStdout {
        fd: i32,
        #[cfg(windows)]
        handle: *mut u8,
    }
    impl crate::io::Read for ChildStdout {
        fn read(&mut self, buf: &mut [u8]) -> IoResult<usize> {
            #[cfg(windows)]
            {
                if (self.handle as usize) == 0 || (self.handle as isize) == -1 { return Result::Ok(0); }
                let to_read = if buf.len() > 0x7FFF_FFFFusize { 0x7FFF_FFFFu32 } else { buf.len() as u32 };
                let mut nread: u32 = 0;
                if unsafe { ReadFile(self.handle, buf.as_mut_ptr(), to_read, &mut nread as *mut u32, 0 as *mut u8) } == 0 {
                    let err = unsafe { GetLastError() };
                    if err == 109 { return Result::Ok(0); }
                    return Result::Err(Error::from_raw_os_error(err as i32));
                }
                return Result::Ok(nread as usize);
            }
            #[cfg(not(windows))]
            {
                if self.fd < 0 { return Result::Ok(0); }
                let n = unsafe { read(self.fd, buf.as_mut_ptr(), buf.len()) };
                if n < 0 { Result::Err(Error::last_os_error()) } else { Result::Ok(n as usize) }
            }
        }
    }
    impl crate::ops::Drop for ChildStdout {
        fn drop(&mut self) {
            #[cfg(windows)]
            {
                if (self.handle as usize) != 0 && (self.handle as isize) != -1 {
                    unsafe { let _ = CloseHandle(self.handle); }
                    self.handle = 0 as *mut u8;
                }
            }
            #[cfg(not(windows))]
            {
                if self.fd >= 0 { unsafe { let _ = close(self.fd); } self.fd = -1; }
            }
        }
    }
    #[cfg(not(windows))]
    impl crate::os::fd::AsRawFd for ChildStdout {
        fn as_raw_fd(&self) -> crate::os::fd::RawFd { self.fd }
    }
    #[cfg(not(windows))]
    impl crate::os::fd::IntoRawFd for ChildStdout {
        fn into_raw_fd(mut self) -> crate::os::fd::RawFd {
            let fd = self.fd;
            self.fd = -1;
            fd
        }
    }
    #[cfg(not(windows))]
    impl crate::os::fd::AsFd for ChildStdout {
        fn as_fd(&self) -> crate::os::fd::BorrowedFd {
            unsafe { crate::os::fd::BorrowedFd::borrow_raw(self.fd) }
        }
    }
    #[cfg(windows)]
    impl crate::os::windows::io::AsRawHandle for ChildStdout {
        fn as_raw_handle(&self) -> crate::os::windows::io::RawHandle {
            self.handle as crate::os::windows::io::RawHandle
        }
    }
    #[cfg(windows)]
    impl crate::os::windows::io::IntoRawHandle for ChildStdout {
        fn into_raw_handle(mut self) -> crate::os::windows::io::RawHandle {
            let h = self.handle as crate::os::windows::io::RawHandle;
            self.handle = 0 as *mut u8;
            h
        }
    }
    pub struct ChildStderr {
        fd: i32,
        #[cfg(windows)]
        handle: *mut u8,
    }
    impl crate::io::Read for ChildStderr {
        fn read(&mut self, buf: &mut [u8]) -> IoResult<usize> {
            #[cfg(windows)]
            {
                if (self.handle as usize) == 0 || (self.handle as isize) == -1 { return Result::Ok(0); }
                let to_read = if buf.len() > 0x7FFF_FFFFusize { 0x7FFF_FFFFu32 } else { buf.len() as u32 };
                let mut nread: u32 = 0;
                if unsafe { ReadFile(self.handle, buf.as_mut_ptr(), to_read, &mut nread as *mut u32, 0 as *mut u8) } == 0 {
                    let err = unsafe { GetLastError() };
                    if err == 109 { return Result::Ok(0); }
                    return Result::Err(Error::from_raw_os_error(err as i32));
                }
                return Result::Ok(nread as usize);
            }
            #[cfg(not(windows))]
            {
                if self.fd < 0 { return Result::Ok(0); }
                let n = unsafe { read(self.fd, buf.as_mut_ptr(), buf.len()) };
                if n < 0 { Result::Err(Error::last_os_error()) } else { Result::Ok(n as usize) }
            }
        }
    }
    impl crate::ops::Drop for ChildStderr {
        fn drop(&mut self) {
            #[cfg(windows)]
            {
                if (self.handle as usize) != 0 && (self.handle as isize) != -1 {
                    unsafe { let _ = CloseHandle(self.handle); }
                    self.handle = 0 as *mut u8;
                }
            }
            #[cfg(not(windows))]
            {
                if self.fd >= 0 { unsafe { let _ = close(self.fd); } self.fd = -1; }
            }
        }
    }
    #[cfg(not(windows))]
    impl crate::os::fd::AsRawFd for ChildStderr {
        fn as_raw_fd(&self) -> crate::os::fd::RawFd { self.fd }
    }
    #[cfg(not(windows))]
    impl crate::os::fd::IntoRawFd for ChildStderr {
        fn into_raw_fd(mut self) -> crate::os::fd::RawFd {
            let fd = self.fd;
            self.fd = -1;
            fd
        }
    }
    #[cfg(not(windows))]
    impl crate::os::fd::AsFd for ChildStderr {
        fn as_fd(&self) -> crate::os::fd::BorrowedFd {
            unsafe { crate::os::fd::BorrowedFd::borrow_raw(self.fd) }
        }
    }
    #[cfg(windows)]
    impl crate::os::windows::io::AsRawHandle for ChildStderr {
        fn as_raw_handle(&self) -> crate::os::windows::io::RawHandle {
            self.handle as crate::os::windows::io::RawHandle
        }
    }
    #[cfg(windows)]
    impl crate::os::windows::io::IntoRawHandle for ChildStderr {
        fn into_raw_handle(mut self) -> crate::os::windows::io::RawHandle {
            let h = self.handle as crate::os::windows::io::RawHandle;
            self.handle = 0 as *mut u8;
            h
        }
    }

    pub struct Child {
        pub stdin: crate::option::Option<ChildStdin>,
        pub stdout: crate::option::Option<ChildStdout>,
        pub stderr: crate::option::Option<ChildStderr>,
        pid: i32,
        #[cfg(windows)]
        h_process: *mut u8,
        exited: crate::option::Option<ExitStatus>,
    }
    #[cfg(windows)]
    impl crate::os::windows::io::AsRawHandle for Child {
        fn as_raw_handle(&self) -> crate::os::windows::io::RawHandle {
            self.h_process as crate::os::windows::io::RawHandle
        }
    }
    #[cfg(windows)]
    impl crate::os::windows::io::AsHandle for Child {
        fn as_handle(&self) -> crate::os::windows::io::BorrowedHandle<'_> {
            unsafe {
                crate::os::windows::io::BorrowedHandle::borrow_raw(
                    self.h_process as crate::os::windows::io::RawHandle,
                )
            }
        }
    }
    #[cfg(windows)]
    impl crate::ops::Drop for Child {
        fn drop(&mut self) {
            if (self.h_process as usize) != 0 && (self.h_process as isize) != -1 {
                unsafe { let _ = CloseHandle(self.h_process); }
                self.h_process = 0 as *mut u8;
            }
        }
    }
    impl crate::fmt::Debug for Child {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            f.write_str("Child")
        }
    }
    impl Child {
        pub fn id(&self) -> u32 { self.pid as u32 }
        pub fn kill(&mut self) -> IoResult<()> {
            if self.exited.is_some() {
                return Result::Ok(());
            }
            #[cfg(windows)]
            {
                if (self.h_process as usize) != 0 && (self.h_process as isize) != -1 {
                    if unsafe { TerminateProcess(self.h_process, 1) } == 0 {
                        return Result::Err(Error::last_os_error());
                    }
                }
                return Result::Ok(());
            }
            #[cfg(not(windows))]
            {
                if self.pid > 0 {
                    unsafe { let _ = kill(self.pid, 9); }
                }
                Result::Ok(())
            }
        }
        pub fn wait(&mut self) -> IoResult<ExitStatus> {
            if let crate::option::Option::Some(st) = self.exited {
                return Result::Ok(st);
            }
            let _ = self.stdin.take();
            #[cfg(windows)]
            {
                if (self.h_process as usize) == 0 || (self.h_process as isize) == -1 {
                    return Result::Err(Error::from(ErrorKind::InvalidInput));
                }
                let _ = unsafe { WaitForSingleObject(self.h_process, 0xFFFF_FFFFu32) };
                let mut code: u32 = 0;
                if unsafe { GetExitCodeProcess(self.h_process, &mut code as *mut u32) } == 0 {
                    return Result::Err(Error::last_os_error());
                }
                let st = ExitStatus { raw: code as i32 };
                self.exited = crate::option::Option::Some(st);
                return Result::Ok(st);
            }
            #[cfg(not(windows))]
            {
                let mut raw: i32 = 0;
                let r = unsafe { waitpid(self.pid, &mut raw, 0) };
                if r < 0 {
                    return Result::Err(Error::from(ErrorKind::Other));
                }
                let st = ExitStatus { raw };
                self.exited = crate::option::Option::Some(st);
                Result::Ok(st)
            }
        }
        pub fn try_wait(&mut self) -> IoResult<crate::option::Option<ExitStatus>> {
            if let crate::option::Option::Some(st) = self.exited {
                return Result::Ok(crate::option::Option::Some(st));
            }
            #[cfg(windows)]
            {
                if (self.h_process as usize) == 0 || (self.h_process as isize) == -1 {
                    return Result::Err(Error::from(ErrorKind::InvalidInput));
                }
                let w = unsafe { WaitForSingleObject(self.h_process, 0) };
                if w == 0x102u32 {
                    return Result::Ok(crate::option::Option::None);
                }
                if w != 0 {
                    return Result::Err(Error::last_os_error());
                }
                let mut code: u32 = 0;
                if unsafe { GetExitCodeProcess(self.h_process, &mut code as *mut u32) } == 0 {
                    return Result::Err(Error::last_os_error());
                }
                let st = ExitStatus { raw: code as i32 };
                self.exited = crate::option::Option::Some(st);
                return Result::Ok(crate::option::Option::Some(st));
            }
            #[cfg(not(windows))]
            {
                let mut raw: i32 = 0;
                let r = unsafe { waitpid(self.pid, &mut raw, 1) };
                if r < 0 {
                    return Result::Err(Error::from(ErrorKind::Other));
                }
                if r == 0 {
                    return Result::Ok(crate::option::Option::None);
                }
                let st = ExitStatus { raw };
                self.exited = crate::option::Option::Some(st);
                Result::Ok(crate::option::Option::Some(st))
            }
        }
        pub fn wait_with_output(mut self) -> IoResult<Output> {
            let mut stdout: Vec<u8> = Vec::new();
            let mut stderr: Vec<u8> = Vec::new();
            let _ = self.stdin.take();
            if let crate::option::Option::Some(mut out) = self.stdout.take() {
                let _ = crate::io::Read::read_to_end(&mut out, &mut stdout);
            }
            if let crate::option::Option::Some(mut err) = self.stderr.take() {
                let _ = crate::io::Read::read_to_end(&mut err, &mut stderr);
            }
            let st = self.wait()?;
            Result::Ok(Output { status: st, stdout, stderr })
        }
    }

    #[cfg(not(windows))]
    fn read_fd_all(fd: i32) -> Vec<u8> {
        let mut out: Vec<u8> = Vec::new();
        let mut buf: [u8; 512] = [0; 512];
        loop {
            let n = unsafe { read(fd, buf.as_mut_ptr(), 512) };
            if n <= 0 {
                break;
            }
            let mut i: usize = 0;
            while i < (n as usize) {
                out.push(buf[i]);
                i += 1;
            }
        }
        out
    }

    #[cfg(windows)]
    fn __win_push_quoted_arg(out: &mut String, arg: &str) {
        let needs_quotes = arg.is_empty() || arg.as_bytes().iter().any(|&b| b == b' ' || b == b'\t' || b == b'"');
        if !needs_quotes {
            out.push_str(arg);
            return;
        }
        out.push('"');
        let bs = arg.as_bytes();
        let mut i: usize = 0;
        let mut slashes: usize = 0;
        while i < bs.len() {
            if bs[i] == b'\\' {
                slashes += 1;
            } else if bs[i] == b'"' {
                let mut k: usize = 0;
                while k < slashes * 2 + 1 { out.push('\\'); k += 1; }
                out.push('"');
                slashes = 0;
            } else {
                let mut k: usize = 0;
                while k < slashes { out.push('\\'); k += 1; }
                slashes = 0;
                out.push(bs[i] as char);
            }
            i += 1;
        }
        let mut k: usize = 0;
        while k < slashes * 2 { out.push('\\'); k += 1; }
        out.push('"');
    }

    pub struct Command {
        program: String,
        args: Vec<String>,
        envs: Vec<(String, crate::option::Option<String>)>,
        env_cleared: bool,
        cwd: crate::option::Option<String>,
        stdin_cfg: u8,
        stdout_cfg: u8,
        stderr_cfg: u8,
        stdin_fd: i32,
        stdout_fd: i32,
        stderr_fd: i32,
        #[cfg(windows)]
        stdin_handle: *mut u8,
        #[cfg(windows)]
        stdout_handle: *mut u8,
        #[cfg(windows)]
        stderr_handle: *mut u8,
        uid: crate::option::Option<u32>,
        gid: crate::option::Option<u32>,
    }
    impl crate::fmt::Debug for Command {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            crate::fmt::Write::write_str(f, self.program.as_str())?;
            let mut i: usize = 0;
            while i < self.args.len() {
                crate::fmt::Write::write_str(f, " ")?;
                crate::fmt::Write::write_str(f, self.args[i].as_str())?;
                i += 1;
            }
            crate::result::Result::Ok(())
        }
    }
    impl Command {
        pub fn new<S: crate::convert::AsRef<crate::ffi::OsStr>>(program: S) -> Command {
            let s = <S as crate::convert::AsRef<crate::ffi::OsStr>>::as_ref(&program).to_str().unwrap_or("");
            Command {
                program: String::from(s),
                args: Vec::new(),
                envs: Vec::new(),
                env_cleared: false,
                cwd: crate::option::Option::None,
                stdin_cfg: 0,
                stdout_cfg: 0,
                stderr_cfg: 0,
                stdin_fd: -1,
                stdout_fd: -1,
                stderr_fd: -1,
                #[cfg(windows)]
                stdin_handle: 0 as *mut u8,
                #[cfg(windows)]
                stdout_handle: 0 as *mut u8,
                #[cfg(windows)]
                stderr_handle: 0 as *mut u8,
                uid: crate::option::Option::None,
                gid: crate::option::Option::None,
            }
        }
        pub fn arg<S: crate::convert::AsRef<crate::ffi::OsStr>>(&mut self, arg: S) -> &mut Command {
            let s = <S as crate::convert::AsRef<crate::ffi::OsStr>>::as_ref(&arg).to_str().unwrap_or("");
            self.args.push(String::from(s));
            self
        }
        pub fn args<I, S>(&mut self, args: I) -> &mut Command
        where
            I: crate::iter::IntoIterator<Item = S>,
            S: crate::convert::AsRef<crate::ffi::OsStr>,
        {
            for a in args {
                self.arg(a);
            }
            self
        }
        pub fn env<K: crate::convert::AsRef<crate::ffi::OsStr>, V: crate::convert::AsRef<crate::ffi::OsStr>>(&mut self, k: K, v: V) -> &mut Command {
            let ks = <K as crate::convert::AsRef<crate::ffi::OsStr>>::as_ref(&k).to_str().unwrap_or("");
            let vs = <V as crate::convert::AsRef<crate::ffi::OsStr>>::as_ref(&v).to_str().unwrap_or("");
            let mut i: usize = 0;
            while i < self.envs.len() {
                if self.envs[i].0.as_str() == ks {
                    self.envs[i].1 = crate::option::Option::Some(String::from(vs));
                    return self;
                }
                i += 1;
            }
            self.envs.push((String::from(ks), crate::option::Option::Some(String::from(vs))));
            self
        }
        pub fn envs<I, K, V>(&mut self, vars: I) -> &mut Command
        where
            I: crate::iter::IntoIterator<Item = (K, V)>,
            K: crate::convert::AsRef<crate::ffi::OsStr>,
            V: crate::convert::AsRef<crate::ffi::OsStr>,
        {
            for (k, v) in vars {
                self.env(k, v);
            }
            self
        }
        pub fn env_remove<K: crate::convert::AsRef<crate::ffi::OsStr>>(&mut self, k: K) -> &mut Command {
            let ks = <K as crate::convert::AsRef<crate::ffi::OsStr>>::as_ref(&k).to_str().unwrap_or("");
            let mut i: usize = 0;
            while i < self.envs.len() {
                if self.envs[i].0.as_str() == ks {
                    self.envs[i].1 = crate::option::Option::None;
                    return self;
                }
                i += 1;
            }
            self.envs.push((String::from(ks), crate::option::Option::None));
            self
        }
        pub fn env_clear(&mut self) -> &mut Command {
            self.envs.clear();
            self.env_cleared = true;
            self
        }
        pub fn get_program(&self) -> &crate::ffi::OsStr {
            crate::ffi::OsStr::new(self.program.as_str())
        }
        pub fn get_current_dir(&self) -> Option<&crate::path::Path> {
            match &self.cwd {
                Option::Some(s) => Option::Some(crate::path::Path::new(s.as_str())),
                Option::None => Option::None,
            }
        }
        pub fn get_args(&self) -> CommandArgs<'_> {
            CommandArgs { slice: self.args.as_slice(), idx: 0 }
        }
        pub fn get_envs(&self) -> CommandEnvs<'_> {
            CommandEnvs { slice: self.envs.as_slice(), idx: 0 }
        }
        pub fn current_dir<P: crate::convert::AsRef<crate::path::Path>>(&mut self, dir: P) -> &mut Command {
            let s = <P as crate::convert::AsRef<crate::path::Path>>::as_ref(&dir).to_str().unwrap_or("");
            self.cwd = crate::option::Option::Some(String::from(s));
            self
        }
        pub fn stdin<T: crate::convert::Into<Stdio>>(&mut self, cfg: T) -> &mut Command {
            let s: Stdio = cfg.into();
            self.stdin_cfg = s.mode;
            self.stdin_fd = s.fd;
            #[cfg(windows)]
            { self.stdin_handle = s.handle; }
            self
        }
        pub fn stdout<T: crate::convert::Into<Stdio>>(&mut self, cfg: T) -> &mut Command {
            let s: Stdio = cfg.into();
            self.stdout_cfg = s.mode;
            self.stdout_fd = s.fd;
            #[cfg(windows)]
            { self.stdout_handle = s.handle; }
            self
        }
        pub fn stderr<T: crate::convert::Into<Stdio>>(&mut self, cfg: T) -> &mut Command {
            let s: Stdio = cfg.into();
            self.stderr_cfg = s.mode;
            self.stderr_fd = s.fd;
            #[cfg(windows)]
            { self.stderr_handle = s.handle; }
            self
        }
        pub fn __set_uid(&mut self, id: u32) -> &mut Command { self.uid = crate::option::Option::Some(id); self }
        pub fn __set_gid(&mut self, id: u32) -> &mut Command { self.gid = crate::option::Option::Some(id); self }
        #[cfg(not(windows))]
        pub fn __exec(&mut self) -> Error {
            unsafe extern "C" {
                fn setgid(gid: u32) -> i32;
                fn setuid(uid: u32) -> i32;
            }
            let mut cstrings: Vec<CString> = Vec::new();
            let prog_c = match CString::new(self.program.as_bytes()) {
                Result::Ok(c) => c,
                Result::Err(_) => return Error::from(ErrorKind::InvalidInput),
            };
            cstrings.push(prog_c);
            let mut i: usize = 0;
            while i < self.args.len() {
                let ac = match CString::new(self.args[i].as_bytes()) {
                    Result::Ok(c) => c,
                    Result::Err(_) => return Error::from(ErrorKind::InvalidInput),
                };
                cstrings.push(ac);
                i += 1;
            }
            let mut argv: Vec<*const crate::ffi::c_char> = Vec::new();
            let mut ai: usize = 0;
            while ai < cstrings.len() {
                argv.push(cstrings[ai].as_ptr());
                ai += 1;
            }
            argv.push(0 as *const crate::ffi::c_char);
            if let crate::option::Option::Some(g) = self.gid {
                if unsafe { setgid(g) } != 0 {
                    return Error::last_os_error();
                }
            }
            if let crate::option::Option::Some(u) = self.uid {
                if unsafe { setuid(u) } != 0 {
                    return Error::last_os_error();
                }
            }
            unsafe {
                default_sigpipe();
                let _ = execvp(argv[0], argv.as_ptr());
            }
            Error::last_os_error()
        }
        #[cfg(windows)]
        pub fn __exec(&mut self) -> Error {
            Error::from(ErrorKind::Unsupported)
        }
        #[cfg(not(windows))]
        fn spawn_inner(&mut self, in_pipe: i32, out_pipe: i32, err_pipe: i32, close_in: i32, close_out: i32, close_err: i32) -> IoResult<i32> {
            let mut cstrings: Vec<CString> = Vec::new();
            let prog_c = match CString::new(self.program.as_bytes()) {
                Result::Ok(c) => c,
                Result::Err(_) => return Result::Err(Error::from(ErrorKind::InvalidInput)),
            };
            cstrings.push(prog_c);
            let mut i: usize = 0;
            while i < self.args.len() {
                let ac = match CString::new(self.args[i].as_bytes()) {
                    Result::Ok(c) => c,
                    Result::Err(_) => return Result::Err(Error::from(ErrorKind::InvalidInput)),
                };
                cstrings.push(ac);
                i += 1;
            }
            let mut env_cs: Vec<(CString, crate::option::Option<CString>)> = Vec::new();
            let mut ei: usize = 0;
            while ei < self.envs.len() {
                let kc = match CString::new(self.envs[ei].0.as_bytes()) {
                    Result::Ok(c) => c,
                    Result::Err(_) => return Result::Err(Error::from(ErrorKind::InvalidInput)),
                };
                let vc = match &self.envs[ei].1 {
                    crate::option::Option::Some(v) => match CString::new(v.as_bytes()) {
                        Result::Ok(c) => crate::option::Option::Some(c),
                        Result::Err(_) => return Result::Err(Error::from(ErrorKind::InvalidInput)),
                    },
                    crate::option::Option::None => crate::option::Option::None,
                };
                env_cs.push((kc, vc));
                ei += 1;
            }
            let cwd_c: crate::option::Option<CString> = match &self.cwd {
                crate::option::Option::Some(d) => match CString::new(d.as_bytes()) {
                    Result::Ok(c) => crate::option::Option::Some(c),
                    Result::Err(_) => return Result::Err(Error::from(ErrorKind::InvalidInput)),
                },
                crate::option::Option::None => crate::option::Option::None,
            };
            let mut argv: Vec<*const crate::ffi::c_char> = Vec::new();
            let mut ai: usize = 0;
            while ai < cstrings.len() {
                argv.push(cstrings[ai].as_ptr());
                ai += 1;
            }
            argv.push(0 as *const crate::ffi::c_char);
            let pid = unsafe { fork() };
            if pid < 0 {
                return Result::Err(Error::from(ErrorKind::Other));
            }
            if pid == 0 {
                unsafe {
                    if close_in >= 0 { let _ = close(close_in); }
                    if close_out >= 0 { let _ = close(close_out); }
                    if close_err >= 0 { let _ = close(close_err); }
                    if in_pipe >= 0 {
                        let _ = dup2(in_pipe, 0);
                        let _ = close(in_pipe);
                    } else if self.stdin_cfg == 3 && self.stdin_fd >= 0 {
                        if self.stdin_fd != 0 {
                            let _ = dup2(self.stdin_fd, 0);
                            let _ = close(self.stdin_fd);
                        }
                    } else if self.stdin_cfg == 2 {
                        let dn = open(b"/dev/null\0".as_ptr() as *const crate::ffi::c_char, 0);
                        if dn >= 0 { let _ = dup2(dn, 0); let _ = close(dn); }
                    }
                    if out_pipe >= 0 {
                        let _ = dup2(out_pipe, 1);
                        let _ = close(out_pipe);
                    } else if self.stdout_cfg == 3 && self.stdout_fd >= 0 {
                        if self.stdout_fd != 1 {
                            let _ = dup2(self.stdout_fd, 1);
                            let _ = close(self.stdout_fd);
                        }
                    } else if self.stdout_cfg == 2 {
                        let dn = open(b"/dev/null\0".as_ptr() as *const crate::ffi::c_char, 1);
                        if dn >= 0 { let _ = dup2(dn, 1); let _ = close(dn); }
                    }
                    if err_pipe >= 0 {
                        let _ = dup2(err_pipe, 2);
                        let _ = close(err_pipe);
                    } else if self.stderr_cfg == 3 && self.stderr_fd >= 0 {
                        if self.stderr_fd != 2 {
                            let _ = dup2(self.stderr_fd, 2);
                            let _ = close(self.stderr_fd);
                        }
                    } else if self.stderr_cfg == 2 {
                        let dn = open(b"/dev/null\0".as_ptr() as *const crate::ffi::c_char, 1);
                        if dn >= 0 { let _ = dup2(dn, 2); let _ = close(dn); }
                    }
                    let mut j: usize = 0;
                    while j < env_cs.len() {
                        match &env_cs[j].1 {
                            crate::option::Option::Some(v) => {
                                let _ = setenv(env_cs[j].0.as_ptr(), v.as_ptr(), 1);
                            }
                            crate::option::Option::None => {
                                let _ = unsetenv(env_cs[j].0.as_ptr());
                            }
                        }
                        j += 1;
                    }
                    if let crate::option::Option::Some(ref cd) = cwd_c {
                        let _ = chdir(cd.as_ptr());
                    }
                    default_sigpipe();
                    let _ = execvp(argv[0], argv.as_ptr());
                    _exit(127);
                }
            }
            Result::Ok(pid)
        }
        pub fn status(&mut self) -> IoResult<ExitStatus> {
            let mut child = self.spawn()?;
            child.wait()
        }
        pub fn spawn(&mut self) -> IoResult<Child> {
            #[cfg(windows)]
            {
                let mut cmdline = String::new();
                __win_push_quoted_arg(&mut cmdline, self.program.as_str());
                let mut i: usize = 0;
                while i < self.args.len() {
                    cmdline.push(' ');
                    __win_push_quoted_arg(&mut cmdline, self.args[i].as_str());
                    i += 1;
                }
                let mut cmd_bytes: Vec<u8> = Vec::with_capacity(cmdline.len() + 1);
                cmd_bytes.extend_from_slice(cmdline.as_bytes());
                cmd_bytes.push(0);
                let cwd_c: crate::option::Option<CString> = match &self.cwd {
                    crate::option::Option::Some(d) => match CString::new(d.as_bytes()) {
                        Result::Ok(c) => crate::option::Option::Some(c),
                        Result::Err(_) => return Result::Err(Error::from(ErrorKind::InvalidInput)),
                    },
                    crate::option::Option::None => crate::option::Option::None,
                };
                let mut sa = [0u8; 24];
                sa[0] = 24;
                sa[16] = 1;
                let mut in_r: *mut u8 = 0 as *mut u8;
                let mut in_w: *mut u8 = 0 as *mut u8;
                let mut out_r: *mut u8 = 0 as *mut u8;
                let mut out_w: *mut u8 = 0 as *mut u8;
                let mut err_r: *mut u8 = 0 as *mut u8;
                let mut err_w: *mut u8 = 0 as *mut u8;
                let mut nul_handles: Vec<*mut u8> = Vec::new();
                let need_std = self.stdin_cfg != 0 || self.stdout_cfg != 0 || self.stderr_cfg != 0;
                let h_in: *mut u8 = if self.stdin_cfg == 1 {
                    if unsafe { CreatePipe(&mut in_r, &mut in_w, sa.as_mut_ptr(), 0) } == 0 {
                        return Result::Err(Error::last_os_error());
                    }
                    unsafe { let _ = SetHandleInformation(in_w, 1, 0); }
                    in_r
                } else if self.stdin_cfg == 2 {
                    let h = unsafe { CreateFileA(b"NUL\0".as_ptr() as *const crate::ffi::c_char, 0x8000_0000u32, 7, sa.as_mut_ptr(), 3, 0x80, 0 as *mut u8) };
                    nul_handles.push(h);
                    h
                } else if self.stdin_cfg == 3 {
                    unsafe { let _ = SetHandleInformation(self.stdin_handle, 1, 1); }
                    self.stdin_handle
                } else {
                    unsafe { GetStdHandle(0xFFFF_FFF6u32) }
                };
                let h_out: *mut u8 = if self.stdout_cfg == 1 {
                    if unsafe { CreatePipe(&mut out_r, &mut out_w, sa.as_mut_ptr(), 0) } == 0 {
                        return Result::Err(Error::last_os_error());
                    }
                    unsafe { let _ = SetHandleInformation(out_r, 1, 0); }
                    out_w
                } else if self.stdout_cfg == 2 {
                    let h = unsafe { CreateFileA(b"NUL\0".as_ptr() as *const crate::ffi::c_char, 0x4000_0000u32, 7, sa.as_mut_ptr(), 3, 0x80, 0 as *mut u8) };
                    nul_handles.push(h);
                    h
                } else if self.stdout_cfg == 3 {
                    unsafe { let _ = SetHandleInformation(self.stdout_handle, 1, 1); }
                    self.stdout_handle
                } else {
                    unsafe { GetStdHandle(0xFFFF_FFF5u32) }
                };
                let h_err: *mut u8 = if self.stderr_cfg == 1 {
                    if unsafe { CreatePipe(&mut err_r, &mut err_w, sa.as_mut_ptr(), 0) } == 0 {
                        return Result::Err(Error::last_os_error());
                    }
                    unsafe { let _ = SetHandleInformation(err_r, 1, 0); }
                    err_w
                } else if self.stderr_cfg == 2 {
                    let h = unsafe { CreateFileA(b"NUL\0".as_ptr() as *const crate::ffi::c_char, 0x4000_0000u32, 7, sa.as_mut_ptr(), 3, 0x80, 0 as *mut u8) };
                    nul_handles.push(h);
                    h
                } else if self.stderr_cfg == 3 {
                    unsafe { let _ = SetHandleInformation(self.stderr_handle, 1, 1); }
                    self.stderr_handle
                } else {
                    unsafe { GetStdHandle(0xFFFF_FFF4u32) }
                };
                let mut si = [0u8; 104];
                si[0] = 104;
                if need_std {
                    let fl = 0x0000_0100u32.to_le_bytes();
                    si[60] = fl[0]; si[61] = fl[1]; si[62] = fl[2]; si[63] = fl[3];
                    unsafe {
                        *(si.as_mut_ptr().add(80) as *mut *mut u8) = h_in;
                        *(si.as_mut_ptr().add(88) as *mut *mut u8) = h_out;
                        *(si.as_mut_ptr().add(96) as *mut *mut u8) = h_err;
                    }
                }
                let mut pi = [0u8; 24];
                let cwd_ptr = match &cwd_c {
                    crate::option::Option::Some(c) => c.as_ptr(),
                    crate::option::Option::None => 0 as *const crate::ffi::c_char,
                };
                let mut env_block: Vec<u8> = Vec::new();
                let env_ptr: *mut u8 = if self.env_cleared || !self.envs.is_empty() {
                    let mut entries: Vec<(String, String)> = Vec::new();
                    if !self.env_cleared {
                        let raw = unsafe { GetEnvironmentStringsA() };
                        if (raw as usize) != 0 {
                            let mut cur = raw as *const u8;
                            loop {
                                let b0 = unsafe { *cur };
                                if b0 == 0 {
                                    break;
                                }
                                let mut len: usize = 0;
                                while unsafe { *cur.add(len) } != 0 {
                                    len += 1;
                                }
                                let mut eq_pos: usize = len;
                                let mut k: usize = 1;
                                while k < len {
                                    if unsafe { *cur.add(k) } == b'=' {
                                        eq_pos = k;
                                        break;
                                    }
                                    k += 1;
                                }
                                if eq_pos < len {
                                    let ks = unsafe { crate::slice::from_raw_parts(cur, eq_pos) };
                                    let vs = unsafe { crate::slice::from_raw_parts(cur.add(eq_pos + 1), len - eq_pos - 1) };
                                    if let (Result::Ok(kstr), Result::Ok(vstr)) = (crate::str::from_utf8(ks), crate::str::from_utf8(vs)) {
                                        entries.push((String::from(kstr), String::from(vstr)));
                                    }
                                }
                                cur = unsafe { cur.add(len + 1) };
                            }
                            unsafe { let _ = FreeEnvironmentStringsA(raw); }
                        }
                    }
                    let mut ei: usize = 0;
                    while ei < self.envs.len() {
                        let k = self.envs[ei].0.as_str();
                        let mut found_idx: crate::option::Option<usize> = crate::option::Option::None;
                        let mut j: usize = 0;
                        while j < entries.len() {
                            if entries[j].0.as_str().eq_ignore_ascii_case(k) {
                                found_idx = crate::option::Option::Some(j);
                                break;
                            }
                            j += 1;
                        }
                        match &self.envs[ei].1 {
                            crate::option::Option::Some(v) => {
                                match found_idx {
                                    crate::option::Option::Some(idx) => {
                                        entries[idx].1 = v.clone();
                                    }
                                    crate::option::Option::None => {
                                        entries.push((String::from(k), v.clone()));
                                    }
                                }
                            }
                            crate::option::Option::None => {
                                if let crate::option::Option::Some(idx) = found_idx {
                                    entries.remove(idx);
                                }
                            }
                        }
                        ei += 1;
                    }
                    // Sort case-insensitively by key (required by Windows CreateProcessA).
                    let mut a_idx: usize = 1;
                    while a_idx < entries.len() {
                        let mut b_idx = a_idx;
                        while b_idx > 0
                            && entries[b_idx - 1].0.to_ascii_uppercase()
                                > entries[b_idx].0.to_ascii_uppercase()
                        {
                            entries.swap(b_idx - 1, b_idx);
                            b_idx -= 1;
                        }
                        a_idx += 1;
                    }
                    let mut j: usize = 0;
                    while j < entries.len() {
                        env_block.extend_from_slice(entries[j].0.as_bytes());
                        env_block.push(b'=');
                        env_block.extend_from_slice(entries[j].1.as_bytes());
                        env_block.push(0);
                        j += 1;
                    }
                    if env_block.is_empty() {
                        env_block.push(0);
                    }
                    env_block.push(0);
                    env_block.as_mut_ptr()
                } else {
                    0 as *mut u8
                };
                let ok = unsafe {
                    CreateProcessA(
                        0 as *const crate::ffi::c_char,
                        cmd_bytes.as_mut_ptr() as *mut crate::ffi::c_char,
                        0 as *mut u8,
                        0 as *mut u8,
                        if need_std { 1 } else { 0 },
                        0,
                        env_ptr,
                        cwd_ptr,
                        si.as_mut_ptr(),
                        pi.as_mut_ptr(),
                    )
                };
                unsafe {
                    if (in_r as usize) != 0 { let _ = CloseHandle(in_r); }
                    if (out_w as usize) != 0 { let _ = CloseHandle(out_w); }
                    if (err_w as usize) != 0 { let _ = CloseHandle(err_w); }
                    for nh in &nul_handles {
                        if (*nh as usize) != 0 && (*nh as isize) != -1 { let _ = CloseHandle(*nh); }
                    }
                    if self.stdin_cfg == 3 && (self.stdin_handle as usize) != 0 { let _ = CloseHandle(self.stdin_handle); self.stdin_handle = 0 as *mut u8; }
                    if self.stdout_cfg == 3 && (self.stdout_handle as usize) != 0 { let _ = CloseHandle(self.stdout_handle); self.stdout_handle = 0 as *mut u8; }
                    if self.stderr_cfg == 3 && (self.stderr_handle as usize) != 0 { let _ = CloseHandle(self.stderr_handle); self.stderr_handle = 0 as *mut u8; }
                }
                if ok == 0 {
                    let err = Error::last_os_error();
                    unsafe {
                        if (in_w as usize) != 0 { let _ = CloseHandle(in_w); }
                        if (out_r as usize) != 0 { let _ = CloseHandle(out_r); }
                        if (err_r as usize) != 0 { let _ = CloseHandle(err_r); }
                    }
                    return Result::Err(err);
                }
                let h_proc = unsafe { *(pi.as_ptr() as *const *mut u8) };
                let h_thr = unsafe { *(pi.as_ptr().add(8) as *const *mut u8) };
                let pid = u32::from_le_bytes([pi[16], pi[17], pi[18], pi[19]]) as i32;
                if (h_thr as usize) != 0 { unsafe { let _ = CloseHandle(h_thr); } }
                return Result::Ok(Child {
                    stdin: if (in_w as usize) != 0 { crate::option::Option::Some(ChildStdin { fd: -1, handle: in_w }) } else { crate::option::Option::None },
                    stdout: if (out_r as usize) != 0 { crate::option::Option::Some(ChildStdout { fd: -1, handle: out_r }) } else { crate::option::Option::None },
                    stderr: if (err_r as usize) != 0 { crate::option::Option::Some(ChildStderr { fd: -1, handle: err_r }) } else { crate::option::Option::None },
                    pid,
                    h_process: h_proc,
                    exited: crate::option::Option::None,
                });
            }
            #[cfg(not(windows))]
            {
                let mut in_fds: [i32; 2] = [-1, -1];
                let mut out_fds: [i32; 2] = [-1, -1];
                let mut err_fds: [i32; 2] = [-1, -1];
                if self.stdin_cfg == 1 && unsafe { pipe(in_fds.as_mut_ptr()) } != 0 {
                    return Result::Err(Error::from(ErrorKind::Other));
                }
                if self.stdout_cfg == 1 && unsafe { pipe(out_fds.as_mut_ptr()) } != 0 {
                    unsafe {
                        if in_fds[0] >= 0 { let _ = close(in_fds[0]); }
                        if in_fds[1] >= 0 { let _ = close(in_fds[1]); }
                    }
                    return Result::Err(Error::from(ErrorKind::Other));
                }
                if self.stderr_cfg == 1 && unsafe { pipe(err_fds.as_mut_ptr()) } != 0 {
                    unsafe {
                        if in_fds[0] >= 0 { let _ = close(in_fds[0]); }
                        if in_fds[1] >= 0 { let _ = close(in_fds[1]); }
                        if out_fds[0] >= 0 { let _ = close(out_fds[0]); }
                        if out_fds[1] >= 0 { let _ = close(out_fds[1]); }
                    }
                    return Result::Err(Error::from(ErrorKind::Other));
                }
                let pid = match self.spawn_inner(in_fds[0], out_fds[1], err_fds[1], in_fds[1], out_fds[0], err_fds[0]) {
                    Result::Ok(p) => p,
                    Result::Err(e) => {
                        unsafe {
                            if in_fds[0] >= 0 { let _ = close(in_fds[0]); }
                            if in_fds[1] >= 0 { let _ = close(in_fds[1]); }
                            if out_fds[0] >= 0 { let _ = close(out_fds[0]); }
                            if out_fds[1] >= 0 { let _ = close(out_fds[1]); }
                            if err_fds[0] >= 0 { let _ = close(err_fds[0]); }
                            if err_fds[1] >= 0 { let _ = close(err_fds[1]); }
                        }
                        return Result::Err(e);
                    }
                };
                unsafe {
                    if in_fds[0] >= 0 { let _ = close(in_fds[0]); }
                    if out_fds[1] >= 0 { let _ = close(out_fds[1]); }
                    if err_fds[1] >= 0 { let _ = close(err_fds[1]); }
                    if self.stdin_cfg == 3 && self.stdin_fd >= 0 { let _ = close(self.stdin_fd); self.stdin_fd = -1; }
                    if self.stdout_cfg == 3 && self.stdout_fd >= 0 { let _ = close(self.stdout_fd); self.stdout_fd = -1; }
                    if self.stderr_cfg == 3 && self.stderr_fd >= 0 { let _ = close(self.stderr_fd); self.stderr_fd = -1; }
                }
                Result::Ok(Child {
                    stdin: if in_fds[1] >= 0 { crate::option::Option::Some(ChildStdin { fd: in_fds[1] }) } else { crate::option::Option::None },
                    stdout: if out_fds[0] >= 0 { crate::option::Option::Some(ChildStdout { fd: out_fds[0] }) } else { crate::option::Option::None },
                    stderr: if err_fds[0] >= 0 { crate::option::Option::Some(ChildStderr { fd: err_fds[0] }) } else { crate::option::Option::None },
                    pid,
                    exited: crate::option::Option::None,
                })
            }
        }
        pub fn output(&mut self) -> IoResult<Output> {
            #[cfg(windows)]
            {
                let prev_out = self.stdout_cfg;
                let prev_err = self.stderr_cfg;
                self.stdout_cfg = 1;
                self.stderr_cfg = 1;
                let res = self.spawn();
                self.stdout_cfg = prev_out;
                self.stderr_cfg = prev_err;
                return res?.wait_with_output();
            }
            #[cfg(not(windows))]
            {
                let mut out_fds: [i32; 2] = [-1, -1];
                let mut err_fds: [i32; 2] = [-1, -1];
                if unsafe { pipe(out_fds.as_mut_ptr()) } != 0 {
                    return Result::Err(Error::from(ErrorKind::Other));
                }
                if unsafe { pipe(err_fds.as_mut_ptr()) } != 0 {
                    unsafe {
                        let _ = close(out_fds[0]);
                        let _ = close(out_fds[1]);
                    }
                    return Result::Err(Error::from(ErrorKind::Other));
                }
                let pid = match self.spawn_inner(-1, out_fds[1], err_fds[1], -1, out_fds[0], err_fds[0]) {
                    Result::Ok(p) => p,
                    Result::Err(e) => {
                        unsafe {
                            let _ = close(out_fds[0]);
                            let _ = close(out_fds[1]);
                            let _ = close(err_fds[0]);
                            let _ = close(err_fds[1]);
                        }
                        return Result::Err(e);
                    }
                };
                unsafe {
                    let _ = close(out_fds[1]);
                    let _ = close(err_fds[1]);
                }
                let stdout = read_fd_all(out_fds[0]);
                let stderr = read_fd_all(err_fds[0]);
                unsafe {
                    let _ = close(out_fds[0]);
                    let _ = close(err_fds[0]);
                }
                let mut raw: i32 = 0;
                let _ = unsafe { waitpid(pid, &mut raw, 0) };
                Result::Ok(Output { status: ExitStatus { raw }, stdout, stderr })
            }
        }
    }

    pub struct CommandArgs<'a> {
        slice: &'a [String],
        idx: usize,
    }
    impl<'a> crate::iter::Iterator for CommandArgs<'a> {
        type Item = &'a crate::ffi::OsStr;
        fn next(&mut self) -> Option<&'a crate::ffi::OsStr> {
            if self.idx < self.slice.len() {
                let s = self.slice[self.idx].as_str();
                self.idx += 1;
                Option::Some(crate::ffi::OsStr::new(s))
            } else {
                Option::None
            }
        }
    }

    pub struct CommandEnvs<'a> {
        slice: &'a [(String, crate::option::Option<String>)],
        idx: usize,
    }
    impl<'a> crate::iter::Iterator for CommandEnvs<'a> {
        type Item = (&'a crate::ffi::OsStr, Option<&'a crate::ffi::OsStr>);
        fn next(&mut self) -> Option<(&'a crate::ffi::OsStr, Option<&'a crate::ffi::OsStr>)> {
            if self.idx < self.slice.len() {
                let k = crate::ffi::OsStr::new(self.slice[self.idx].0.as_str());
                let v = match &self.slice[self.idx].1 {
                    crate::option::Option::Some(s) => Option::Some(crate::ffi::OsStr::new(s.as_str())),
                    crate::option::Option::None => Option::None,
                };
                self.idx += 1;
                Option::Some((k, v))
            } else {
                Option::None
            }
        }
    }
}

pub mod rt {
    /// Run `main`; the result is the exit status of the program.
    pub fn lang_start<T: crate::process::Termination>(main: fn() -> T) -> i32 {
        #[cfg(all(badc_next, unix))]
        {
            unsafe extern "C" {
                fn signal(signum: i32, handler: usize) -> usize;
            }
            const SIGPIPE: i32 = 13;
            const SIG_IGN: usize = 1;
            // A write to a closed pipe is an error and does not end the program.
            unsafe { signal(SIGPIPE, SIG_IGN) };
        }
        #[cfg(all(badc_next, any(unix, windows)))]
        crate::__std_panicking::enter_main();
        #[cfg(badc_next)]
        return crate::thread::__run_main(|| main().report().__number());
        #[cfg(not(badc_next))]
        return main().report().0 as i32;
    }

    /// `panic!` with a value that is not a format string.
    #[cfg(all(badc_next, any(unix, windows)))]
    pub use crate::__std_panicking::panic_any as begin_panic;
}

pub mod any {
    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct TypeId {
        pub __id: u64,
    }
    impl crate::fmt::Debug for TypeId {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            write!(f, "TypeId({:#034x})", self.__id)
        }
    }

    impl TypeId {
        #[rustc_intrinsic = "type_id"]
        pub const fn of<T: ?Sized>() -> TypeId {
            TypeId { __id: 0 }
        }
    }

    pub trait Any {
        fn type_id(&self) -> TypeId;
    }

    impl<T: 'static + ?Sized> Any for T {
        fn type_id(&self) -> TypeId {
            TypeId::of::<T>()
        }
    }

    /// The methods of the objects of `Any`, whose types differ in their auto traits.
    #[cfg(badc_next)]
    macro_rules! __any_objects {
        ($($object:ty),*) => { $(
            impl $object {
                pub fn is<T: Any>(&self) -> bool {
                    self.type_id() == TypeId::of::<T>()
                }
                pub fn downcast_ref<T: Any>(&self) -> Option<&T> {
                    match self.is::<T>() {
                        true => Some(unsafe { self.downcast_unchecked_ref() }),
                        false => None,
                    }
                }
                pub fn downcast_mut<T: Any>(&mut self) -> Option<&mut T> {
                    match self.is::<T>() {
                        true => Some(unsafe { self.downcast_unchecked_mut() }),
                        false => None,
                    }
                }
                /// The value must have the type `T`.
                pub unsafe fn downcast_unchecked_ref<T: Any>(&self) -> &T {
                    unsafe { &*(self as *const $object as *const T) }
                }
                /// The value must have the type `T`.
                pub unsafe fn downcast_unchecked_mut<T: Any>(&mut self) -> &mut T {
                    unsafe { &mut *(self as *mut $object as *mut T) }
                }
            }

            impl crate::fmt::Debug for $object {
                fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
                    f.debug_struct("Any").finish_non_exhaustive()
                }
            }

            impl crate::boxed::Box<$object> {
                pub fn downcast<T: Any>(self) -> Result<crate::boxed::Box<T>, Self> {
                    match self.is::<T>() {
                        true => Ok(unsafe { self.downcast_unchecked() }),
                        false => Err(self),
                    }
                }
                /// The value must have the type `T`.
                #[unstable(feature = "downcast_unchecked")]
                pub unsafe fn downcast_unchecked<T: Any>(self) -> crate::boxed::Box<T> {
                    let raw = crate::boxed::Box::into_raw(self);
                    unsafe { crate::boxed::Box::from_raw(raw as *mut T) }
                }
            }
        )* };
    }

    #[cfg(badc_next)]
    __any_objects! { dyn Any, dyn Any + Send, dyn Any + Send + Sync }

    #[cfg(not(badc_next))]
    impl dyn Any {
        pub fn is<T: Any>(&self) -> bool {
            self.type_id() == TypeId::of::<T>()
        }
        pub fn downcast_ref<T: Any>(&self) -> crate::option::Option<&T> {
            if self.type_id() == TypeId::of::<T>() {
                unsafe { crate::option::Option::Some(&*(self as *const dyn Any as *const T)) }
            } else {
                crate::option::Option::None
            }
        }
        pub fn downcast_mut<T: Any>(&mut self) -> crate::option::Option<&mut T> {
            if self.type_id() == TypeId::of::<T>() {
                unsafe { crate::option::Option::Some(&mut *(self as *mut dyn Any as *mut T)) }
            } else {
                crate::option::Option::None
            }
        }
    }

    #[cfg(not(badc_next))]
    impl crate::fmt::Debug for dyn Any {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("Any { .. }")
        }
    }


    #[rustc_intrinsic]
    pub const fn type_name<T: ?Sized>() -> &'static str {
        ""
    }

    pub const fn type_name_of_val<T: ?Sized>(_val: &T) -> &'static str {
        type_name::<T>()
    }
}

