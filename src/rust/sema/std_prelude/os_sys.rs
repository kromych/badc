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

    extern "C" {
        fn getenv(name: *const i8) -> *const i8;
        fn setenv(name: *const i8, value: *const i8, overwrite: i32) -> i32;
        fn unsetenv(name: *const i8) -> i32;
        fn getcwd(buf: *mut i8, size: usize) -> *mut i8;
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

    pub fn var(key: &str) -> Result<String, VarError> {
        let c = match CString::new(key.as_bytes()) {
            Result::Ok(c) => c,
            Result::Err(_) => return Result::Err(VarError::NotPresent),
        };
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

    pub fn var_os(key: &str) -> Option<OsString> {
        match var(key) {
            Result::Ok(s) => Option::Some(OsString::from(s.as_str())),
            Result::Err(_) => Option::None,
        }
    }

    pub fn set_var(key: &str, value: &str) {
        if let Result::Ok(k) = CString::new(key.as_bytes())
            && let Result::Ok(v) = CString::new(value.as_bytes())
        {
            unsafe { let _ = setenv(k.as_ptr(), v.as_ptr(), 1); }
        }
    }

    pub fn remove_var(key: &str) {
        if let Result::Ok(k) = CString::new(key.as_bytes()) {
            unsafe { let _ = unsetenv(k.as_ptr()); }
        }
    }

    pub fn current_dir() -> IoResult<PathBuf> {
        let mut buf = [0i8; 1024];
        let p = unsafe { getcwd(buf.as_mut_ptr(), 1024) };
        if (p as usize) == 0 {
            return Result::Err(Error::from(ErrorKind::Other));
        }
        let cs = unsafe { CStr::from_ptr(p as *const i8) };
        match cs.to_str() {
            Result::Ok(s) => Result::Ok(PathBuf::from(s)),
            Result::Err(_) => Result::Err(Error::from(ErrorKind::InvalidData)),
        }
    }

    pub fn temp_dir() -> PathBuf {
        match var("TMPDIR") {
            Result::Ok(s) => PathBuf::from(s.as_str()),
            Result::Err(_) => PathBuf::from("/tmp"),
        }
    }

    pub fn current_exe() -> IoResult<PathBuf> {
        match args().next() {
            Option::Some(s) => Result::Ok(PathBuf::from(s.as_str())),
            Option::None => Result::Err(Error::from(ErrorKind::NotFound)),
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
            let ptr = unsafe { *self.argv.add(i) as *const i8 };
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
        if !s.is_empty() {
            let mut it = s.split(':');
            while let Option::Some(part) = it.next() {
                items.push(PathBuf::from(part));
            }
        }
        SplitPaths { items, idx: 0 }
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

        pub const DLL_PREFIX: &str = "lib";
        #[cfg(target_os = "macos")]
        pub const DLL_SUFFIX: &str = ".dylib";
        #[cfg(target_os = "linux")]
        pub const DLL_SUFFIX: &str = ".so";
        #[cfg(target_os = "windows")]
        pub const DLL_SUFFIX: &str = ".dll";
        pub const EXE_SUFFIX: &str = "";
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
        fn _exit(status: i32) -> !;
        #[link_name = "abort"]
        fn c_abort() -> !;
        fn getpid() -> i32;
        fn fork() -> i32;
        fn execvp(file: *const i8, argv: *const *const i8) -> i32;
        fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
        fn kill(pid: i32, sig: i32) -> i32;
        fn pipe(fds: *mut i32) -> i32;
        fn dup2(oldfd: i32, newfd: i32) -> i32;
        fn read(fd: i32, buf: *mut u8, count: usize) -> isize;
        #[link_name = "write"]
        fn c_write(fd: i32, buf: *const u8, count: usize) -> isize;
        fn open(path: *const i8, oflag: i32) -> i32;
        fn close(fd: i32) -> i32;
        fn setenv(name: *const i8, value: *const i8, overwrite: i32) -> i32;
        fn unsetenv(name: *const i8) -> i32;
        fn chdir(path: *const i8) -> i32;
    }

    pub fn exit(code: i32) -> ! {
        unsafe { c_exit(code) }
    }
    pub fn abort() -> ! {
        unsafe { c_abort() }
    }
    pub fn id() -> u32 {
        unsafe { getpid() as u32 }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct ExitStatus {
        raw: i32,
    }
    impl ExitStatus {
        pub fn __raw(&self) -> i32 { self.raw }
        pub fn success(&self) -> bool { self.raw == 0 }
        pub fn code(&self) -> Option<i32> {
            if (self.raw & 0x7f) == 0 {
                Option::Some((self.raw >> 8) & 0xff)
            } else {
                Option::None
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
    }
    impl Stdio {
        pub fn inherit() -> Stdio { Stdio { mode: 0 } }
        pub fn piped() -> Stdio { Stdio { mode: 1 } }
        pub fn null() -> Stdio { Stdio { mode: 2 } }
    }

    pub struct ChildStdin {
        fd: i32,
    }
    impl crate::io::Write for ChildStdin {
        fn write(&mut self, buf: &[u8]) -> IoResult<usize> {
            if self.fd < 0 {
                return Result::Ok(buf.len());
            }
            let n = unsafe { c_write(self.fd, buf.as_ptr(), buf.len()) };
            if n < 0 {
                Result::Err(Error::from(ErrorKind::Other))
            } else {
                Result::Ok(n as usize)
            }
        }
        fn flush(&mut self) -> IoResult<()> { Result::Ok(()) }
    }
    impl crate::ops::Drop for ChildStdin {
        fn drop(&mut self) {
            if self.fd >= 0 {
                unsafe { let _ = close(self.fd); }
                self.fd = -1;
            }
        }
    }
    pub struct ChildStdout {
        fd: i32,
    }
    impl crate::io::Read for ChildStdout {
        fn read(&mut self, buf: &mut [u8]) -> IoResult<usize> {
            if self.fd < 0 {
                return Result::Ok(0);
            }
            let n = unsafe { read(self.fd, buf.as_mut_ptr(), buf.len()) };
            if n < 0 {
                Result::Err(Error::from(ErrorKind::Other))
            } else {
                Result::Ok(n as usize)
            }
        }
    }
    impl crate::ops::Drop for ChildStdout {
        fn drop(&mut self) {
            if self.fd >= 0 {
                unsafe { let _ = close(self.fd); }
                self.fd = -1;
            }
        }
    }
    pub struct ChildStderr {
        fd: i32,
    }
    impl crate::io::Read for ChildStderr {
        fn read(&mut self, buf: &mut [u8]) -> IoResult<usize> {
            if self.fd < 0 {
                return Result::Ok(0);
            }
            let n = unsafe { read(self.fd, buf.as_mut_ptr(), buf.len()) };
            if n < 0 {
                Result::Err(Error::from(ErrorKind::Other))
            } else {
                Result::Ok(n as usize)
            }
        }
    }
    impl crate::ops::Drop for ChildStderr {
        fn drop(&mut self) {
            if self.fd >= 0 {
                unsafe { let _ = close(self.fd); }
                self.fd = -1;
            }
        }
    }

    pub struct Child {
        pub stdin: crate::option::Option<ChildStdin>,
        pub stdout: crate::option::Option<ChildStdout>,
        pub stderr: crate::option::Option<ChildStderr>,
        pid: i32,
        exited: crate::option::Option<ExitStatus>,
    }
    impl Child {
        pub fn id(&self) -> u32 { self.pid as u32 }
        pub fn kill(&mut self) -> IoResult<()> {
            if self.exited.is_some() {
                return Result::Ok(());
            }
            if self.pid > 0 {
                unsafe { let _ = kill(self.pid, 9); }
            }
            Result::Ok(())
        }
        pub fn wait(&mut self) -> IoResult<ExitStatus> {
            if let crate::option::Option::Some(st) = self.exited {
                return Result::Ok(st);
            }
            let mut raw: i32 = 0;
            let r = unsafe { waitpid(self.pid, &mut raw, 0) };
            if r < 0 {
                return Result::Err(Error::from(ErrorKind::Other));
            }
            let st = ExitStatus { raw };
            self.exited = crate::option::Option::Some(st);
            Result::Ok(st)
        }
        pub fn try_wait(&mut self) -> IoResult<crate::option::Option<ExitStatus>> {
            if let crate::option::Option::Some(st) = self.exited {
                return Result::Ok(crate::option::Option::Some(st));
            }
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
        pub fn wait_with_output(mut self) -> IoResult<Output> {
            let st = self.wait()?;
            Result::Ok(Output { status: st, stdout: Vec::new(), stderr: Vec::new() })
        }
    }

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

    pub struct Command {
        program: String,
        args: Vec<String>,
        envs: Vec<(String, crate::option::Option<String>)>,
        cwd: crate::option::Option<String>,
        stdin_cfg: u8,
        stdout_cfg: u8,
        stderr_cfg: u8,
    }
    impl Command {
        pub fn new<S: crate::convert::AsRef<crate::ffi::OsStr>>(program: S) -> Command {
            let s = <S as crate::convert::AsRef<crate::ffi::OsStr>>::as_ref(&program).to_str().unwrap_or("");
            Command {
                program: String::from(s),
                args: Vec::new(),
                envs: Vec::new(),
                cwd: crate::option::Option::None,
                stdin_cfg: 0,
                stdout_cfg: 0,
                stderr_cfg: 0,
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
        pub fn stdin(&mut self, cfg: Stdio) -> &mut Command { self.stdin_cfg = cfg.mode; self }
        pub fn stdout(&mut self, cfg: Stdio) -> &mut Command { self.stdout_cfg = cfg.mode; self }
        pub fn stderr(&mut self, cfg: Stdio) -> &mut Command { self.stderr_cfg = cfg.mode; self }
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
            let mut argv: Vec<*const i8> = Vec::new();
            let mut ai: usize = 0;
            while ai < cstrings.len() {
                argv.push(cstrings[ai].as_ptr());
                ai += 1;
            }
            argv.push(0 as *const i8);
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
                    } else if self.stdin_cfg == 2 {
                        let dn = open(b"/dev/null\0".as_ptr() as *const i8, 0);
                        if dn >= 0 { let _ = dup2(dn, 0); let _ = close(dn); }
                    }
                    if out_pipe >= 0 {
                        let _ = dup2(out_pipe, 1);
                        let _ = close(out_pipe);
                    } else if self.stdout_cfg == 2 {
                        let dn = open(b"/dev/null\0".as_ptr() as *const i8, 1);
                        if dn >= 0 { let _ = dup2(dn, 1); let _ = close(dn); }
                    }
                    if err_pipe >= 0 {
                        let _ = dup2(err_pipe, 2);
                        let _ = close(err_pipe);
                    } else if self.stderr_cfg == 2 {
                        let dn = open(b"/dev/null\0".as_ptr() as *const i8, 1);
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
            }
            Result::Ok(Child {
                stdin: if in_fds[1] >= 0 { crate::option::Option::Some(ChildStdin { fd: in_fds[1] }) } else { crate::option::Option::None },
                stdout: if out_fds[0] >= 0 { crate::option::Option::Some(ChildStdout { fd: out_fds[0] }) } else { crate::option::Option::None },
                stderr: if err_fds[0] >= 0 { crate::option::Option::Some(ChildStderr { fd: err_fds[0] }) } else { crate::option::Option::None },
                pid,
                exited: crate::option::Option::None,
            })
        }
        pub fn output(&mut self) -> IoResult<Output> {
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
        pub fn of<T>() -> TypeId {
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

    pub const fn type_name<T>() -> &str {
        ""
    }

    pub const fn type_name_of_val<T>(_val: &T) -> &str {
        ""
    }
}

pub mod thread {
    use crate::option::Option;
    use crate::result::Result;
    use crate::string::String;
    use crate::time::Duration;

    #[cfg(target_os = "macos")]
    type __PthreadKey = usize;
    #[cfg(not(target_os = "macos"))]
    type __PthreadKey = u32;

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
    }

    static __MT_ACTIVE: crate::sync::atomic::AtomicBool =
        crate::sync::atomic::AtomicBool::new(false);
    static __MT_MAIN_TID: crate::sync::atomic::AtomicU64 =
        crate::sync::atomic::AtomicU64::new(0);

    #[inline]
    fn __mark_multithreaded() {
        #[cfg(not(target_os = "windows"))]
        if !__MT_ACTIVE.load(crate::sync::atomic::Ordering::Acquire) {
            let me = unsafe { pthread_self() };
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

    extern "C" fn __tls_dtor<T>(raw: *mut u8) {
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
        #[cfg(not(target_os = "windows"))]
        {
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
                    let mut key: __PthreadKey = 0;
                    let dtor: extern "C" fn(*mut u8) = __tls_dtor::<T>;
                    unsafe {
                        let _ = pthread_key_create(&mut key as *mut __PthreadKey, dtor);
                    }
                    cell.key_val
                        .store(key as usize, crate::sync::atomic::Ordering::Release);
                    cell.key_state
                        .store(2, crate::sync::atomic::Ordering::Release);
                } else {
                    while cell.key_state.load(crate::sync::atomic::Ordering::Acquire) != 2 {
                        crate::hint::spin_loop();
                    }
                }
            }
            let key = cell.key_val.load(crate::sync::atomic::Ordering::Relaxed) as __PthreadKey;
            let cur = unsafe { pthread_getspecific(key) };
            if (cur as usize) != 0 {
                return cur as *const T;
            }
            let raw: *mut u8 = if unsafe { pthread_self() }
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
            unsafe {
                let _ = pthread_setspecific(key, raw as *const u8);
            }
            raw as *const T
        }
        #[cfg(target_os = "windows")]
        {
            let p = cell.main_slot.load(crate::sync::atomic::Ordering::Relaxed);
            if p != 0 {
                return p as *const T;
            }
            __tls_init_single(cell, init)
        }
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
        #[cfg(not(target_os = "windows"))]
        if cell.key_state.load(crate::sync::atomic::Ordering::Acquire) == 2 {
            let key = cell.key_val.load(crate::sync::atomic::Ordering::Relaxed) as __PthreadKey;
            let cur = unsafe { pthread_getspecific(key) };
            if (cur as usize) != 0 {
                return cur as *const T;
            }
        }
        __tls_get_or_init_mt_slow(cell, init)
    }

    pub fn available_parallelism() -> crate::io::Result<crate::num::NonZeroUsize> {
        #[cfg(target_os = "macos")]
        let sc_name: i32 = 58;
        #[cfg(not(target_os = "macos"))]
        let sc_name: i32 = 84;
        let n = unsafe { sysconf(sc_name) };
        let count: usize = if n > 0 { n as usize } else { 1usize };
        Result::Ok(crate::num::NonZeroUsize::new(count).unwrap())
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
        pub fn try_with<F: FnOnce(&T) -> R, R>(&self, f: F) -> Result<R, AccessError> {
            Result::Ok(self.with(f))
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
            self.with(|c| f(c.borrow()))
        }
        #[inline]
        pub fn with_borrow_mut<F: FnOnce(&mut T) -> R, R>(&self, f: F) -> R {
            self.with(|c| f(c.borrow_mut()))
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

    struct __ThreadState<F, T> {
        func: Option<F>,
        result: Option<T>,
    }

    extern "C" fn __thread_entry<F: FnOnce() -> T, T>(arg: *mut u8) -> *mut u8 {
        let state = unsafe { &mut *(arg as *mut __ThreadState<F, T>) };
        if let Option::Some(f) = state.func.take() {
            state.result = Option::Some(f());
        }
        0 as *mut u8
    }

    fn __thread_take<F, T>(tid: u64, raw: *mut u8) -> T {
        let mut rv: *mut u8 = 0 as *mut u8;
        unsafe { let _ = pthread_join(tid, &mut rv as *mut *mut u8); }
        let mut b: crate::boxed::Box<__ThreadState<F, T>> = unsafe {
            crate::boxed::Box::from_raw(raw as *mut __ThreadState<F, T>)
        };
        b.result.take().unwrap()
    }

    fn __thread_take_state<F, T>(raw: *mut u8) -> T {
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
    }

    pub struct JoinHandle<T> {
        val: Option<T>,
        tid: u64,
        raw_state: *mut u8,
        take_fn: Option<fn(u64, *mut u8) -> T>,
    }
    impl<T> JoinHandle<T> {
        pub fn join(mut self) -> Result<T, crate::boxed::Box<dyn crate::any::Any>> {
            if let Option::Some(take) = self.take_fn {
                return Result::Ok(take(self.tid, self.raw_state));
            }
            Result::Ok(self.val.take().unwrap())
        }
        pub fn is_finished(&self) -> bool { self.take_fn.is_none() }
        pub fn thread(&self) -> Thread { current() }
    }

    pub fn spawn<F: FnOnce() -> T, T>(f: F) -> JoinHandle<T> {
        JoinHandle {
            val: Option::Some(f()),
            tid: 0,
            raw_state: 0 as *mut u8,
            take_fn: Option::None,
        }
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
            if self.stack_size == 0 {
                return Result::Ok(spawn(f));
            }
            __mark_multithreaded();
            let min_stack: usize = 65536;
            let sz: usize = if self.stack_size < min_stack {
                min_stack
            } else {
                (self.stack_size + 16383) & !16383usize
            };
            let mut attr: [u64; 16] = [0u64; 16];
            let rc_init = unsafe { pthread_attr_init(attr.as_mut_ptr() as *mut u8) };
            if rc_init != 0 {
                return Result::Err(crate::io::Error::from_raw_os_error(rc_init));
            }
            let rc_sz = unsafe { pthread_attr_setstacksize(attr.as_mut_ptr() as *mut u8, sz) };
            if rc_sz != 0 {
                unsafe { let _ = pthread_attr_destroy(attr.as_mut_ptr() as *mut u8); }
                return Result::Err(crate::io::Error::from_raw_os_error(rc_sz));
            }
            let boxed = crate::boxed::Box::new(__ThreadState::<F, T> {
                func: Option::Some(f),
                result: Option::None,
            });
            let raw = crate::boxed::Box::into_raw(boxed) as *mut u8;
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
                let _drop_back: crate::boxed::Box<__ThreadState<F, T>> = unsafe {
                    crate::boxed::Box::from_raw(raw as *mut __ThreadState<F, T>)
                };
                return Result::Err(crate::io::Error::from_raw_os_error(rc_cr));
            }
            let take: fn(u64, *mut u8) -> T = __thread_take::<F, T>;
            Result::Ok(JoinHandle {
                val: Option::None,
                tid,
                raw_state: raw,
                take_fn: Option::Some(take),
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
            let mut attr: [u64; 16] = [0u64; 16];
            let rc_init = unsafe { pthread_attr_init(attr.as_mut_ptr() as *mut u8) };
            if rc_init != 0 {
                return Result::Err(crate::io::Error::from_raw_os_error(rc_init));
            }
            let rc_sz = unsafe { pthread_attr_setstacksize(attr.as_mut_ptr() as *mut u8, sz) };
            if rc_sz != 0 {
                unsafe { let _ = pthread_attr_destroy(attr.as_mut_ptr() as *mut u8); }
                return Result::Err(crate::io::Error::from_raw_os_error(rc_sz));
            }
            let boxed = crate::boxed::Box::new(__ThreadState::<F, T> {
                func: Option::Some(f),
                result: Option::None,
            });
            let raw = crate::boxed::Box::into_raw(boxed) as *mut u8;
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
                let _drop_back: crate::boxed::Box<__ThreadState<F, T>> = unsafe {
                    crate::boxed::Box::from_raw(raw as *mut __ThreadState<F, T>)
                };
                return Result::Err(crate::io::Error::from_raw_os_error(rc_cr));
            }
            let drop_fn: fn(*mut u8) = __thread_drop_state::<F, T>;
            let take_fn: fn(*mut u8) -> T = __thread_take_state::<F, T>;
            let task = crate::boxed::Box::into_raw(crate::boxed::Box::new(__ScopedTask {
                tid,
                joined: crate::sync::atomic::AtomicBool::new(false),
                raw_state: raw,
                drop_fn,
            }));
            {
                let mut g = scope.tasks.lock().unwrap();
                g.push(task);
            }
            Result::Ok(ScopedJoinHandle { task, take_fn })
        }
    }

    pub struct ScopedJoinHandle<T> {
        task: *mut __ScopedTask,
        take_fn: fn(*mut u8) -> T,
    }
    impl<T> ScopedJoinHandle<T> {
        pub fn join(self) -> Result<T, crate::boxed::Box<dyn crate::any::Any>> {
            unsafe {
                let t = &mut *self.task;
                if !t.joined.swap(true, crate::sync::atomic::Ordering::AcqRel) {
                    let mut rv: *mut u8 = 0 as *mut u8;
                    let _ = pthread_join(t.tid, &mut rv as *mut *mut u8);
                }
                let raw = t.raw_state;
                t.raw_state = 0 as *mut u8;
                Result::Ok((self.take_fn)(raw))
            }
        }
        pub fn is_finished(&self) -> bool {
            unsafe { (*self.task).joined.load(crate::sync::atomic::Ordering::Acquire) }
        }
        pub fn thread(&self) -> Thread { current() }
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
                        let mut rv: *mut u8 = 0 as *mut u8;
                        let _ = pthread_join(t.tid, &mut rv as *mut *mut u8);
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
        Thread { id: ThreadId(1), name: Option::Some(String::from("main")) }
    }
    pub fn panicking() -> bool { false }
    pub fn yield_now() {
        #[cfg(not(target_os = "windows"))]
        unsafe { let _ = sched_yield(); }
    }
    pub fn park() {}
    pub fn sleep(dur: Duration) {
        let us = (dur.as_secs() * 1_000_000) + ((dur.subsec_nanos() / 1_000) as u64);
        if us > 0 {
            let clamped = if us > (u32::MAX as u64) { u32::MAX } else { us as u32 };
            unsafe { let _ = usleep(clamped); }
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

    pub fn resume_unwind(_payload: crate::boxed::Box<dyn crate::any::Any>) -> ! {
        panic!("resumed unwind")
    }

    #[derive(Copy, Clone, Default, Debug)]
    pub struct AssertUnwindSafe<T>(pub T);

    impl<T> crate::ops::Deref for AssertUnwindSafe<T> {
        type Target = T;
        fn deref(&self) -> &T { &self.0 }
    }
    impl<T> crate::ops::DerefMut for AssertUnwindSafe<T> {
        fn deref_mut(&mut self) -> &mut T { &mut self.0 }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub struct Location {
        file_: &str,
        line_: u32,
        col_: u32,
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

    pub fn catch_unwind<F: FnOnce() -> R, R>(f: F) -> crate::result::Result<R, crate::boxed::Box<dyn crate::any::Any>> {
        crate::result::Result::Ok(f())
    }
    pub fn resume_unwind(_payload: crate::boxed::Box<dyn crate::any::Any>) -> ! {
        panic!("resume_unwind")
    }
    pub fn panic_any<M>(_msg: M) -> ! {
        panic!("panic_any")
    }
    pub struct PanicHookInfo {
        __priv: u8,
    }
    impl PanicHookInfo {
        pub fn location(&self) -> crate::option::Option<&Location> {
            crate::option::Option::None
        }
        pub fn payload_as_str(&self) -> crate::option::Option<&str> {
            crate::option::Option::None
        }
    }
    pub type PanicInfo = PanicHookInfo;

    pub fn set_hook(_hook: crate::boxed::Box<dyn Fn(&PanicHookInfo)>) {}
    pub fn take_hook() -> crate::boxed::Box<dyn Fn(&PanicHookInfo)> {
        crate::boxed::Box::new(|_: &PanicHookInfo| {})
    }
}

pub mod net {
    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
    pub struct Ipv4Addr {
        octets: [u8; 4],
    }
    impl Ipv4Addr {
        pub const LOCALHOST: Ipv4Addr = Ipv4Addr { octets: [127, 0, 0, 1] };
        pub const UNSPECIFIED: Ipv4Addr = Ipv4Addr { octets: [0, 0, 0, 0] };
        pub const BROADCAST: Ipv4Addr = Ipv4Addr { octets: [255, 255, 255, 255] };
        pub const fn new(a: u8, b: u8, c: u8, d: u8) -> Ipv4Addr { Ipv4Addr { octets: [a, b, c, d] } }
        pub const fn octets(&self) -> [u8; 4] { self.octets }
        pub const fn is_loopback(&self) -> bool { self.octets[0] == 127 }
        pub const fn is_unspecified(&self) -> bool {
            self.octets[0] == 0 && self.octets[1] == 0 && self.octets[2] == 0 && self.octets[3] == 0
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
        pub const fn octets(&self) -> [u8; 16] { self.octets }
    }
    impl crate::convert::From<[u8; 16]> for Ipv6Addr {
        fn from(octets: [u8; 16]) -> Ipv6Addr { Ipv6Addr { octets } }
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
    }
    impl crate::convert::From<Ipv4Addr> for IpAddr {
        fn from(v4: Ipv4Addr) -> IpAddr { IpAddr::V4(v4) }
    }
    impl crate::convert::From<Ipv6Addr> for IpAddr {
        fn from(v6: Ipv6Addr) -> IpAddr { IpAddr::V6(v6) }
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
        pub const fn port(&self) -> u16 {
            match self {
                SocketAddr::V4(a) => a.port(),
                SocketAddr::V6(a) => a.port(),
            }
        }
    }
    impl crate::convert::From<SocketAddrV4> for SocketAddr {
        fn from(v4: SocketAddrV4) -> SocketAddr { SocketAddr::V4(v4) }
    }
    impl crate::convert::From<SocketAddrV6> for SocketAddr {
        fn from(v6: SocketAddrV6) -> SocketAddr { SocketAddr::V6(v6) }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub enum Shutdown {
        Read,
        Write,
        Both,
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

