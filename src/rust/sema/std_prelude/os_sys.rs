pub mod env {
    use crate::ffi::{CStr, CString, OsString};
    use crate::io::{Error, ErrorKind, Result as IoResult};
    use crate::option::Option;
    use crate::path::PathBuf;
    use crate::result::Result;
    use crate::string::String;

    #[no_mangle]
    pub static mut __badc_rs_argc: i32 = 0;
    #[no_mangle]
    pub static mut __badc_rs_argv: *const *const u8 = 0 as *const *const u8;

    #[cfg(not(windows))]
    extern "C" {
        fn getenv(name: *const crate::ffi::c_char) -> *const crate::ffi::c_char;
        fn setenv(name: *const crate::ffi::c_char, value: *const crate::ffi::c_char, overwrite: i32) -> i32;
        fn unsetenv(name: *const crate::ffi::c_char) -> i32;
        fn getcwd(buf: *mut crate::ffi::c_char, size: usize) -> *mut crate::ffi::c_char;
        fn chdir(path: *const crate::ffi::c_char) -> i32;
    }
    #[cfg(windows)]
    #[link(name = "kernel32")]
    extern "system" {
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
        let s = <P as crate::convert::AsRef<crate::path::Path>>::as_ref(&path).as_str();
        let cs = match CString::new(s.as_bytes()) {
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

pub mod process {
    use crate::convert::AsRef;
    use crate::ffi::CString;
    use crate::io::{Error, ErrorKind, Result as IoResult};
    use crate::option::Option;
    use crate::result::Result;
    use crate::string::String;
    use crate::vec::Vec;

    extern "C" {
        #[link_name = "exit"]
        fn c_exit(status: i32) -> !;
        #[link_name = "abort"]
        fn c_abort() -> !;
    }
    #[cfg(not(windows))]
    extern "C" {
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
    }
    #[cfg(windows)]
    #[link(name = "kernel32")]
    extern "system" {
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
    pub struct ExitCode(u8);
    impl ExitCode {
        pub const SUCCESS: ExitCode = ExitCode(0);
        pub const FAILURE: ExitCode = ExitCode(1);
    }
    impl crate::convert::From<u8> for ExitCode {
        fn from(code: u8) -> ExitCode {
            ExitCode(code)
        }
    }
    pub trait Termination {
        fn report(self) -> ExitCode;
    }
    impl Termination for () {
        fn report(self) -> ExitCode { ExitCode::SUCCESS }
    }
    impl Termination for ExitCode {
        fn report(self) -> ExitCode { self }
    }
    impl<T: Termination, E: crate::fmt::Debug> Termination for Result<T, E> {
        fn report(self) -> ExitCode {
            match self {
                Result::Ok(val) => val.report(),
                Result::Err(_) => ExitCode::FAILURE,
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
    impl crate::os::fd::FromRawFd for Stdio {
        unsafe fn from_raw_fd(fd: crate::os::fd::RawFd) -> Stdio {
            Stdio { mode: 3, fd }
        }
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
            Stdio { mode: 3, fd: -1, handle: f.__into_raw_handle() }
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
            extern "C" {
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

pub mod any {
    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
    pub struct TypeId {
        pub __id: u64,
    }

    impl TypeId {
        pub const fn of<T>() -> TypeId {
            TypeId { __id: 0 }
        }
    }

    pub trait Any {
        fn type_id(&self) -> TypeId;
    }

    impl<T> Any for T {
        fn type_id(&self) -> TypeId {
            TypeId::of::<T>()
        }
    }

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

    impl crate::fmt::Debug for dyn Any {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("Any { .. }")
        }
    }

    impl crate::fmt::Debug for crate::boxed::Box<dyn Any> {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("Any { .. }")
        }
    }

    pub const fn type_name<T>() -> &str {
        ""
    }

    pub const fn type_name_of_val<T>(_val: &T) -> &str {
        ""
    }
}

pub mod thread {
    use crate::option::Option;
    use crate::result::Result as CoreResult;
    use crate::string::String;
    use crate::time::Duration;

    pub type Result<T> = CoreResult<T, crate::boxed::Box<dyn crate::any::Any>>;

    #[cfg(target_os = "macos")]
    type __PthreadKey = usize;
    #[cfg(not(target_os = "macos"))]
    type __PthreadKey = u32;

    #[cfg(not(target_os = "windows"))]
    extern "C" {
        fn usleep(usec: u32) -> i32;
        fn sched_yield() -> i32;
        fn sysconf(name: i32) -> isize;
        fn pthread_self() -> u64;
        fn pthread_key_create(key: *mut __PthreadKey, dtor: extern "C" fn(*mut u8)) -> i32;
        fn pthread_getspecific(key: __PthreadKey) -> *mut u8;
        fn pthread_setspecific(key: __PthreadKey, val: *const u8) -> i32;
        fn pthread_attr_init(attr: *mut u8) -> i32;
        fn pthread_attr_destroy(attr: *mut u8) -> i32;
        fn pthread_attr_setstacksize(attr: *mut u8, stacksize: usize) -> i32;
        fn pthread_create(
            thread: *mut u64,
            attr: *const u8,
            start_routine: extern "C" fn(*mut u8) -> *mut u8,
            arg: *mut u8,
        ) -> i32;
        fn pthread_join(thread: u64, retval: *mut *mut u8) -> i32;
        fn pthread_detach(thread: u64) -> i32;
    }
    #[cfg(target_os = "windows")]
    #[link(name = "kernel32")]
    extern "system" {
        fn Sleep(dwMilliseconds: u32);
        fn SwitchToThread() -> i32;
        fn GetCurrentThreadId() -> u32;
        fn GetSystemInfo(lpSystemInfo: *mut u8);
        fn FlsAlloc(lpCallback: extern "system" fn(*mut u8)) -> u32;
        fn FlsGetValue(dwFlsIndex: u32) -> *mut u8;
        fn FlsSetValue(dwFlsIndex: u32, lpFlsData: *mut u8) -> i32;
        fn CreateThread(
            lpThreadAttributes: *mut u8,
            dwStackSize: usize,
            lpStartAddress: extern "system" fn(*mut u8) -> u32,
            lpParameter: *mut u8,
            dwCreationFlags: u32,
            lpThreadId: *mut u32,
        ) -> *mut u8;
        fn WaitForSingleObject(hHandle: *mut u8, dwMilliseconds: u32) -> u32;
        fn CloseHandle(hObject: *mut u8) -> i32;
    }

    static __MT_ACTIVE: crate::sync::atomic::AtomicBool =
        crate::sync::atomic::AtomicBool::new(false);
    static __MT_MAIN_TID: crate::sync::atomic::AtomicU64 =
        crate::sync::atomic::AtomicU64::new(0);

    #[inline]
    fn __current_os_tid() -> u64 {
        #[cfg(target_os = "windows")]
        { unsafe { GetCurrentThreadId() as u64 } }
        #[cfg(not(target_os = "windows"))]
        { unsafe { pthread_self() } }
    }

    #[inline]
    fn __mark_multithreaded() {
        if !__MT_ACTIVE.load(crate::sync::atomic::Ordering::Acquire) {
            let me = __current_os_tid();
            let _ = __MT_MAIN_TID.compare_exchange(
                0,
                me,
                crate::sync::atomic::Ordering::AcqRel,
                crate::sync::atomic::Ordering::Relaxed,
            );
            __MT_ACTIVE.store(true, crate::sync::atomic::Ordering::Release);
        }
    }

    pub struct __TlsCell {
        pub main_slot: crate::sync::atomic::AtomicUsize,
        pub key_state: crate::sync::atomic::AtomicU32,
        pub key_val: crate::sync::atomic::AtomicUsize,
    }

    impl __TlsCell {
        pub const fn new() -> __TlsCell {
            __TlsCell {
                main_slot: crate::sync::atomic::AtomicUsize::new(0),
                key_state: crate::sync::atomic::AtomicU32::new(0),
                key_val: crate::sync::atomic::AtomicUsize::new(0),
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    extern "C" fn __tls_dtor<T>(raw: *mut u8) {
        if (raw as usize) != 0 {
            let _b: crate::boxed::Box<T> = unsafe { crate::boxed::Box::from_raw(raw as *mut T) };
        }
    }
    #[cfg(target_os = "windows")]
    extern "system" fn __tls_dtor_win<T>(raw: *mut u8) {
        if (raw as usize) != 0 {
            let _b: crate::boxed::Box<T> = unsafe { crate::boxed::Box::from_raw(raw as *mut T) };
        }
    }

    #[cold]
    #[inline(never)]
    fn __tls_init_single<T>(cell: &__TlsCell, init: fn() -> T) -> *const T {
        let raw = crate::boxed::Box::into_raw(crate::boxed::Box::new(init())) as usize;
        cell.main_slot
            .store(raw, crate::sync::atomic::Ordering::Relaxed);
        raw as *const T
    }

    #[cold]
    #[inline(never)]
    fn __tls_get_or_init_mt_slow<T>(cell: &__TlsCell, init: fn() -> T) -> *const T {
        if cell.key_state.load(crate::sync::atomic::Ordering::Acquire) != 2 {
            if cell
                .key_state
                .compare_exchange(
                    0,
                    1,
                    crate::sync::atomic::Ordering::AcqRel,
                    crate::sync::atomic::Ordering::Acquire,
                )
                .is_ok()
            {
                #[cfg(not(target_os = "windows"))]
                let key_u: usize = {
                    let mut key: __PthreadKey = 0;
                    let dtor: extern "C" fn(*mut u8) = __tls_dtor::<T>;
                    unsafe { let _ = pthread_key_create(&mut key as *mut __PthreadKey, dtor); }
                    key as usize
                };
                #[cfg(target_os = "windows")]
                let key_u: usize = {
                    let dtor: extern "system" fn(*mut u8) = __tls_dtor_win::<T>;
                    (unsafe { FlsAlloc(dtor) }) as usize
                };
                cell.key_val
                    .store(key_u, crate::sync::atomic::Ordering::Release);
                cell.key_state
                    .store(2, crate::sync::atomic::Ordering::Release);
            } else {
                while cell.key_state.load(crate::sync::atomic::Ordering::Acquire) != 2 {
                    crate::hint::spin_loop();
                }
            }
        }
        let key_u = cell.key_val.load(crate::sync::atomic::Ordering::Relaxed);
        #[cfg(not(target_os = "windows"))]
        let cur = unsafe { pthread_getspecific(key_u as __PthreadKey) };
        #[cfg(target_os = "windows")]
        let cur = unsafe { FlsGetValue(key_u as u32) };
        if (cur as usize) != 0 {
            return cur as *const T;
        }
        let raw: *mut u8 = if __current_os_tid()
            == __MT_MAIN_TID.load(crate::sync::atomic::Ordering::Acquire)
        {
            let adopted = cell
                .main_slot
                .swap(0, crate::sync::atomic::Ordering::AcqRel);
            if adopted != 0 {
                adopted as *mut u8
            } else {
                crate::boxed::Box::into_raw(crate::boxed::Box::new(init())) as *mut u8
            }
        } else {
            crate::boxed::Box::into_raw(crate::boxed::Box::new(init())) as *mut u8
        };
        #[cfg(not(target_os = "windows"))]
        unsafe { let _ = pthread_setspecific(key_u as __PthreadKey, raw as *const u8); }
        #[cfg(target_os = "windows")]
        unsafe { let _ = FlsSetValue(key_u as u32, raw); }
        raw as *const T
    }

    #[inline]
    pub fn __tls_get_or_init<T>(cell: &__TlsCell, init: fn() -> T) -> *const T {
        if !__MT_ACTIVE.load(crate::sync::atomic::Ordering::Relaxed) {
            let p = cell.main_slot.load(crate::sync::atomic::Ordering::Relaxed);
            if p != 0 {
                return p as *const T;
            }
            return __tls_init_single(cell, init);
        }
        if cell.key_state.load(crate::sync::atomic::Ordering::Acquire) == 2 {
            let key_u = cell.key_val.load(crate::sync::atomic::Ordering::Relaxed);
            #[cfg(not(target_os = "windows"))]
            let cur = unsafe { pthread_getspecific(key_u as __PthreadKey) };
            #[cfg(target_os = "windows")]
            let cur = unsafe { FlsGetValue(key_u as u32) };
            if (cur as usize) != 0 {
                return cur as *const T;
            }
        }
        __tls_get_or_init_mt_slow(cell, init)
    }

    pub fn available_parallelism() -> crate::io::Result<crate::num::NonZeroUsize> {
        #[cfg(target_os = "windows")]
        {
            let mut si = [0u8; 48];
            unsafe { GetSystemInfo(si.as_mut_ptr()); }
            let n = u32::from_le_bytes([si[32], si[33], si[34], si[35]]) as usize;
            let count = if n > 0 { n } else { 1usize };
            return CoreResult::Ok(crate::num::NonZeroUsize::new(count).unwrap());
        }
        #[cfg(not(target_os = "windows"))]
        {
            #[cfg(target_os = "macos")]
            let sc_name: i32 = 58;
            #[cfg(not(target_os = "macos"))]
            let sc_name: i32 = 84;
            let n = unsafe { sysconf(sc_name) };
            let count: usize = if n > 0 { n as usize } else { 1usize };
            CoreResult::Ok(crate::num::NonZeroUsize::new(count).unwrap())
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct AccessError;

    pub struct LocalKey<T> {
        pub __get: fn() -> *const T,
    }

    impl<T> LocalKey<T> {
        #[inline]
        pub fn with<F: FnOnce(&T) -> R, R>(&self, f: F) -> R {
            unsafe { f(&*(self.__get)()) }
        }
        #[inline]
        pub fn try_with<F: FnOnce(&T) -> R, R>(&self, f: F) -> CoreResult<R, AccessError> {
            CoreResult::Ok(self.with(f))
        }
    }

    impl<T> LocalKey<crate::cell::Cell<T>> {
        #[inline]
        pub fn get(&self) -> T {
            self.with(|c| c.get())
        }
        #[inline]
        pub fn set(&self, value: T) {
            self.with(|c| c.set(value));
        }
        #[inline]
        pub fn replace(&self, value: T) -> T {
            self.with(|c| c.replace(value))
        }
        #[inline]
        pub fn take(&self) -> T
        where
            T: crate::default::Default,
        {
            self.with(|c| c.take())
        }
    }

    impl<T> LocalKey<crate::cell::RefCell<T>> {
        #[inline]
        pub fn with_borrow<F: FnOnce(&T) -> R, R>(&self, f: F) -> R {
            self.with(|c| f(&*c.borrow()))
        }
        #[inline]
        pub fn with_borrow_mut<F: FnOnce(&mut T) -> R, R>(&self, f: F) -> R {
            self.with(|c| f(&mut *c.borrow_mut()))
        }
        #[inline]
        pub fn replace(&self, value: T) -> T {
            self.with(|c| c.replace(value))
        }
        #[inline]
        pub fn take(&self) -> T
        where
            T: crate::default::Default,
        {
            self.with(|c| c.take())
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Hash, Debug)]
    pub struct ThreadId(u64);
    impl ThreadId {
        #[inline]
        pub fn as_u64(&self) -> crate::num::NonZeroU64 {
            let v = if self.0 == 0 { 1 } else { self.0 };
            unsafe { crate::num::NonZeroU64::new_unchecked(v) }
        }
    }

    #[derive(Clone, Debug)]
    pub struct Thread {
        id: ThreadId,
        name: Option<String>,
    }
    impl Thread {
        pub fn id(&self) -> ThreadId { self.id }
        pub fn name(&self) -> Option<&str> {
            match &self.name {
                Option::Some(s) => Option::Some(s.as_str()),
                Option::None => Option::None,
            }
        }
        pub fn unpark(&self) {}
    }

    static __NEXT_THREAD_ID: crate::sync::atomic::AtomicU64 =
        crate::sync::atomic::AtomicU64::new(2);
    static __CURRENT_THREAD: __TlsCell = __TlsCell::new();

    fn __next_thread_id() -> ThreadId {
        ThreadId(__NEXT_THREAD_ID.fetch_add(1, crate::sync::atomic::Ordering::Relaxed))
    }

    fn __default_current_thread() -> crate::cell::RefCell<Thread> {
        let is_main = if !__MT_ACTIVE.load(crate::sync::atomic::Ordering::Relaxed) {
            true
        } else {
            __current_os_tid() == __MT_MAIN_TID.load(crate::sync::atomic::Ordering::Acquire)
        };
        let th = if is_main {
            Thread { id: ThreadId(1), name: Option::Some(String::from("main")) }
        } else {
            Thread { id: __next_thread_id(), name: Option::None }
        };
        crate::cell::RefCell::new(th)
    }

    fn __set_current_thread(th: Thread) {
        let cell = unsafe { &*__tls_get_or_init(&__CURRENT_THREAD, __default_current_thread) };
        *cell.borrow_mut() = th;
    }

    struct __ThreadState<F, T> {
        func: Option<F>,
        result: Option<Result<T>>,
        thread: Thread,
        detach_state: crate::sync::atomic::AtomicU8,
    }

    #[cfg(not(target_os = "windows"))]
    extern "C" fn __thread_entry<F: FnOnce() -> T, T>(arg: *mut u8) -> *mut u8 {
        let state = unsafe { &mut *(arg as *mut __ThreadState<F, T>) };
        __set_current_thread(state.thread.clone());
        if let Option::Some(f) = state.func.take() {
            state.result = Option::Some(crate::panic::catch_unwind(f));
        }
        if state
            .detach_state
            .swap(2, crate::sync::atomic::Ordering::AcqRel)
            == 1
        {
            let _drop_box: crate::boxed::Box<__ThreadState<F, T>> = unsafe {
                crate::boxed::Box::from_raw(arg as *mut __ThreadState<F, T>)
            };
        }
        0 as *mut u8
    }

    #[cfg(target_os = "windows")]
    extern "system" fn __thread_entry_win<F: FnOnce() -> T, T>(arg: *mut u8) -> u32 {
        let state = unsafe { &mut *(arg as *mut __ThreadState<F, T>) };
        __set_current_thread(state.thread.clone());
        if let Option::Some(f) = state.func.take() {
            state.result = Option::Some(crate::panic::catch_unwind(f));
        }
        if state
            .detach_state
            .swap(2, crate::sync::atomic::Ordering::AcqRel)
            == 1
        {
            let _drop_box: crate::boxed::Box<__ThreadState<F, T>> = unsafe {
                crate::boxed::Box::from_raw(arg as *mut __ThreadState<F, T>)
            };
        }
        0
    }

    fn __os_join(tid: u64) {
        #[cfg(target_os = "windows")]
        unsafe {
            let h = tid as usize as *mut u8;
            if (h as usize) != 0 {
                let _ = WaitForSingleObject(h, 0xFFFF_FFFFu32);
                let _ = CloseHandle(h);
            }
        }
        #[cfg(not(target_os = "windows"))]
        unsafe {
            let mut rv: *mut u8 = 0 as *mut u8;
            let _ = pthread_join(tid, &mut rv as *mut *mut u8);
        }
    }

    fn __os_detach(tid: u64) {
        #[cfg(target_os = "windows")]
        unsafe {
            let h = tid as usize as *mut u8;
            if (h as usize) != 0 {
                let _ = CloseHandle(h);
            }
        }
        #[cfg(not(target_os = "windows"))]
        unsafe {
            let _ = pthread_detach(tid);
        }
    }

    fn __thread_detach<F, T>(tid: u64, raw: *mut u8) {
        __os_detach(tid);
        let state = unsafe { &*(raw as *const __ThreadState<F, T>) };
        if state
            .detach_state
            .swap(1, crate::sync::atomic::Ordering::AcqRel)
            == 2
        {
            let _drop_box: crate::boxed::Box<__ThreadState<F, T>> = unsafe {
                crate::boxed::Box::from_raw(raw as *mut __ThreadState<F, T>)
            };
        }
    }

    fn __thread_take<F, T>(tid: u64, raw: *mut u8) -> Result<T> {
        __os_join(tid);
        let mut b: crate::boxed::Box<__ThreadState<F, T>> = unsafe {
            crate::boxed::Box::from_raw(raw as *mut __ThreadState<F, T>)
        };
        b.result.take().unwrap()
    }

    fn __os_spawn_raw<F: FnOnce() -> T, T>(sz: usize, raw: *mut u8) -> crate::io::Result<u64> {
        #[cfg(target_os = "windows")]
        {
            let entry: extern "system" fn(*mut u8) -> u32 = __thread_entry_win::<F, T>;
            let mut tid_out: u32 = 0;
            let h = unsafe {
                CreateThread(
                    0 as *mut u8,
                    sz,
                    entry,
                    raw,
                    0,
                    &mut tid_out as *mut u32,
                )
            };
            if (h as usize) == 0 {
                return CoreResult::Err(crate::io::Error::last_os_error());
            }
            return CoreResult::Ok(h as usize as u64);
        }
        #[cfg(not(target_os = "windows"))]
        {
            let mut attr: [u64; 16] = [0u64; 16];
            let rc_init = unsafe { pthread_attr_init(attr.as_mut_ptr() as *mut u8) };
            if rc_init != 0 {
                return CoreResult::Err(crate::io::Error::from_raw_os_error(rc_init));
            }
            let rc_sz = unsafe { pthread_attr_setstacksize(attr.as_mut_ptr() as *mut u8, sz) };
            if rc_sz != 0 {
                unsafe { let _ = pthread_attr_destroy(attr.as_mut_ptr() as *mut u8); }
                return CoreResult::Err(crate::io::Error::from_raw_os_error(rc_sz));
            }
            let mut tid: u64 = 0;
            let entry: extern "C" fn(*mut u8) -> *mut u8 = __thread_entry::<F, T>;
            let rc_cr = unsafe {
                pthread_create(
                    &mut tid as *mut u64,
                    attr.as_ptr() as *const u8,
                    entry,
                    raw,
                )
            };
            unsafe { let _ = pthread_attr_destroy(attr.as_mut_ptr() as *mut u8); }
            if rc_cr != 0 {
                return CoreResult::Err(crate::io::Error::from_raw_os_error(rc_cr));
            }
            CoreResult::Ok(tid)
        }
    }

    fn __thread_take_state<F, T>(raw: *mut u8) -> Result<T> {
        let mut b: crate::boxed::Box<__ThreadState<F, T>> = unsafe {
            crate::boxed::Box::from_raw(raw as *mut __ThreadState<F, T>)
        };
        b.result.take().unwrap()
    }

    fn __thread_drop_state<F, T>(raw: *mut u8) {
        if (raw as usize) != 0 {
            let _b: crate::boxed::Box<__ThreadState<F, T>> = unsafe {
                crate::boxed::Box::from_raw(raw as *mut __ThreadState<F, T>)
            };
        }
    }

    struct __ScopedTask {
        tid: u64,
        joined: crate::sync::atomic::AtomicBool,
        raw_state: *mut u8,
        drop_fn: fn(*mut u8),
        thread: Thread,
    }

    pub struct JoinHandle<T> {
        val: Option<T>,
        tid: u64,
        raw_state: *mut u8,
        take_fn: Option<fn(u64, *mut u8) -> Result<T>>,
        detach_fn: Option<fn(u64, *mut u8)>,
        thread: Thread,
    }
    impl<T> JoinHandle<T> {
        pub fn join(mut self) -> Result<T> {
            let _ = self.detach_fn.take();
            if let Option::Some(take) = self.take_fn.take() {
                return take(self.tid, self.raw_state);
            }
            CoreResult::Ok(self.val.take().unwrap())
        }
        pub fn is_finished(&self) -> bool { self.take_fn.is_none() }
        pub fn thread(&self) -> &Thread { &self.thread }
    }
    impl<T> crate::ops::Drop for JoinHandle<T> {
        fn drop(&mut self) {
            if let Option::Some(detach) = self.detach_fn.take() {
                let _ = self.take_fn.take();
                detach(self.tid, self.raw_state);
            }
        }
    }

    pub fn spawn<F: FnOnce() -> T, T>(f: F) -> JoinHandle<T> {
        Builder::new().spawn(f).unwrap()
    }

    pub struct Builder {
        name: Option<String>,
        stack_size: usize,
    }
    impl Builder {
        pub fn new() -> Builder { Builder { name: Option::None, stack_size: 0 } }
        pub fn name(mut self, name: String) -> Builder { self.name = Option::Some(name); self }
        pub fn stack_size(mut self, size: usize) -> Builder { self.stack_size = size; self }
        pub fn spawn<F: FnOnce() -> T, T>(self, f: F) -> crate::io::Result<JoinHandle<T>> {
            __mark_multithreaded();
            let req_stack: usize = if self.stack_size == 0 {
                8usize * 1024usize * 1024usize
            } else {
                self.stack_size
            };
            let min_stack: usize = 65536;
            let sz: usize = if req_stack < min_stack {
                min_stack
            } else {
                (req_stack + 16383) & !16383usize
            };
            let thread = Thread { id: __next_thread_id(), name: self.name };
            let boxed = crate::boxed::Box::new(__ThreadState::<F, T> {
                func: Option::Some(f),
                result: Option::None,
                thread: thread.clone(),
                detach_state: crate::sync::atomic::AtomicU8::new(0),
            });
            let raw = crate::boxed::Box::into_raw(boxed) as *mut u8;
            let tid = match __os_spawn_raw::<F, T>(sz, raw) {
                CoreResult::Ok(t) => t,
                CoreResult::Err(e) => {
                    let _drop_back: crate::boxed::Box<__ThreadState<F, T>> = unsafe {
                        crate::boxed::Box::from_raw(raw as *mut __ThreadState<F, T>)
                    };
                    return CoreResult::Err(e);
                }
            };
            let take: fn(u64, *mut u8) -> Result<T> = __thread_take::<F, T>;
            let detach: fn(u64, *mut u8) = __thread_detach::<F, T>;
            CoreResult::Ok(JoinHandle {
                val: Option::None,
                tid,
                raw_state: raw,
                take_fn: Option::Some(take),
                detach_fn: Option::Some(detach),
                thread,
            })
        }
        pub fn spawn_scoped<F: FnOnce() -> T, T>(
            self,
            scope: &Scope,
            f: F,
        ) -> crate::io::Result<ScopedJoinHandle<T>> {
            __mark_multithreaded();
            let req_stack: usize = if self.stack_size == 0 {
                16usize * 1024usize * 1024usize
            } else {
                self.stack_size
            };
            let min_stack: usize = 65536;
            let sz: usize = if req_stack < min_stack {
                min_stack
            } else {
                (req_stack + 16383) & !16383usize
            };
            let thread = Thread { id: __next_thread_id(), name: self.name };
            let boxed = crate::boxed::Box::new(__ThreadState::<F, T> {
                func: Option::Some(f),
                result: Option::None,
                thread: thread.clone(),
                detach_state: crate::sync::atomic::AtomicU8::new(0),
            });
            let raw = crate::boxed::Box::into_raw(boxed) as *mut u8;
            let tid = match __os_spawn_raw::<F, T>(sz, raw) {
                CoreResult::Ok(t) => t,
                CoreResult::Err(e) => {
                    let _drop_back: crate::boxed::Box<__ThreadState<F, T>> = unsafe {
                        crate::boxed::Box::from_raw(raw as *mut __ThreadState<F, T>)
                    };
                    return CoreResult::Err(e);
                }
            };
            let drop_fn: fn(*mut u8) = __thread_drop_state::<F, T>;
            let take_fn: fn(*mut u8) -> Result<T> = __thread_take_state::<F, T>;
            let task = crate::boxed::Box::into_raw(crate::boxed::Box::new(__ScopedTask {
                tid,
                joined: crate::sync::atomic::AtomicBool::new(false),
                raw_state: raw,
                drop_fn,
                thread,
            }));
            {
                let mut g = scope.tasks.lock().unwrap();
                g.push(task);
            }
            CoreResult::Ok(ScopedJoinHandle { task, take_fn })
        }
    }

    pub struct ScopedJoinHandle<T> {
        task: *mut __ScopedTask,
        take_fn: fn(*mut u8) -> Result<T>,
    }
    impl<T> ScopedJoinHandle<T> {
        pub fn join(self) -> Result<T> {
            unsafe {
                let t = &mut *self.task;
                if !t.joined.swap(true, crate::sync::atomic::Ordering::AcqRel) {
                    __os_join(t.tid);
                }
                let raw = t.raw_state;
                t.raw_state = 0 as *mut u8;
                (self.take_fn)(raw)
            }
        }
        pub fn is_finished(&self) -> bool {
            unsafe { (*self.task).joined.load(crate::sync::atomic::Ordering::Acquire) }
        }
        pub fn thread(&self) -> &Thread { unsafe { &(*self.task).thread } }
    }

    pub struct Scope {
        tasks: crate::sync::Mutex<crate::vec::Vec<*mut __ScopedTask>>,
    }
    impl Scope {
        pub fn spawn<F: FnOnce() -> T, T>(&self, f: F) -> ScopedJoinHandle<T> {
            Builder::new().spawn_scoped(self, f).unwrap()
        }
    }

    pub fn scope<F: FnOnce(&Scope) -> T, T>(f: F) -> T {
        let s = Scope {
            tasks: crate::sync::Mutex::new(crate::vec::Vec::new()),
        };
        let ret = f(&s);
        loop {
            let mut batch: crate::vec::Vec<*mut __ScopedTask> = crate::vec::Vec::new();
            {
                let mut g = s.tasks.lock().unwrap();
                crate::mem::swap(&mut *g, &mut batch);
            }
            if batch.is_empty() {
                break;
            }
            let mut i: usize = 0;
            while i < batch.len() {
                let tp = batch[i];
                unsafe {
                    let t = &mut *tp;
                    if !t.joined.swap(true, crate::sync::atomic::Ordering::AcqRel) {
                        __os_join(t.tid);
                        if (t.raw_state as usize) != 0 {
                            let raw = t.raw_state;
                            t.raw_state = 0 as *mut u8;
                            (t.drop_fn)(raw);
                        }
                    }
                    let _box_task = crate::boxed::Box::from_raw(tp);
                }
                i += 1;
            }
        }
        ret
    }

    pub fn current() -> Thread {
        let cell = unsafe { &*__tls_get_or_init(&__CURRENT_THREAD, __default_current_thread) };
        cell.borrow().clone()
    }
    pub fn panicking() -> bool { false }
    pub fn yield_now() {
        #[cfg(target_os = "windows")]
        unsafe { let _ = SwitchToThread(); }
        #[cfg(not(target_os = "windows"))]
        unsafe { let _ = sched_yield(); }
    }
    pub fn park() {}
    pub fn park_timeout(dur: Duration) {
        sleep(dur);
    }
    pub fn sleep(dur: Duration) {
        #[cfg(target_os = "windows")]
        {
            let mut ms = dur.as_secs().saturating_mul(1000).saturating_add((dur.subsec_nanos() / 1_000_000) as u64);
            if ms == 0 && (dur.as_secs() > 0 || dur.subsec_nanos() > 0) {
                ms = 1;
            }
            if ms > 0 {
                let clamped = if ms > (u32::MAX as u64) { u32::MAX } else { ms as u32 };
                unsafe { Sleep(clamped); }
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let us = (dur.as_secs() * 1_000_000) + ((dur.subsec_nanos() / 1_000) as u64);
            if us > 0 {
                let clamped = if us > (u32::MAX as u64) { u32::MAX } else { us as u32 };
                unsafe { let _ = usleep(clamped); }
            }
        }
    }
    pub fn sleep_ms(ms: u32) {
        sleep(Duration::from_millis(ms as u64));
    }
}

pub mod panic {
    pub trait UnwindSafe {}
    pub trait RefUnwindSafe {}
    impl<T> UnwindSafe for T {}
    impl<T> RefUnwindSafe for T {}

    #[derive(Copy, Clone, Default, Debug)]
    #[repr(transparent)]
    pub struct AssertUnwindSafe<T>(pub T);

    impl<T> crate::ops::Deref for AssertUnwindSafe<T> {
        type Target = T;
        fn deref(&self) -> &T { &self.0 }
    }
    impl<T> crate::ops::DerefMut for AssertUnwindSafe<T> {
        fn deref_mut(&mut self) -> &mut T { &mut self.0 }
    }
    impl<F: crate::future::Future> crate::future::Future for AssertUnwindSafe<F> {
        type Output = F::Output;
        fn poll(self: crate::pin::Pin<&mut Self>, cx: &mut crate::task::Context) -> crate::task::Poll<F::Output> {
            unsafe { crate::pin::Pin::new_unchecked(&mut self.get_unchecked_mut().0) }.poll(cx)
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
    pub struct Location {
        file_: &str,
        line_: u32,
        col_: u32,
    }
    #[cfg(any(unix, windows))]
    static __BADC_CALLER_LOC_CELL: crate::thread::__TlsCell = crate::thread::__TlsCell::new();

    #[cfg(any(unix, windows))]
    fn __badc_caller_loc_init() -> crate::cell::Cell<*const Location> {
        crate::cell::Cell::new(core::ptr::null())
    }

    #[cfg(any(unix, windows))]
    #[inline]
    pub fn __badc_caller_loc_swap(loc: *const Location) -> *const Location {
        let cell = unsafe {
            &*crate::thread::__tls_get_or_init(&__BADC_CALLER_LOC_CELL, __badc_caller_loc_init)
        };
        let prev = cell.get();
        cell.set(loc);
        prev
    }

    #[cfg(any(unix, windows))]
    #[inline]
    pub fn __badc_caller_loc_get(fallback: &'static Location) -> &'static Location {
        let cell = unsafe {
            &*crate::thread::__tls_get_or_init(&__BADC_CALLER_LOC_CELL, __badc_caller_loc_init)
        };
        let ptr = cell.get();
        if ptr.is_null() {
            fallback
        } else {
            unsafe { &*ptr }
        }
    }

    #[cfg(not(any(unix, windows)))]
    #[inline]
    pub fn __badc_caller_loc_swap(_loc: *const Location) -> *const Location {
        core::ptr::null()
    }

    #[cfg(not(any(unix, windows)))]
    #[inline]
    pub fn __badc_caller_loc_get(fallback: &'static Location) -> &'static Location {
        fallback
    }

    impl Location {
        pub const fn caller() -> &Location {
            static LOC: Location = Location { file_: "<unknown>", line_: 0, col_: 0 };
            &LOC
        }
        pub const fn file(&self) -> &str { self.file_ }
        pub const fn line(&self) -> u32 { self.line_ }
        pub const fn column(&self) -> u32 { self.col_ }
    }
    impl crate::fmt::Display for Location {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            write!(f, "{}:{}:{}", self.file_, self.line_, self.col_)
        }
    }

    #[cfg(any(unix, windows))]
    #[repr(C, align(16))]
    struct __CatchFrame {
        jmp: [u64; 64],
        prev: *mut __CatchFrame,
        payload: crate::option::Option<crate::boxed::Box<dyn crate::any::Any>>,
    }
    #[cfg(any(unix, windows))]
    static __BADC_CATCH_CELL: crate::thread::__TlsCell = crate::thread::__TlsCell::new();

    #[cfg(any(unix, windows))]
    fn __badc_catch_init() -> crate::cell::Cell<*mut __CatchFrame> {
        crate::cell::Cell::new(core::ptr::null_mut())
    }

    #[cfg(any(unix, windows))]
    #[inline]
    fn __badc_catch_slot() -> &'static crate::cell::Cell<*mut __CatchFrame> {
        unsafe { &*crate::thread::__tls_get_or_init(&__BADC_CATCH_CELL, __badc_catch_init) }
    }

    #[cfg(unix)]
    unsafe extern "C" {
        fn _setjmp(env: *mut u8) -> i32;
        fn _longjmp(env: *mut u8, val: i32) -> !;
    }
    #[cfg(all(windows, target_arch = "x86_64"))]
    unsafe extern "C" {
        fn setjmp(env: *mut u8, frame: *mut u8) -> i32;
        fn longjmp(env: *mut u8, val: i32) -> !;
    }
    #[cfg(all(windows, target_arch = "aarch64"))]
    unsafe extern "C" {
        fn __c5_aarch64_setjmp(env: *mut u8) -> i32;
        fn __c5_aarch64_longjmp(env: *mut u8, val: i32) -> !;
    }

    #[cfg(any(unix, windows))]
    #[inline(never)]
    pub unsafe fn __badc_try_unwind() {
        let frame = __badc_catch_slot().get();
        if !frame.is_null() {
            #[cfg(unix)]
            unsafe {
                _longjmp(frame as *mut u8, 1);
            }
            #[cfg(all(windows, target_arch = "x86_64"))]
            unsafe {
                let env = (((frame as usize) + 15usize) & !15usize) as *mut u8;
                longjmp(env, 1);
            }
            #[cfg(all(windows, target_arch = "aarch64"))]
            unsafe {
                __c5_aarch64_longjmp(frame as *mut u8, 1);
            }
        }
    }

    #[cfg(any(unix, windows))]
    #[inline(never)]
    pub fn catch_unwind<F: FnOnce() -> R, R>(f: F) -> crate::result::Result<R, crate::boxed::Box<dyn crate::any::Any>> {
        let _keep: unsafe fn() = __badc_try_unwind;
        let _ = _keep;
        unsafe {
            let saved_loc = __badc_caller_loc_swap(core::ptr::null());
            let slot = __badc_catch_slot();
            let mut frame = __CatchFrame {
                jmp: [0u64; 64],
                prev: slot.get(),
                payload: crate::option::Option::None,
            };
            let frame_ptr = &mut frame as *mut __CatchFrame;
            slot.set(frame_ptr);
            #[cfg(unix)]
            let jumped = _setjmp(frame_ptr as *mut u8);
            #[cfg(all(windows, target_arch = "x86_64"))]
            let jumped = setjmp(
                (((frame_ptr as usize) + 15usize) & !15usize) as *mut u8,
                core::ptr::null_mut(),
            );
            #[cfg(all(windows, target_arch = "aarch64"))]
            let jumped = __c5_aarch64_setjmp(frame_ptr as *mut u8);
            if jumped == 0 {
                let res = f();
                __badc_catch_slot().set((*frame_ptr).prev);
                let _ = __badc_caller_loc_swap(saved_loc);
                crate::result::Result::Ok(res)
            } else {
                let _ = __badc_caller_loc_swap(saved_loc);
                let slot2 = __badc_catch_slot();
                let cur = slot2.get();
                if !cur.is_null() {
                    slot2.set((*cur).prev);
                    if let crate::option::Option::Some(p) = (*cur).payload.take() {
                        return crate::result::Result::Err(p);
                    }
                }
                crate::result::Result::Err(crate::boxed::Box::new(()))
            }
        }
    }
    #[cfg(not(any(unix, windows)))]
    pub fn catch_unwind<F: FnOnce() -> R, R>(f: F) -> crate::result::Result<R, crate::boxed::Box<dyn crate::any::Any>> {
        crate::result::Result::Ok(f())
    }
    pub fn resume_unwind(payload: crate::boxed::Box<dyn crate::any::Any>) -> ! {
        #[cfg(any(unix, windows))]
        unsafe {
            let frame = __badc_catch_slot().get();
            if !frame.is_null() {
                (*frame).payload = crate::option::Option::Some(payload);
                __badc_try_unwind();
            } else {
                let _ = payload;
            }
        }
        #[cfg(not(any(unix, windows)))]
        let _ = payload;
        panic!("resume_unwind")
    }
    pub fn panic_any<M>(msg: M) -> ! {
        #[cfg(any(unix, windows))]
        unsafe {
            let frame = __badc_catch_slot().get();
            if !frame.is_null() {
                let b: crate::boxed::Box<dyn crate::any::Any> = crate::boxed::Box::new(msg);
                (*frame).payload = crate::option::Option::Some(b);
                __badc_try_unwind();
            } else {
                let _ = msg;
            }
        }
        #[cfg(not(any(unix, windows)))]
        let _ = msg;
        panic!("panic_any")
    }
    pub struct PanicHookInfo {
        pub __msg: &'static str,
    }
    impl PanicHookInfo {
        pub fn location(&self) -> crate::option::Option<&Location> {
            crate::option::Option::None
        }
        pub fn can_unwind(&self) -> bool {
            true
        }
        pub fn message(&self) -> &'static str {
            if self.__msg.is_empty() { "panicked" } else { self.__msg }
        }
        pub fn payload(&self) -> &dyn crate::any::Any {
            &self.__msg
        }
        pub fn payload_as_str(&self) -> crate::option::Option<&str> {
            if self.__msg.is_empty() {
                crate::option::Option::None
            } else {
                crate::option::Option::Some(self.__msg)
            }
        }
    }
    impl crate::fmt::Display for PanicHookInfo {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            if self.__msg.is_empty() {
                f.write_str("panicked")
            } else {
                f.write_str(self.__msg)
            }
        }
    }
    impl crate::fmt::Debug for PanicHookInfo {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("PanicHookInfo(")?;
            if self.__msg.is_empty() {
                f.write_str("panicked")?;
            } else {
                f.write_str(self.__msg)?;
            }
            f.write_str(")")
        }
    }
    pub type PanicInfo = PanicHookInfo;

    pub fn set_hook(_hook: crate::boxed::Box<dyn Fn(&PanicHookInfo)>) {}
    pub fn take_hook() -> crate::boxed::Box<dyn Fn(&PanicHookInfo)> {
        crate::boxed::Box::new(|_: &PanicHookInfo| {})
    }
    pub fn update_hook<F>(_hook_fn: F) {}
    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub enum BacktraceStyle {
        Short,
        Full,
        Off,
    }
    pub fn set_backtrace_style(_style: BacktraceStyle) {}
    pub fn get_backtrace_style() -> crate::option::Option<BacktraceStyle> {
        crate::option::Option::None
    }
}

pub mod net {
    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct AddrParseError;
    impl crate::fmt::Display for AddrParseError {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("invalid IP or socket address syntax")
        }
    }
    impl crate::error::Error for AddrParseError {}

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
    pub struct Ipv4Addr {
        octets: [u8; 4],
    }
    impl Ipv4Addr {
        pub const LOCALHOST: Ipv4Addr = Ipv4Addr { octets: [127, 0, 0, 1] };
        pub const UNSPECIFIED: Ipv4Addr = Ipv4Addr { octets: [0, 0, 0, 0] };
        pub const BROADCAST: Ipv4Addr = Ipv4Addr { octets: [255, 255, 255, 255] };
        pub const fn new(a: u8, b: u8, c: u8, d: u8) -> Ipv4Addr { Ipv4Addr { octets: [a, b, c, d] } }
        pub const fn from_octets(octets: [u8; 4]) -> Ipv4Addr { Ipv4Addr { octets } }
        pub const fn octets(&self) -> [u8; 4] { self.octets }
        pub const fn to_bits(self) -> u32 { u32::from_be_bytes(self.octets) }
        pub const fn from_bits(bits: u32) -> Ipv4Addr { Ipv4Addr { octets: bits.to_be_bytes() } }
        pub const fn is_loopback(&self) -> bool { self.octets[0] == 127 }
        pub const fn is_unspecified(&self) -> bool {
            self.octets[0] == 0 && self.octets[1] == 0 && self.octets[2] == 0 && self.octets[3] == 0
        }
        pub const fn is_private(&self) -> bool {
            self.octets[0] == 10
                || (self.octets[0] == 172 && self.octets[1] >= 16 && self.octets[1] <= 31)
                || (self.octets[0] == 192 && self.octets[1] == 168)
        }
        pub const fn is_multicast(&self) -> bool { self.octets[0] >= 224 && self.octets[0] <= 239 }
        pub const fn is_broadcast(&self) -> bool {
            self.octets[0] == 255 && self.octets[1] == 255 && self.octets[2] == 255 && self.octets[3] == 255
        }
        pub const fn is_link_local(&self) -> bool {
            self.octets[0] == 169 && self.octets[1] == 254
        }
        pub const fn to_ipv6_mapped(&self) -> Ipv6Addr {
            Ipv6Addr {
                octets: [0,0,0,0,0,0,0,0,0,0,0xff,0xff,self.octets[0],self.octets[1],self.octets[2],self.octets[3]],
            }
        }
        pub const fn to_ipv6_compatible(&self) -> Ipv6Addr {
            Ipv6Addr {
                octets: [0,0,0,0,0,0,0,0,0,0,0,0,self.octets[0],self.octets[1],self.octets[2],self.octets[3]],
            }
        }
    }
    impl crate::str::FromStr for Ipv4Addr {
        type Err = AddrParseError;
        fn from_str(s: &str) -> crate::result::Result<Ipv4Addr, AddrParseError> {
            let mut octets = [0u8; 4];
            let mut idx: usize = 0;
            let mut it = s.split('.');
            while let crate::option::Option::Some(part) = it.next() {
                if idx >= 4 || part.is_empty() {
                    return crate::result::Result::Err(AddrParseError);
                }
                match part.parse::<u8>() {
                    crate::result::Result::Ok(b) => octets[idx] = b,
                    crate::result::Result::Err(_) => return crate::result::Result::Err(AddrParseError),
                }
                idx += 1;
            }
            if idx != 4 {
                return crate::result::Result::Err(AddrParseError);
            }
            crate::result::Result::Ok(Ipv4Addr { octets })
        }
    }
    impl crate::fmt::Display for Ipv4Addr {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            write!(f, "{}.{}.{}.{}", self.octets[0], self.octets[1], self.octets[2], self.octets[3])
        }
    }
    impl crate::convert::From<[u8; 4]> for Ipv4Addr {
        fn from(octets: [u8; 4]) -> Ipv4Addr { Ipv4Addr { octets } }
    }
    impl crate::convert::From<u32> for Ipv4Addr {
        fn from(ip: u32) -> Ipv4Addr { Ipv4Addr { octets: ip.to_be_bytes() } }
    }
    impl crate::convert::From<Ipv4Addr> for u32 {
        fn from(ip: Ipv4Addr) -> u32 { ip.to_bits() }
    }

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
    pub struct Ipv6Addr {
        octets: [u8; 16],
    }
    impl Ipv6Addr {
        pub const LOCALHOST: Ipv6Addr = Ipv6Addr { octets: [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,1] };
        pub const UNSPECIFIED: Ipv6Addr = Ipv6Addr { octets: [0; 16] };
        pub const fn new(a: u16, b: u16, c: u16, d: u16, e: u16, f: u16, g: u16, h: u16) -> Ipv6Addr {
            Ipv6Addr {
                octets: [
                    (a >> 8) as u8, a as u8, (b >> 8) as u8, b as u8,
                    (c >> 8) as u8, c as u8, (d >> 8) as u8, d as u8,
                    (e >> 8) as u8, e as u8, (f >> 8) as u8, f as u8,
                    (g >> 8) as u8, g as u8, (h >> 8) as u8, h as u8,
                ],
            }
        }
        pub const fn from_octets(octets: [u8; 16]) -> Ipv6Addr { Ipv6Addr { octets } }
        pub const fn from_segments(segments: [u16; 8]) -> Ipv6Addr {
            Ipv6Addr::new(
                segments[0], segments[1], segments[2], segments[3],
                segments[4], segments[5], segments[6], segments[7],
            )
        }
        pub const fn octets(&self) -> [u8; 16] { self.octets }
        pub const fn to_bits(self) -> u128 { u128::from_be_bytes(self.octets) }
        pub const fn from_bits(bits: u128) -> Ipv6Addr { Ipv6Addr { octets: bits.to_be_bytes() } }
        pub const fn is_unspecified(&self) -> bool { self.to_bits() == 0 }
        pub const fn is_loopback(&self) -> bool { self.to_bits() == 1 }
        pub const fn is_multicast(&self) -> bool { self.octets[0] == 0xff }
        pub const fn is_unique_local(&self) -> bool { (self.octets[0] & 0xfe) == 0xfc }
        pub const fn is_unicast_link_local(&self) -> bool {
            self.octets[0] == 0xfe && (self.octets[1] & 0xc0) == 0x80
        }
        pub const fn is_unicast_global(&self) -> bool {
            !self.is_multicast()
                && !self.is_loopback()
                && !self.is_unspecified()
                && !self.is_unicast_link_local()
                && !self.is_unique_local()
        }
        pub const fn to_ipv4_mapped(&self) -> crate::option::Option<Ipv4Addr> {
            let s = self.segments();
            if s[0] == 0 && s[1] == 0 && s[2] == 0 && s[3] == 0 && s[4] == 0 && s[5] == 0xffff {
                crate::option::Option::Some(Ipv4Addr::new(self.octets[12], self.octets[13], self.octets[14], self.octets[15]))
            } else {
                crate::option::Option::None
            }
        }
        pub const fn to_ipv4(&self) -> crate::option::Option<Ipv4Addr> {
            let s = self.segments();
            if s[0] == 0 && s[1] == 0 && s[2] == 0 && s[3] == 0 && s[4] == 0 && (s[5] == 0 || s[5] == 0xffff) {
                crate::option::Option::Some(Ipv4Addr::new(self.octets[12], self.octets[13], self.octets[14], self.octets[15]))
            } else {
                crate::option::Option::None
            }
        }
    }
    impl crate::fmt::Display for Ipv6Addr {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            let s = self.segments();
            write!(f, "{:x}:{:x}:{:x}:{:x}:{:x}:{:x}:{:x}:{:x}", s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7])
        }
    }
    impl crate::str::FromStr for Ipv6Addr {
        type Err = AddrParseError;
        fn from_str(s: &str) -> crate::result::Result<Ipv6Addr, AddrParseError> {
            if s == "::1" {
                return crate::result::Result::Ok(Ipv6Addr::LOCALHOST);
            }
            if s == "::" {
                return crate::result::Result::Ok(Ipv6Addr::UNSPECIFIED);
            }
            let mut segs = [0u16; 8];
            if let crate::option::Option::Some((left, right)) = s.split_once("::") {
                let mut lparts: crate::vec::Vec<u16> = crate::vec::Vec::new();
                if !left.is_empty() {
                    let mut it = left.split(':');
                    while let crate::option::Option::Some(p) = it.next() {
                        match u16::from_str_radix(p, 16) {
                            crate::result::Result::Ok(v) => lparts.push(v),
                            crate::result::Result::Err(_) => return crate::result::Result::Err(AddrParseError),
                        }
                    }
                }
                let mut rparts: crate::vec::Vec<u16> = crate::vec::Vec::new();
                if !right.is_empty() {
                    let mut it = right.split(':');
                    while let crate::option::Option::Some(p) = it.next() {
                        match u16::from_str_radix(p, 16) {
                            crate::result::Result::Ok(v) => rparts.push(v),
                            crate::result::Result::Err(_) => return crate::result::Result::Err(AddrParseError),
                        }
                    }
                }
                if lparts.len() + rparts.len() > 8 {
                    return crate::result::Result::Err(AddrParseError);
                }
                let mut i: usize = 0;
                while i < lparts.len() { segs[i] = lparts[i]; i += 1; }
                let rstart = 8 - rparts.len();
                let mut j: usize = 0;
                while j < rparts.len() { segs[rstart + j] = rparts[j]; j += 1; }
                return crate::result::Result::Ok(Ipv6Addr::new(segs[0], segs[1], segs[2], segs[3], segs[4], segs[5], segs[6], segs[7]));
            }
            let mut idx: usize = 0;
            let mut it = s.split(':');
            while let crate::option::Option::Some(p) = it.next() {
                if idx >= 8 { return crate::result::Result::Err(AddrParseError); }
                match u16::from_str_radix(p, 16) {
                    crate::result::Result::Ok(v) => segs[idx] = v,
                    crate::result::Result::Err(_) => return crate::result::Result::Err(AddrParseError),
                }
                idx += 1;
            }
            if idx != 8 { return crate::result::Result::Err(AddrParseError); }
            crate::result::Result::Ok(Ipv6Addr::new(segs[0], segs[1], segs[2], segs[3], segs[4], segs[5], segs[6], segs[7]))
        }
    }
    impl crate::convert::From<[u8; 16]> for Ipv6Addr {
        fn from(octets: [u8; 16]) -> Ipv6Addr { Ipv6Addr { octets } }
    }
    impl crate::convert::From<[u16; 8]> for Ipv6Addr {
        fn from(segments: [u16; 8]) -> Ipv6Addr { Ipv6Addr::from_segments(segments) }
    }
    impl crate::convert::From<u128> for Ipv6Addr {
        fn from(ip: u128) -> Ipv6Addr { Ipv6Addr { octets: ip.to_be_bytes() } }
    }
    impl Ipv6Addr {
        pub const fn segments(&self) -> [u16; 8] {
            [
                ((self.octets[0] as u16) << 8) | (self.octets[1] as u16),
                ((self.octets[2] as u16) << 8) | (self.octets[3] as u16),
                ((self.octets[4] as u16) << 8) | (self.octets[5] as u16),
                ((self.octets[6] as u16) << 8) | (self.octets[7] as u16),
                ((self.octets[8] as u16) << 8) | (self.octets[9] as u16),
                ((self.octets[10] as u16) << 8) | (self.octets[11] as u16),
                ((self.octets[12] as u16) << 8) | (self.octets[13] as u16),
                ((self.octets[14] as u16) << 8) | (self.octets[15] as u16),
            ]
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
    pub enum IpAddr {
        V4(Ipv4Addr),
        V6(Ipv6Addr),
    }
    impl IpAddr {
        pub const fn is_ipv4(&self) -> bool { matches!(self, IpAddr::V4(_)) }
        pub const fn is_ipv6(&self) -> bool { matches!(self, IpAddr::V6(_)) }
        pub const fn is_unspecified(&self) -> bool {
            match self {
                IpAddr::V4(a) => a.is_unspecified(),
                IpAddr::V6(a) => a.is_unspecified(),
            }
        }
        pub const fn is_loopback(&self) -> bool {
            match self {
                IpAddr::V4(a) => a.is_loopback(),
                IpAddr::V6(a) => a.is_loopback(),
            }
        }
        pub const fn is_multicast(&self) -> bool {
            match self {
                IpAddr::V4(a) => a.is_multicast(),
                IpAddr::V6(a) => a.is_multicast(),
            }
        }
    }
    impl crate::fmt::Display for IpAddr {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            match self {
                IpAddr::V4(a) => crate::fmt::Display::fmt(a, f),
                IpAddr::V6(a) => crate::fmt::Display::fmt(a, f),
            }
        }
    }
    impl crate::str::FromStr for IpAddr {
        type Err = AddrParseError;
        fn from_str(s: &str) -> crate::result::Result<IpAddr, AddrParseError> {
            if let crate::result::Result::Ok(v4) = <Ipv4Addr as crate::str::FromStr>::from_str(s) {
                return crate::result::Result::Ok(IpAddr::V4(v4));
            }
            match <Ipv6Addr as crate::str::FromStr>::from_str(s) {
                crate::result::Result::Ok(v6) => crate::result::Result::Ok(IpAddr::V6(v6)),
                crate::result::Result::Err(e) => crate::result::Result::Err(e),
            }
        }
    }
    impl crate::convert::From<Ipv4Addr> for IpAddr {
        fn from(v4: Ipv4Addr) -> IpAddr { IpAddr::V4(v4) }
    }
    impl crate::convert::From<Ipv6Addr> for IpAddr {
        fn from(v6: Ipv6Addr) -> IpAddr { IpAddr::V6(v6) }
    }
    impl crate::convert::From<[u8; 4]> for IpAddr {
        fn from(octets: [u8; 4]) -> IpAddr { IpAddr::V4(Ipv4Addr::from(octets)) }
    }
    impl crate::convert::From<[u8; 16]> for IpAddr {
        fn from(octets: [u8; 16]) -> IpAddr { IpAddr::V6(Ipv6Addr::from(octets)) }
    }
    impl crate::convert::From<[u16; 8]> for IpAddr {
        fn from(segments: [u16; 8]) -> IpAddr { IpAddr::V6(Ipv6Addr::from(segments)) }
    }

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
    pub struct SocketAddrV4 {
        ip: Ipv4Addr,
        port: u16,
    }
    impl SocketAddrV4 {
        pub const fn new(ip: Ipv4Addr, port: u16) -> SocketAddrV4 { SocketAddrV4 { ip, port } }
        pub const fn ip(&self) -> &Ipv4Addr { &self.ip }
        pub const fn port(&self) -> u16 { self.port }
    }

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
    pub struct SocketAddrV6 {
        ip: Ipv6Addr,
        port: u16,
        flowinfo: u32,
        scope_id: u32,
    }
    impl SocketAddrV6 {
        pub const fn new(ip: Ipv6Addr, port: u16, flowinfo: u32, scope_id: u32) -> SocketAddrV6 {
            SocketAddrV6 { ip, port, flowinfo, scope_id }
        }
        pub const fn ip(&self) -> &Ipv6Addr { &self.ip }
        pub const fn port(&self) -> u16 { self.port }
        pub const fn flowinfo(&self) -> u32 { self.flowinfo }
        pub const fn scope_id(&self) -> u32 { self.scope_id }
    }

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
    pub enum SocketAddr {
        V4(SocketAddrV4),
        V6(SocketAddrV6),
    }
    impl SocketAddr {
        pub const fn new(ip: IpAddr, port: u16) -> SocketAddr {
            match ip {
                IpAddr::V4(v4) => SocketAddr::V4(SocketAddrV4::new(v4, port)),
                IpAddr::V6(v6) => SocketAddr::V6(SocketAddrV6::new(v6, port, 0, 0)),
            }
        }
        pub const fn ip(&self) -> IpAddr {
            match self {
                SocketAddr::V4(a) => IpAddr::V4(*a.ip()),
                SocketAddr::V6(a) => IpAddr::V6(*a.ip()),
            }
        }
        pub fn set_ip(&mut self, new_ip: IpAddr) {
            let p = self.port();
            *self = SocketAddr::new(new_ip, p);
        }
        pub fn set_port(&mut self, new_port: u16) {
            match self {
                SocketAddr::V4(a) => a.port = new_port,
                SocketAddr::V6(a) => a.port = new_port,
            }
        }
        pub const fn is_ipv4(&self) -> bool { matches!(self, SocketAddr::V4(_)) }
        pub const fn is_ipv6(&self) -> bool { matches!(self, SocketAddr::V6(_)) }
        pub const fn port(&self) -> u16 {
            match self {
                SocketAddr::V4(a) => a.port(),
                SocketAddr::V6(a) => a.port(),
            }
        }
    }
    impl crate::fmt::Display for SocketAddrV4 {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            write!(f, "{}:{}", self.ip, self.port)
        }
    }
    impl crate::fmt::Display for SocketAddrV6 {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            write!(f, "[{}]:{}", self.ip, self.port)
        }
    }
    impl crate::fmt::Display for SocketAddr {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            match self {
                SocketAddr::V4(a) => crate::fmt::Display::fmt(a, f),
                SocketAddr::V6(a) => crate::fmt::Display::fmt(a, f),
            }
        }
    }
    impl crate::str::FromStr for SocketAddrV4 {
        type Err = AddrParseError;
        fn from_str(s: &str) -> crate::result::Result<SocketAddrV4, AddrParseError> {
            let crate::option::Option::Some((host, port_s)) = s.rsplit_once(':') else {
                return crate::result::Result::Err(AddrParseError);
            };
            let ip = <Ipv4Addr as crate::str::FromStr>::from_str(host)?;
            match port_s.parse::<u16>() {
                crate::result::Result::Ok(port) => crate::result::Result::Ok(SocketAddrV4::new(ip, port)),
                crate::result::Result::Err(_) => crate::result::Result::Err(AddrParseError),
            }
        }
    }
    impl crate::str::FromStr for SocketAddrV6 {
        type Err = AddrParseError;
        fn from_str(s: &str) -> crate::result::Result<SocketAddrV6, AddrParseError> {
            if !s.starts_with('[') {
                return crate::result::Result::Err(AddrParseError);
            }
            let crate::option::Option::Some((inner, port_s)) = s[1..].split_once("]:") else {
                return crate::result::Result::Err(AddrParseError);
            };
            let ip = <Ipv6Addr as crate::str::FromStr>::from_str(inner)?;
            match port_s.parse::<u16>() {
                crate::result::Result::Ok(port) => crate::result::Result::Ok(SocketAddrV6::new(ip, port, 0, 0)),
                crate::result::Result::Err(_) => crate::result::Result::Err(AddrParseError),
            }
        }
    }
    impl crate::str::FromStr for SocketAddr {
        type Err = AddrParseError;
        fn from_str(s: &str) -> crate::result::Result<SocketAddr, AddrParseError> {
            if let crate::result::Result::Ok(v4) = <SocketAddrV4 as crate::str::FromStr>::from_str(s) {
                return crate::result::Result::Ok(SocketAddr::V4(v4));
            }
            match <SocketAddrV6 as crate::str::FromStr>::from_str(s) {
                crate::result::Result::Ok(v6) => crate::result::Result::Ok(SocketAddr::V6(v6)),
                crate::result::Result::Err(e) => crate::result::Result::Err(e),
            }
        }
    }
    impl crate::convert::From<SocketAddrV4> for SocketAddr {
        fn from(v4: SocketAddrV4) -> SocketAddr { SocketAddr::V4(v4) }
    }
    impl crate::convert::From<SocketAddrV6> for SocketAddr {
        fn from(v6: SocketAddrV6) -> SocketAddr { SocketAddr::V6(v6) }
    }
    impl crate::convert::From<([u8; 4], u16)> for SocketAddr {
        fn from(p: ([u8; 4], u16)) -> SocketAddr {
            SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::from(p.0), p.1))
        }
    }
    impl crate::convert::From<([u16; 8], u16)> for SocketAddr {
        fn from(p: ([u16; 8], u16)) -> SocketAddr {
            SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::from(p.0), p.1, 0, 0))
        }
    }
    impl crate::convert::From<(Ipv4Addr, u16)> for SocketAddr {
        fn from(p: (Ipv4Addr, u16)) -> SocketAddr {
            SocketAddr::V4(SocketAddrV4::new(p.0, p.1))
        }
    }
    impl crate::convert::From<(Ipv6Addr, u16)> for SocketAddr {
        fn from(p: (Ipv6Addr, u16)) -> SocketAddr {
            SocketAddr::V6(SocketAddrV6::new(p.0, p.1, 0, 0))
        }
    }
    impl crate::convert::From<(IpAddr, u16)> for SocketAddr {
        fn from(p: (IpAddr, u16)) -> SocketAddr {
            SocketAddr::new(p.0, p.1)
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub enum Shutdown {
        Read,
        Write,
        Both,
    }

    pub trait ToSocketAddrs {
        type Iter: crate::iter::Iterator<Item = SocketAddr>;
        fn to_socket_addrs(&self) -> crate::io::Result<Self::Iter>;
    }
    impl ToSocketAddrs for SocketAddr {
        type Iter = crate::vec::IntoIter<SocketAddr>;
        fn to_socket_addrs(&self) -> crate::io::Result<crate::vec::IntoIter<SocketAddr>> {
            let mut v: crate::vec::Vec<SocketAddr> = crate::vec::Vec::new();
            v.push(*self);
            crate::result::Result::Ok(v.into_iter())
        }
    }
    impl ToSocketAddrs for SocketAddrV4 {
        type Iter = crate::vec::IntoIter<SocketAddr>;
        fn to_socket_addrs(&self) -> crate::io::Result<crate::vec::IntoIter<SocketAddr>> {
            SocketAddr::V4(*self).to_socket_addrs()
        }
    }
    impl ToSocketAddrs for SocketAddrV6 {
        type Iter = crate::vec::IntoIter<SocketAddr>;
        fn to_socket_addrs(&self) -> crate::io::Result<crate::vec::IntoIter<SocketAddr>> {
            SocketAddr::V6(*self).to_socket_addrs()
        }
    }
    impl ToSocketAddrs for (IpAddr, u16) {
        type Iter = crate::vec::IntoIter<SocketAddr>;
        fn to_socket_addrs(&self) -> crate::io::Result<crate::vec::IntoIter<SocketAddr>> {
            SocketAddr::new(self.0, self.1).to_socket_addrs()
        }
    }
    impl ToSocketAddrs for (Ipv4Addr, u16) {
        type Iter = crate::vec::IntoIter<SocketAddr>;
        fn to_socket_addrs(&self) -> crate::io::Result<crate::vec::IntoIter<SocketAddr>> {
            SocketAddr::V4(SocketAddrV4::new(self.0, self.1)).to_socket_addrs()
        }
    }
    impl ToSocketAddrs for (Ipv6Addr, u16) {
        type Iter = crate::vec::IntoIter<SocketAddr>;
        fn to_socket_addrs(&self) -> crate::io::Result<crate::vec::IntoIter<SocketAddr>> {
            SocketAddr::V6(SocketAddrV6::new(self.0, self.1, 0, 0)).to_socket_addrs()
        }
    }
    impl ToSocketAddrs for (&str, u16) {
        type Iter = crate::vec::IntoIter<SocketAddr>;
        fn to_socket_addrs(&self) -> crate::io::Result<crate::vec::IntoIter<SocketAddr>> {
            if self.0 == "localhost" {
                return SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, self.1)).to_socket_addrs();
            }
            match <IpAddr as crate::str::FromStr>::from_str(self.0) {
                crate::result::Result::Ok(ip) => SocketAddr::new(ip, self.1).to_socket_addrs(),
                crate::result::Result::Err(_) => crate::result::Result::Err(crate::io::Error::from(crate::io::ErrorKind::InvalidInput)),
            }
        }
    }
    impl ToSocketAddrs for str {
        type Iter = crate::vec::IntoIter<SocketAddr>;
        fn to_socket_addrs(&self) -> crate::io::Result<crate::vec::IntoIter<SocketAddr>> {
            match <SocketAddr as crate::str::FromStr>::from_str(self) {
                crate::result::Result::Ok(a) => a.to_socket_addrs(),
                crate::result::Result::Err(_) => crate::result::Result::Err(crate::io::Error::from(crate::io::ErrorKind::InvalidInput)),
            }
        }
    }
    impl ToSocketAddrs for &str {
        type Iter = crate::vec::IntoIter<SocketAddr>;
        fn to_socket_addrs(&self) -> crate::io::Result<crate::vec::IntoIter<SocketAddr>> {
            (*self).to_socket_addrs()
        }
    }
    impl ToSocketAddrs for crate::string::String {
        type Iter = crate::vec::IntoIter<SocketAddr>;
        fn to_socket_addrs(&self) -> crate::io::Result<crate::vec::IntoIter<SocketAddr>> {
            self.as_str().to_socket_addrs()
        }
    }
    impl ToSocketAddrs for &[SocketAddr] {
        type Iter = crate::vec::IntoIter<SocketAddr>;
        fn to_socket_addrs(&self) -> crate::io::Result<crate::vec::IntoIter<SocketAddr>> {
            crate::result::Result::Ok(self.to_vec().into_iter())
        }
    }
    impl<T: ToSocketAddrs + ?Sized> ToSocketAddrs for &T {
        type Iter = T::Iter;
        fn to_socket_addrs(&self) -> crate::io::Result<T::Iter> {
            (**self).to_socket_addrs()
        }
    }

    #[cfg(not(windows))]
    extern "C" {
        fn socket(domain: i32, ty: i32, protocol: i32) -> i32;
        fn bind(fd: i32, addr: *const u8, addrlen: u32) -> i32;
        fn listen(fd: i32, backlog: i32) -> i32;
        fn accept(fd: i32, addr: *mut u8, addrlen: *mut u32) -> i32;
        fn connect(fd: i32, addr: *const u8, addrlen: u32) -> i32;
        fn read(fd: i32, buf: *mut u8, count: usize) -> isize;
        fn write(fd: i32, buf: *const u8, count: usize) -> isize;
        fn recv(fd: i32, buf: *mut u8, len: usize, flags: i32) -> isize;
        fn send(fd: i32, buf: *const u8, len: usize, flags: i32) -> isize;
        fn recvfrom(fd: i32, buf: *mut u8, len: usize, flags: i32, addr: *mut u8, addrlen: *mut u32) -> isize;
        fn sendto(fd: i32, buf: *const u8, len: usize, flags: i32, addr: *const u8, addrlen: u32) -> isize;
        fn getsockname(fd: i32, addr: *mut u8, addrlen: *mut u32) -> i32;
        fn getpeername(fd: i32, addr: *mut u8, addrlen: *mut u32) -> i32;
        fn setsockopt(fd: i32, level: i32, optname: i32, optval: *const u8, optlen: u32) -> i32;
        fn shutdown(fd: i32, how: i32) -> i32;
        fn close(fd: i32) -> i32;
        fn dup(fd: i32) -> i32;
        fn fcntl(fd: i32, cmd: i32, ...) -> i32;
    }
    #[cfg(windows)]
    #[link(name = "ws2_32")]
    extern "system" {
        fn WSAStartup(wVersionRequested: u16, lpWSAData: *mut u8) -> i32;
        fn WSAGetLastError() -> i32;
        #[link_name = "socket"]
        fn wsa_socket(domain: i32, ty: i32, protocol: i32) -> usize;
        #[link_name = "bind"]
        fn wsa_bind(s: usize, addr: *const u8, addrlen: i32) -> i32;
        #[link_name = "listen"]
        fn wsa_listen(s: usize, backlog: i32) -> i32;
        #[link_name = "accept"]
        fn wsa_accept(s: usize, addr: *mut u8, addrlen: *mut i32) -> usize;
        #[link_name = "connect"]
        fn wsa_connect(s: usize, addr: *const u8, addrlen: i32) -> i32;
        #[link_name = "recv"]
        fn wsa_recv(s: usize, buf: *mut u8, len: i32, flags: i32) -> i32;
        #[link_name = "send"]
        fn wsa_send(s: usize, buf: *const u8, len: i32, flags: i32) -> i32;
        #[link_name = "recvfrom"]
        fn wsa_recvfrom(s: usize, buf: *mut u8, len: i32, flags: i32, addr: *mut u8, addrlen: *mut i32) -> i32;
        #[link_name = "sendto"]
        fn wsa_sendto(s: usize, buf: *const u8, len: i32, flags: i32, addr: *const u8, addrlen: i32) -> i32;
        #[link_name = "getsockname"]
        fn wsa_getsockname(s: usize, addr: *mut u8, addrlen: *mut i32) -> i32;
        #[link_name = "getpeername"]
        fn wsa_getpeername(s: usize, addr: *mut u8, addrlen: *mut i32) -> i32;
        #[link_name = "setsockopt"]
        fn wsa_setsockopt(s: usize, level: i32, optname: i32, optval: *const u8, optlen: i32) -> i32;
        #[link_name = "shutdown"]
        fn wsa_shutdown(s: usize, how: i32) -> i32;
        fn closesocket(s: usize) -> i32;
        fn ioctlsocket(s: usize, cmd: i32, argp: *mut u32) -> i32;
        fn WSADuplicateSocketW(s: usize, dwProcessId: u32, lpProtocolInfo: *mut u8) -> i32;
        fn WSASocketW(af: i32, ty: i32, protocol: i32, lpProtocolInfo: *mut u8, g: u32, dwFlags: u32) -> usize;
    }
    #[cfg(windows)]
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcessId() -> u32;
    }

    #[cfg(windows)]
    static __WSA_INIT: crate::sync::atomic::AtomicBool = crate::sync::atomic::AtomicBool::new(false);
    #[cfg(windows)]
    fn __wsa_ensure_init() {
        if !__WSA_INIT.load(crate::sync::atomic::Ordering::Acquire) {
            let mut data = [0u8; 408];
            let _ = unsafe { WSAStartup(0x0202u16, data.as_mut_ptr()) };
            __WSA_INIT.store(true, crate::sync::atomic::Ordering::Release);
        }
    }

    #[cfg(windows)]
    type RawNetSock = usize;
    #[cfg(not(windows))]
    type RawNetSock = i32;

    #[cfg(windows)]
    const INVALID_NET_SOCK: RawNetSock = !0usize;
    #[cfg(not(windows))]
    const INVALID_NET_SOCK: RawNetSock = -1i32;

    fn net_last_error() -> crate::io::Error {
        #[cfg(windows)]
        { crate::io::Error::from_raw_os_error(unsafe { WSAGetLastError() }) }
        #[cfg(not(windows))]
        { crate::io::Error::last_os_error() }
    }

    fn net_open(fam: i32, ty: i32, proto: i32) -> RawNetSock {
        #[cfg(windows)]
        { __wsa_ensure_init(); unsafe { wsa_socket(fam, ty, proto) } }
        #[cfg(not(windows))]
        { unsafe { socket(fam, ty, proto) } }
    }
    fn net_is_valid(s: RawNetSock) -> bool {
        #[cfg(windows)]
        { s != !0usize }
        #[cfg(not(windows))]
        { s >= 0 }
    }
    fn net_close(s: RawNetSock) {
        #[cfg(windows)]
        unsafe { let _ = closesocket(s); }
        #[cfg(not(windows))]
        unsafe { let _ = close(s); }
    }
    fn net_bind(s: RawNetSock, addr: *const u8, len: u32) -> i32 {
        #[cfg(windows)]
        { unsafe { wsa_bind(s, addr, len as i32) } }
        #[cfg(not(windows))]
        { unsafe { bind(s, addr, len) } }
    }
    fn net_listen(s: RawNetSock, backlog: i32) -> i32 {
        #[cfg(windows)]
        { unsafe { wsa_listen(s, backlog) } }
        #[cfg(not(windows))]
        { unsafe { listen(s, backlog) } }
    }
    fn net_accept(s: RawNetSock, addr: *mut u8, len: &mut u32) -> RawNetSock {
        #[cfg(windows)]
        {
            let mut l: i32 = *len as i32;
            let r = unsafe { wsa_accept(s, addr, &mut l as *mut i32) };
            *len = l as u32;
            r
        }
        #[cfg(not(windows))]
        { unsafe { accept(s, addr, len as *mut u32) } }
    }
    fn net_connect(s: RawNetSock, addr: *const u8, len: u32) -> i32 {
        #[cfg(windows)]
        { unsafe { wsa_connect(s, addr, len as i32) } }
        #[cfg(not(windows))]
        { unsafe { connect(s, addr, len) } }
    }
    fn net_recv(s: RawNetSock, buf: *mut u8, len: usize, flags: i32) -> isize {
        #[cfg(windows)]
        {
            let n = if len > 0x7FFF_FFFFusize { 0x7FFF_FFFFi32 } else { len as i32 };
            unsafe { wsa_recv(s, buf, n, flags) as isize }
        }
        #[cfg(not(windows))]
        { unsafe { recv(s, buf, len, flags) } }
    }
    fn net_send(s: RawNetSock, buf: *const u8, len: usize, flags: i32) -> isize {
        #[cfg(windows)]
        {
            let n = if len > 0x7FFF_FFFFusize { 0x7FFF_FFFFi32 } else { len as i32 };
            unsafe { wsa_send(s, buf, n, flags) as isize }
        }
        #[cfg(not(windows))]
        { unsafe { send(s, buf, len, flags) } }
    }
    fn net_recvfrom(s: RawNetSock, buf: *mut u8, len: usize, flags: i32, addr: *mut u8, alen: &mut u32) -> isize {
        #[cfg(windows)]
        {
            let n = if len > 0x7FFF_FFFFusize { 0x7FFF_FFFFi32 } else { len as i32 };
            let mut l: i32 = *alen as i32;
            let r = unsafe { wsa_recvfrom(s, buf, n, flags, addr, &mut l as *mut i32) as isize };
            *alen = l as u32;
            r
        }
        #[cfg(not(windows))]
        { unsafe { recvfrom(s, buf, len, flags, addr, alen as *mut u32) } }
    }
    fn net_sendto(s: RawNetSock, buf: *const u8, len: usize, flags: i32, addr: *const u8, alen: u32) -> isize {
        #[cfg(windows)]
        {
            let n = if len > 0x7FFF_FFFFusize { 0x7FFF_FFFFi32 } else { len as i32 };
            unsafe { wsa_sendto(s, buf, n, flags, addr, alen as i32) as isize }
        }
        #[cfg(not(windows))]
        { unsafe { sendto(s, buf, len, flags, addr, alen) } }
    }
    fn net_getsockname(s: RawNetSock, addr: *mut u8, len: &mut u32) -> i32 {
        #[cfg(windows)]
        {
            let mut l: i32 = *len as i32;
            let r = unsafe { wsa_getsockname(s, addr, &mut l as *mut i32) };
            *len = l as u32;
            r
        }
        #[cfg(not(windows))]
        { unsafe { getsockname(s, addr, len as *mut u32) } }
    }
    fn net_getpeername(s: RawNetSock, addr: *mut u8, len: &mut u32) -> i32 {
        #[cfg(windows)]
        {
            let mut l: i32 = *len as i32;
            let r = unsafe { wsa_getpeername(s, addr, &mut l as *mut i32) };
            *len = l as u32;
            r
        }
        #[cfg(not(windows))]
        { unsafe { getpeername(s, addr, len as *mut u32) } }
    }
    fn net_setsockopt(s: RawNetSock, level: i32, optname: i32, optval: *const u8, optlen: u32) -> i32 {
        #[cfg(windows)]
        { unsafe { wsa_setsockopt(s, level, optname, optval, optlen as i32) } }
        #[cfg(not(windows))]
        { unsafe { setsockopt(s, level, optname, optval, optlen) } }
    }
    fn net_shutdown(s: RawNetSock, how: i32) -> i32 {
        #[cfg(windows)]
        { unsafe { wsa_shutdown(s, how) } }
        #[cfg(not(windows))]
        { unsafe { shutdown(s, how) } }
    }
    fn net_dup(s: RawNetSock) -> crate::io::Result<RawNetSock> {
        #[cfg(windows)]
        {
            let mut info = [0u8; 628];
            let pid = unsafe { GetCurrentProcessId() };
            if unsafe { WSADuplicateSocketW(s, pid, info.as_mut_ptr()) } != 0 {
                return crate::result::Result::Err(net_last_error());
            }
            let ns = unsafe { WSASocketW(-1, -1, -1, info.as_mut_ptr(), 0, 1) };
            if ns == !0usize {
                crate::result::Result::Err(net_last_error())
            } else {
                crate::result::Result::Ok(ns)
            }
        }
        #[cfg(not(windows))]
        {
            let n = unsafe { dup(s) };
            if n < 0 { crate::result::Result::Err(net_last_error()) } else { crate::result::Result::Ok(n) }
        }
    }

    #[cfg(target_os = "macos")]
    const AF_INET6_VAL: i32 = 30;
    #[cfg(target_os = "windows")]
    const AF_INET6_VAL: i32 = 23;
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    const AF_INET6_VAL: i32 = 10;

    #[cfg(target_os = "macos")]
    const O_NONBLOCK_NET: i32 = 0x0004;
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    const O_NONBLOCK_NET: i32 = 0x0800;

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    const SOL_SOCKET_VAL: i32 = 0xffff;
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    const SOL_SOCKET_VAL: i32 = 1;

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    const SO_REUSEADDR_VAL: i32 = 4;
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    const SO_REUSEADDR_VAL: i32 = 2;

    fn set_net_nonblocking(fd: RawNetSock, nonblocking: bool) -> crate::io::Result<()> {
        #[cfg(windows)]
        {
            let mut mode: u32 = if nonblocking { 1 } else { 0 };
            if unsafe { ioctlsocket(fd, 0x8004_667Eu32 as i32, &mut mode as *mut u32) } != 0 {
                crate::result::Result::Err(net_last_error())
            } else {
                crate::result::Result::Ok(())
            }
        }
        #[cfg(not(windows))]
        {
            let flags = unsafe { fcntl(fd, 3, 0) };
            if flags < 0 {
                return crate::result::Result::Err(crate::io::Error::last_os_error());
            }
            let next = if nonblocking { flags | O_NONBLOCK_NET } else { flags & !O_NONBLOCK_NET };
            if unsafe { fcntl(fd, 4, next) } < 0 {
                crate::result::Result::Err(crate::io::Error::last_os_error())
            } else {
                crate::result::Result::Ok(())
            }
        }
    }

    fn encode_sockaddr(addr: SocketAddr) -> (i32, [u8; 28], u32) {
        let mut buf = [0u8; 28];
        match addr {
            SocketAddr::V4(v4) => {
                #[cfg(target_os = "macos")]
                { buf[0] = 16; buf[1] = 2; }
                #[cfg(not(target_os = "macos"))]
                { buf[0] = 2; buf[1] = 0; }
                let p = v4.port().to_be_bytes();
                buf[2] = p[0]; buf[3] = p[1];
                let o = v4.ip().octets();
                buf[4] = o[0]; buf[5] = o[1]; buf[6] = o[2]; buf[7] = o[3];
                (2, buf, 16)
            }
            SocketAddr::V6(v6) => {
                #[cfg(target_os = "macos")]
                { buf[0] = 28; buf[1] = AF_INET6_VAL as u8; }
                #[cfg(not(target_os = "macos"))]
                { buf[0] = AF_INET6_VAL as u8; buf[1] = 0; }
                let p = v6.port().to_be_bytes();
                buf[2] = p[0]; buf[3] = p[1];
                let fl = v6.flowinfo().to_be_bytes();
                buf[4] = fl[0]; buf[5] = fl[1]; buf[6] = fl[2]; buf[7] = fl[3];
                let o = v6.ip().octets();
                let mut i: usize = 0;
                while i < 16 { buf[8 + i] = o[i]; i += 1; }
                let sc = v6.scope_id().to_ne_bytes();
                buf[24] = sc[0]; buf[25] = sc[1]; buf[26] = sc[2]; buf[27] = sc[3];
                (AF_INET6_VAL, buf, 28)
            }
        }
    }

    fn decode_sockaddr(buf: &[u8; 28]) -> SocketAddr {
        #[cfg(target_os = "macos")]
        let fam = buf[1] as i32;
        #[cfg(not(target_os = "macos"))]
        let fam = buf[0] as i32;
        let port = u16::from_be_bytes([buf[2], buf[3]]);
        if fam == AF_INET6_VAL {
            let mut o = [0u8; 16];
            let mut i: usize = 0;
            while i < 16 { o[i] = buf[8 + i]; i += 1; }
            let flow = u32::from_be_bytes([buf[4], buf[5], buf[6], buf[7]]);
            let scope = u32::from_ne_bytes([buf[24], buf[25], buf[26], buf[27]]);
            SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::from(o), port, flow, scope))
        } else {
            SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(buf[4], buf[5], buf[6], buf[7]), port))
        }
    }

    #[derive(Debug)]
    pub struct TcpStream {
        fd: RawNetSock,
    }
    impl TcpStream {
        #[cfg(windows)]
        pub fn __as_raw_socket(&self) -> usize { self.fd }
        #[cfg(windows)]
        pub fn __into_raw_socket(mut self) -> usize { let s = self.fd; self.fd = INVALID_NET_SOCK; s }
        #[cfg(windows)]
        pub unsafe fn __from_raw_socket(sock: usize) -> TcpStream { TcpStream { fd: sock } }
        pub fn connect<A: ToSocketAddrs>(addr: A) -> crate::io::Result<TcpStream> {
            let mut it = addr.to_socket_addrs()?;
            let mut last_err = crate::io::Error::from(crate::io::ErrorKind::InvalidInput);
            while let crate::option::Option::Some(sa) = it.next() {
                let (fam, buf, len) = encode_sockaddr(sa);
                let fd = net_open(fam, 1, 0);
                if !net_is_valid(fd) {
                    last_err = net_last_error();
                    continue;
                }
                if net_connect(fd, buf.as_ptr(), len) == 0 {
                    return crate::result::Result::Ok(TcpStream { fd });
                }
                last_err = net_last_error();
                net_close(fd);
            }
            crate::result::Result::Err(last_err)
        }
        pub fn connect_timeout(addr: &SocketAddr, _timeout: crate::time::Duration) -> crate::io::Result<TcpStream> {
            TcpStream::connect(*addr)
        }
        pub fn peer_addr(&self) -> crate::io::Result<SocketAddr> {
            let mut buf = [0u8; 28];
            let mut len: u32 = 28;
            if net_getpeername(self.fd, buf.as_mut_ptr(), &mut len) < 0 {
                return crate::result::Result::Err(net_last_error());
            }
            crate::result::Result::Ok(decode_sockaddr(&buf))
        }
        pub fn local_addr(&self) -> crate::io::Result<SocketAddr> {
            let mut buf = [0u8; 28];
            let mut len: u32 = 28;
            if net_getsockname(self.fd, buf.as_mut_ptr(), &mut len) < 0 {
                return crate::result::Result::Err(net_last_error());
            }
            crate::result::Result::Ok(decode_sockaddr(&buf))
        }
        pub fn shutdown(&self, how: Shutdown) -> crate::io::Result<()> {
            let h = match how { Shutdown::Read => 0, Shutdown::Write => 1, Shutdown::Both => 2 };
            if net_shutdown(self.fd, h) < 0 {
                crate::result::Result::Err(net_last_error())
            } else {
                crate::result::Result::Ok(())
            }
        }
        pub fn try_clone(&self) -> crate::io::Result<TcpStream> {
            crate::result::Result::Ok(TcpStream { fd: net_dup(self.fd)? })
        }
        pub fn set_nodelay(&self, nodelay: bool) -> crate::io::Result<()> {
            let v: i32 = if nodelay { 1 } else { 0 };
            if net_setsockopt(self.fd, 6, 1, (&v as *const i32) as *const u8, 4) < 0 {
                crate::result::Result::Err(net_last_error())
            } else {
                crate::result::Result::Ok(())
            }
        }
        pub fn nodelay(&self) -> crate::io::Result<bool> { crate::result::Result::Ok(false) }
        pub fn set_ttl(&self, _ttl: u32) -> crate::io::Result<()> { crate::result::Result::Ok(()) }
        pub fn ttl(&self) -> crate::io::Result<u32> { crate::result::Result::Ok(64) }
        pub fn set_nonblocking(&self, nonblocking: bool) -> crate::io::Result<()> {
            set_net_nonblocking(self.fd, nonblocking)
        }
        pub fn set_read_timeout(&self, _dur: crate::option::Option<crate::time::Duration>) -> crate::io::Result<()> {
            crate::result::Result::Ok(())
        }
        pub fn set_write_timeout(&self, _dur: crate::option::Option<crate::time::Duration>) -> crate::io::Result<()> {
            crate::result::Result::Ok(())
        }
        pub fn read_timeout(&self) -> crate::io::Result<crate::option::Option<crate::time::Duration>> {
            crate::result::Result::Ok(crate::option::Option::None)
        }
        pub fn write_timeout(&self) -> crate::io::Result<crate::option::Option<crate::time::Duration>> {
            crate::result::Result::Ok(crate::option::Option::None)
        }
        pub fn peek(&self, buf: &mut [u8]) -> crate::io::Result<usize> {
            let n = net_recv(self.fd, buf.as_mut_ptr(), buf.len(), 2);
            if n < 0 { crate::result::Result::Err(net_last_error()) } else { crate::result::Result::Ok(n as usize) }
        }
        pub fn take_error(&self) -> crate::io::Result<crate::option::Option<crate::io::Error>> {
            crate::result::Result::Ok(crate::option::Option::None)
        }
    }
    impl crate::ops::Drop for TcpStream {
        fn drop(&mut self) {
            if net_is_valid(self.fd) { net_close(self.fd); self.fd = INVALID_NET_SOCK; }
        }
    }
    impl crate::io::Read for TcpStream {
        fn read(&mut self, buf: &mut [u8]) -> crate::io::Result<usize> {
            let n = net_recv(self.fd, buf.as_mut_ptr(), buf.len(), 0);
            if n < 0 { crate::result::Result::Err(net_last_error()) } else { crate::result::Result::Ok(n as usize) }
        }
    }
    impl crate::io::Read for &TcpStream {
        fn read(&mut self, buf: &mut [u8]) -> crate::io::Result<usize> {
            let n = net_recv(self.fd, buf.as_mut_ptr(), buf.len(), 0);
            if n < 0 { crate::result::Result::Err(net_last_error()) } else { crate::result::Result::Ok(n as usize) }
        }
    }
    impl crate::io::Write for TcpStream {
        fn write(&mut self, buf: &[u8]) -> crate::io::Result<usize> {
            let n = net_send(self.fd, buf.as_ptr(), buf.len(), 0);
            if n < 0 { crate::result::Result::Err(net_last_error()) } else { crate::result::Result::Ok(n as usize) }
        }
        fn flush(&mut self) -> crate::io::Result<()> { crate::result::Result::Ok(()) }
    }
    impl crate::io::Write for &TcpStream {
        fn write(&mut self, buf: &[u8]) -> crate::io::Result<usize> {
            let n = net_send(self.fd, buf.as_ptr(), buf.len(), 0);
            if n < 0 { crate::result::Result::Err(net_last_error()) } else { crate::result::Result::Ok(n as usize) }
        }
        fn flush(&mut self) -> crate::io::Result<()> { crate::result::Result::Ok(()) }
    }
    #[cfg(not(windows))]
    impl crate::os::fd::AsRawFd for TcpStream {
        fn as_raw_fd(&self) -> crate::os::fd::RawFd { self.fd }
    }
    #[cfg(not(windows))]
    impl crate::os::fd::IntoRawFd for TcpStream {
        fn into_raw_fd(mut self) -> crate::os::fd::RawFd { let fd = self.fd; self.fd = -1; fd }
    }
    #[cfg(not(windows))]
    impl crate::os::fd::FromRawFd for TcpStream {
        unsafe fn from_raw_fd(fd: crate::os::fd::RawFd) -> TcpStream { TcpStream { fd } }
    }
    #[cfg(not(windows))]
    impl crate::os::fd::AsFd for TcpStream {
        fn as_fd(&self) -> crate::os::fd::BorrowedFd<'_> { unsafe { crate::os::fd::BorrowedFd::borrow_raw(self.fd) } }
    }
    #[cfg(not(windows))]
    impl crate::convert::From<crate::os::fd::OwnedFd> for TcpStream {
        fn from(fd: crate::os::fd::OwnedFd) -> TcpStream {
            use crate::os::fd::IntoRawFd;
            TcpStream { fd: fd.into_raw_fd() }
        }
    }
    #[cfg(not(windows))]
    impl crate::convert::From<TcpStream> for crate::os::fd::OwnedFd {
        fn from(s: TcpStream) -> crate::os::fd::OwnedFd {
            use crate::os::fd::{FromRawFd, IntoRawFd};
            unsafe { crate::os::fd::OwnedFd::from_raw_fd(s.into_raw_fd()) }
        }
    }

    #[derive(Debug)]
    pub struct TcpListener {
        fd: RawNetSock,
    }
    impl TcpListener {
        #[cfg(windows)]
        pub fn __as_raw_socket(&self) -> usize { self.fd }
        #[cfg(windows)]
        pub fn __into_raw_socket(mut self) -> usize { let s = self.fd; self.fd = INVALID_NET_SOCK; s }
        #[cfg(windows)]
        pub unsafe fn __from_raw_socket(sock: usize) -> TcpListener { TcpListener { fd: sock } }
        pub fn bind<A: ToSocketAddrs>(addr: A) -> crate::io::Result<TcpListener> {
            let mut it = addr.to_socket_addrs()?;
            let mut last_err = crate::io::Error::from(crate::io::ErrorKind::InvalidInput);
            while let crate::option::Option::Some(sa) = it.next() {
                let (fam, buf, len) = encode_sockaddr(sa);
                let fd = net_open(fam, 1, 0);
                if !net_is_valid(fd) {
                    last_err = net_last_error();
                    continue;
                }
                let one: i32 = 1;
                let _ = net_setsockopt(fd, SOL_SOCKET_VAL, SO_REUSEADDR_VAL, (&one as *const i32) as *const u8, 4);
                if net_bind(fd, buf.as_ptr(), len) == 0 && net_listen(fd, 128) == 0 {
                    return crate::result::Result::Ok(TcpListener { fd });
                }
                last_err = net_last_error();
                net_close(fd);
            }
            crate::result::Result::Err(last_err)
        }
        pub fn local_addr(&self) -> crate::io::Result<SocketAddr> {
            let mut buf = [0u8; 28];
            let mut len: u32 = 28;
            if net_getsockname(self.fd, buf.as_mut_ptr(), &mut len) < 0 {
                return crate::result::Result::Err(net_last_error());
            }
            crate::result::Result::Ok(decode_sockaddr(&buf))
        }
        pub fn accept(&self) -> crate::io::Result<(TcpStream, SocketAddr)> {
            let mut buf = [0u8; 28];
            let mut len: u32 = 28;
            let cfd = net_accept(self.fd, buf.as_mut_ptr(), &mut len);
            if !net_is_valid(cfd) {
                return crate::result::Result::Err(net_last_error());
            }
            crate::result::Result::Ok((TcpStream { fd: cfd }, decode_sockaddr(&buf)))
        }
        pub fn try_clone(&self) -> crate::io::Result<TcpListener> {
            crate::result::Result::Ok(TcpListener { fd: net_dup(self.fd)? })
        }
        pub fn set_ttl(&self, _ttl: u32) -> crate::io::Result<()> { crate::result::Result::Ok(()) }
        pub fn ttl(&self) -> crate::io::Result<u32> { crate::result::Result::Ok(64) }
        pub fn set_nonblocking(&self, nonblocking: bool) -> crate::io::Result<()> {
            set_net_nonblocking(self.fd, nonblocking)
        }
        pub fn take_error(&self) -> crate::io::Result<crate::option::Option<crate::io::Error>> {
            crate::result::Result::Ok(crate::option::Option::None)
        }
    }
    impl crate::ops::Drop for TcpListener {
        fn drop(&mut self) {
            if net_is_valid(self.fd) { net_close(self.fd); self.fd = INVALID_NET_SOCK; }
        }
    }
    #[cfg(not(windows))]
    impl crate::os::fd::AsRawFd for TcpListener {
        fn as_raw_fd(&self) -> crate::os::fd::RawFd { self.fd }
    }
    #[cfg(not(windows))]
    impl crate::os::fd::IntoRawFd for TcpListener {
        fn into_raw_fd(mut self) -> crate::os::fd::RawFd { let fd = self.fd; self.fd = -1; fd }
    }
    #[cfg(not(windows))]
    impl crate::os::fd::FromRawFd for TcpListener {
        unsafe fn from_raw_fd(fd: crate::os::fd::RawFd) -> TcpListener { TcpListener { fd } }
    }
    #[cfg(not(windows))]
    impl crate::os::fd::AsFd for TcpListener {
        fn as_fd(&self) -> crate::os::fd::BorrowedFd<'_> { unsafe { crate::os::fd::BorrowedFd::borrow_raw(self.fd) } }
    }
    #[cfg(not(windows))]
    impl crate::convert::From<crate::os::fd::OwnedFd> for TcpListener {
        fn from(fd: crate::os::fd::OwnedFd) -> TcpListener {
            use crate::os::fd::IntoRawFd;
            TcpListener { fd: fd.into_raw_fd() }
        }
    }
    #[cfg(not(windows))]
    impl crate::convert::From<TcpListener> for crate::os::fd::OwnedFd {
        fn from(s: TcpListener) -> crate::os::fd::OwnedFd {
            use crate::os::fd::{FromRawFd, IntoRawFd};
            unsafe { crate::os::fd::OwnedFd::from_raw_fd(s.into_raw_fd()) }
        }
    }

    #[derive(Debug)]
    pub struct UdpSocket {
        fd: RawNetSock,
    }
    impl UdpSocket {
        #[cfg(windows)]
        pub fn __as_raw_socket(&self) -> usize { self.fd }
        #[cfg(windows)]
        pub fn __into_raw_socket(mut self) -> usize { let s = self.fd; self.fd = INVALID_NET_SOCK; s }
        #[cfg(windows)]
        pub unsafe fn __from_raw_socket(sock: usize) -> UdpSocket { UdpSocket { fd: sock } }
        pub fn bind<A: ToSocketAddrs>(addr: A) -> crate::io::Result<UdpSocket> {
            let mut it = addr.to_socket_addrs()?;
            let mut last_err = crate::io::Error::from(crate::io::ErrorKind::InvalidInput);
            while let crate::option::Option::Some(sa) = it.next() {
                let (fam, buf, len) = encode_sockaddr(sa);
                let fd = net_open(fam, 2, 0);
                if !net_is_valid(fd) {
                    last_err = net_last_error();
                    continue;
                }
                if net_bind(fd, buf.as_ptr(), len) == 0 {
                    return crate::result::Result::Ok(UdpSocket { fd });
                }
                last_err = net_last_error();
                net_close(fd);
            }
            crate::result::Result::Err(last_err)
        }
        pub fn connect<A: ToSocketAddrs>(&self, addr: A) -> crate::io::Result<()> {
            let mut it = addr.to_socket_addrs()?;
            let mut last_err = crate::io::Error::from(crate::io::ErrorKind::InvalidInput);
            while let crate::option::Option::Some(sa) = it.next() {
                let (_fam, buf, len) = encode_sockaddr(sa);
                if net_connect(self.fd, buf.as_ptr(), len) == 0 {
                    return crate::result::Result::Ok(());
                }
                last_err = net_last_error();
            }
            crate::result::Result::Err(last_err)
        }
        pub fn send(&self, buf: &[u8]) -> crate::io::Result<usize> {
            let n = net_send(self.fd, buf.as_ptr(), buf.len(), 0);
            if n < 0 { crate::result::Result::Err(net_last_error()) } else { crate::result::Result::Ok(n as usize) }
        }
        pub fn recv(&self, buf: &mut [u8]) -> crate::io::Result<usize> {
            let n = net_recv(self.fd, buf.as_mut_ptr(), buf.len(), 0);
            if n < 0 { crate::result::Result::Err(net_last_error()) } else { crate::result::Result::Ok(n as usize) }
        }
        pub fn send_to<A: ToSocketAddrs>(&self, buf: &[u8], addr: A) -> crate::io::Result<usize> {
            let mut it = addr.to_socket_addrs()?;
            let crate::option::Option::Some(sa) = it.next() else {
                return crate::result::Result::Err(crate::io::Error::from(crate::io::ErrorKind::InvalidInput));
            };
            let (_fam, abuf, alen) = encode_sockaddr(sa);
            let n = net_sendto(self.fd, buf.as_ptr(), buf.len(), 0, abuf.as_ptr(), alen);
            if n < 0 { crate::result::Result::Err(net_last_error()) } else { crate::result::Result::Ok(n as usize) }
        }
        pub fn recv_from(&self, buf: &mut [u8]) -> crate::io::Result<(usize, SocketAddr)> {
            let mut abuf = [0u8; 28];
            let mut alen: u32 = 28;
            let n = net_recvfrom(self.fd, buf.as_mut_ptr(), buf.len(), 0, abuf.as_mut_ptr(), &mut alen);
            if n < 0 {
                crate::result::Result::Err(net_last_error())
            } else {
                crate::result::Result::Ok((n as usize, decode_sockaddr(&abuf)))
            }
        }
        pub fn peek(&self, buf: &mut [u8]) -> crate::io::Result<usize> {
            let n = net_recv(self.fd, buf.as_mut_ptr(), buf.len(), 2);
            if n < 0 { crate::result::Result::Err(net_last_error()) } else { crate::result::Result::Ok(n as usize) }
        }
        pub fn peek_from(&self, buf: &mut [u8]) -> crate::io::Result<(usize, SocketAddr)> {
            let mut abuf = [0u8; 28];
            let mut alen: u32 = 28;
            let n = net_recvfrom(self.fd, buf.as_mut_ptr(), buf.len(), 2, abuf.as_mut_ptr(), &mut alen);
            if n < 0 {
                crate::result::Result::Err(net_last_error())
            } else {
                crate::result::Result::Ok((n as usize, decode_sockaddr(&abuf)))
            }
        }
        pub fn local_addr(&self) -> crate::io::Result<SocketAddr> {
            let mut buf = [0u8; 28];
            let mut len: u32 = 28;
            if net_getsockname(self.fd, buf.as_mut_ptr(), &mut len) < 0 {
                return crate::result::Result::Err(net_last_error());
            }
            crate::result::Result::Ok(decode_sockaddr(&buf))
        }
        pub fn peer_addr(&self) -> crate::io::Result<SocketAddr> {
            let mut buf = [0u8; 28];
            let mut len: u32 = 28;
            if net_getpeername(self.fd, buf.as_mut_ptr(), &mut len) < 0 {
                return crate::result::Result::Err(net_last_error());
            }
            crate::result::Result::Ok(decode_sockaddr(&buf))
        }
        pub fn try_clone(&self) -> crate::io::Result<UdpSocket> {
            crate::result::Result::Ok(UdpSocket { fd: net_dup(self.fd)? })
        }
        pub fn set_nonblocking(&self, nonblocking: bool) -> crate::io::Result<()> {
            set_net_nonblocking(self.fd, nonblocking)
        }
        pub fn set_broadcast(&self, _broadcast: bool) -> crate::io::Result<()> { crate::result::Result::Ok(()) }
        pub fn broadcast(&self) -> crate::io::Result<bool> { crate::result::Result::Ok(false) }
        pub fn set_ttl(&self, _ttl: u32) -> crate::io::Result<()> { crate::result::Result::Ok(()) }
        pub fn ttl(&self) -> crate::io::Result<u32> { crate::result::Result::Ok(64) }
        pub fn set_read_timeout(&self, _dur: crate::option::Option<crate::time::Duration>) -> crate::io::Result<()> { crate::result::Result::Ok(()) }
        pub fn set_write_timeout(&self, _dur: crate::option::Option<crate::time::Duration>) -> crate::io::Result<()> { crate::result::Result::Ok(()) }
        pub fn read_timeout(&self) -> crate::io::Result<crate::option::Option<crate::time::Duration>> { crate::result::Result::Ok(crate::option::Option::None) }
        pub fn write_timeout(&self) -> crate::io::Result<crate::option::Option<crate::time::Duration>> { crate::result::Result::Ok(crate::option::Option::None) }
        pub fn set_multicast_loop_v4(&self, _v: bool) -> crate::io::Result<()> { crate::result::Result::Ok(()) }
        pub fn multicast_loop_v4(&self) -> crate::io::Result<bool> { crate::result::Result::Ok(false) }
        pub fn set_multicast_ttl_v4(&self, _v: u32) -> crate::io::Result<()> { crate::result::Result::Ok(()) }
        pub fn multicast_ttl_v4(&self) -> crate::io::Result<u32> { crate::result::Result::Ok(1) }
        pub fn set_multicast_loop_v6(&self, _v: bool) -> crate::io::Result<()> { crate::result::Result::Ok(()) }
        pub fn multicast_loop_v6(&self) -> crate::io::Result<bool> { crate::result::Result::Ok(false) }
        pub fn only_v6(&self) -> crate::io::Result<bool> { crate::result::Result::Ok(false) }
        pub fn set_only_v6(&self, _v: bool) -> crate::io::Result<()> { crate::result::Result::Ok(()) }
        pub fn join_multicast_v4(&self, _multiaddr: &Ipv4Addr, _interface: &Ipv4Addr) -> crate::io::Result<()> { crate::result::Result::Ok(()) }
        pub fn join_multicast_v6(&self, _multiaddr: &Ipv6Addr, _interface: u32) -> crate::io::Result<()> { crate::result::Result::Ok(()) }
        pub fn leave_multicast_v4(&self, _multiaddr: &Ipv4Addr, _interface: &Ipv4Addr) -> crate::io::Result<()> { crate::result::Result::Ok(()) }
        pub fn leave_multicast_v6(&self, _multiaddr: &Ipv6Addr, _interface: u32) -> crate::io::Result<()> { crate::result::Result::Ok(()) }
        pub fn take_error(&self) -> crate::io::Result<crate::option::Option<crate::io::Error>> {
            crate::result::Result::Ok(crate::option::Option::None)
        }
    }
    impl crate::ops::Drop for UdpSocket {
        fn drop(&mut self) {
            if net_is_valid(self.fd) { net_close(self.fd); self.fd = INVALID_NET_SOCK; }
        }
    }
    #[cfg(not(windows))]
    impl crate::os::fd::AsRawFd for UdpSocket {
        fn as_raw_fd(&self) -> crate::os::fd::RawFd { self.fd }
    }
    #[cfg(not(windows))]
    impl crate::os::fd::IntoRawFd for UdpSocket {
        fn into_raw_fd(mut self) -> crate::os::fd::RawFd { let fd = self.fd; self.fd = -1; fd }
    }
    #[cfg(not(windows))]
    impl crate::os::fd::FromRawFd for UdpSocket {
        unsafe fn from_raw_fd(fd: crate::os::fd::RawFd) -> UdpSocket { UdpSocket { fd } }
    }
    #[cfg(not(windows))]
    impl crate::os::fd::AsFd for UdpSocket {
        fn as_fd(&self) -> crate::os::fd::BorrowedFd<'_> { unsafe { crate::os::fd::BorrowedFd::borrow_raw(self.fd) } }
    }
    #[cfg(not(windows))]
    impl crate::convert::From<crate::os::fd::OwnedFd> for UdpSocket {
        fn from(fd: crate::os::fd::OwnedFd) -> UdpSocket {
            use crate::os::fd::IntoRawFd;
            UdpSocket { fd: fd.into_raw_fd() }
        }
    }
    #[cfg(not(windows))]
    impl crate::convert::From<UdpSocket> for crate::os::fd::OwnedFd {
        fn from(s: UdpSocket) -> crate::os::fd::OwnedFd {
            use crate::os::fd::{FromRawFd, IntoRawFd};
            unsafe { crate::os::fd::OwnedFd::from_raw_fd(s.into_raw_fd()) }
        }
    }
}

pub mod backtrace {
    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub enum BacktraceStatus {
        Unsupported,
        Disabled,
        Captured,
    }

    pub struct Backtrace {
        status_: BacktraceStatus,
    }

    impl Backtrace {
        pub fn capture() -> Backtrace {
            Backtrace { status_: BacktraceStatus::Disabled }
        }
        pub fn force_capture() -> Backtrace {
            Backtrace { status_: BacktraceStatus::Captured }
        }
        pub const fn disabled() -> Backtrace {
            Backtrace { status_: BacktraceStatus::Disabled }
        }
        pub fn status(&self) -> BacktraceStatus {
            self.status_
        }
    }

    impl crate::fmt::Display for Backtrace {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("disabled backtrace")
        }
    }

    impl crate::fmt::Debug for Backtrace {
        fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
            f.write_str("Backtrace(<disabled>)")
        }
    }
}

