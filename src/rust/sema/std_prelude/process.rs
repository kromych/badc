pub mod process {
    #[cfg(unix)]
    pub(crate) use crate::__process_unix as __sys;
    #[cfg(windows)]
    pub(crate) use crate::__process_windows as __sys;
    #[cfg(target_os = "wasi")]
    pub(crate) use crate::__process_wasi as __sys;
    use __sys as sys;
    use crate::collections::{BTreeMap, btree_map};
    use crate::ffi::{OsStr, OsString};
    use crate::fmt;
    use crate::fs::File;
    use crate::io::{self, Error, ErrorKind, IoSlice, IoSliceMut, Read, Write};
    use crate::num::NonZero;
    use crate::path::Path;

    /// How the environment of a child differs from that of this process.
    #[derive(Clone, Default)]
    pub(crate) struct __Environment {
        pub clear: bool,
        vars: BTreeMap<sys::Key, Option<OsString>>,
    }

    impl __Environment {
        fn set(&mut self, key: &OsStr, value: &OsStr) {
            self.vars.insert(sys::Key::new(key), Some(value.into()));
        }
        fn remove(&mut self, key: &OsStr) {
            let key = sys::Key::new(key);
            if self.clear {
                self.vars.remove(&key);
            } else {
                self.vars.insert(key, None);
            }
        }
        fn clear(&mut self) {
            self.clear = true;
            self.vars.clear();
        }
        /// Whether a program is looked for with another `PATH`.
        pub fn changes_path(&self) -> bool {
            self.clear || self.vars.contains_key(&sys::Key::new(OsStr::new("PATH")))
        }
        pub fn is_unchanged(&self) -> bool {
            !self.clear && self.vars.is_empty()
        }
        /// All variables of the child.
        pub fn all(&self) -> BTreeMap<sys::Key, OsString> {
            let mut all = BTreeMap::new();
            if !self.clear {
                all.extend(crate::env::vars_os().map(|(k, v)| (sys::Key::new(&k), v)));
            }
            for (key, value) in &self.vars {
                match value {
                    Some(value) => all.insert(key.clone(), value.clone()),
                    None => all.remove(key),
                };
            }
            all
        }
    }

    pub struct Command(sys::Command);

    impl Command {
        pub fn new<S: AsRef<OsStr>>(program: S) -> Command {
            Command(sys::Command::new(program.as_ref()))
        }
        pub fn arg<S: AsRef<OsStr>>(&mut self, arg: S) -> &mut Command {
            self.0.arg(arg.as_ref());
            self
        }
        pub fn args<I, S>(&mut self, args: I) -> &mut Command
        where
            I: IntoIterator<Item = S>,
            S: AsRef<OsStr>,
        {
            for arg in args {
                self.arg(arg.as_ref());
            }
            self
        }
        pub fn env<K, V>(&mut self, key: K, val: V) -> &mut Command
        where
            K: AsRef<OsStr>,
            V: AsRef<OsStr>,
        {
            self.0.env.set(key.as_ref(), val.as_ref());
            self
        }
        pub fn envs<I, K, V>(&mut self, vars: I) -> &mut Command
        where
            I: IntoIterator<Item = (K, V)>,
            K: AsRef<OsStr>,
            V: AsRef<OsStr>,
        {
            for (key, value) in vars {
                self.env(key.as_ref(), value.as_ref());
            }
            self
        }
        pub fn env_remove<K: AsRef<OsStr>>(&mut self, key: K) -> &mut Command {
            self.0.env.remove(key.as_ref());
            self
        }
        pub fn env_clear(&mut self) -> &mut Command {
            self.0.env.clear();
            self
        }
        pub fn current_dir<P: AsRef<Path>>(&mut self, dir: P) -> &mut Command {
            self.0.current_dir(dir.as_ref());
            self
        }
        pub fn stdin<T: Into<Stdio>>(&mut self, cfg: T) -> &mut Command {
            self.0.streams[0] = Some(cfg.into().0);
            self
        }
        pub fn stdout<T: Into<Stdio>>(&mut self, cfg: T) -> &mut Command {
            self.0.streams[1] = Some(cfg.into().0);
            self
        }
        pub fn stderr<T: Into<Stdio>>(&mut self, cfg: T) -> &mut Command {
            self.0.streams[2] = Some(cfg.into().0);
            self
        }

        fn start(&mut self, stdin: sys::Stdio, others: sys::Stdio) -> io::Result<Child> {
            let (handle, [stdin, stdout, stderr]) = self.0.spawn(stdin, others)?;
            Ok(Child {
                handle,
                stdin: stdin.map(ChildStdin),
                stdout: stdout.map(ChildStdout),
                stderr: stderr.map(ChildStderr),
            })
        }
        pub fn spawn(&mut self) -> io::Result<Child> {
            self.start(sys::Stdio::Inherit, sys::Stdio::Inherit)
        }
        pub fn output(&mut self) -> io::Result<Output> {
            self.start(sys::Stdio::Null, sys::Stdio::Piped)?.wait_with_output()
        }
        pub fn status(&mut self) -> io::Result<ExitStatus> {
            self.spawn()?.wait()
        }

        pub fn get_program(&self) -> &OsStr {
            self.0.program()
        }
        pub fn get_args(&self) -> CommandArgs<'_> {
            CommandArgs { inner: self.0.args().iter() }
        }
        pub fn get_envs(&self) -> CommandEnvs<'_> {
            CommandEnvs { iter: self.0.env.vars.iter() }
        }
        #[unstable(feature = "command_resolved_envs")]
        pub fn get_env_clear(&self) -> bool {
            self.0.env.clear
        }
        #[unstable(feature = "command_resolved_envs")]
        pub fn get_resolved_envs(&self) -> CommandResolvedEnvs {
            CommandResolvedEnvs { inner: self.0.env.all().into_iter() }
        }
        pub fn get_current_dir(&self) -> Option<&Path> {
            self.0.get_current_dir()
        }
        pub(crate) fn __sys(&mut self) -> &mut sys::Command {
            &mut self.0
        }
    }

    #[cfg(windows)]
    impl fmt::Debug for Command {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            self.0.fmt(f)
        }
    }
    #[cfg(has_descriptors)]
    impl fmt::Debug for Command {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            if f.alternate() {
                return self.0.show_parts(f);
            }
            if let Some(dir) = self.get_current_dir() {
                write!(f, "cd {dir:?} && ")?;
            }
            if self.0.env.clear {
                write!(f, "env -i ")?;
            } else {
                let mut removed = self.get_envs().filter(|(_, value)| value.is_none()).peekable();
                if removed.peek().is_some() {
                    write!(f, "env ")?;
                }
                for (key, _) in removed {
                    write!(f, "-u {} ", key.to_string_lossy())?;
                }
            }
            for (key, value) in self.get_envs() {
                if let Some(value) = value {
                    write!(f, "{}={value:?} ", key.to_string_lossy())?;
                }
            }
            self.0.show_program(f)?;
            for arg in self.get_args() {
                write!(f, " {arg:?}")?;
            }
            Ok(())
        }
    }

    pub struct CommandArgs<'a> {
        inner: crate::slice::Iter<'a, sys::Arg>,
    }
    impl fmt::Debug for CommandArgs<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let list = fmt::from_fn(|f| f.debug_list().entries(self.inner.clone()).finish());
            f.debug_struct("CommandArgs").field("inner", &list).finish()
        }
    }
    impl<'a> Iterator for CommandArgs<'a> {
        type Item = &'a OsStr;
        fn next(&mut self) -> Option<&'a OsStr> {
            self.inner.next().map(sys::as_text)
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.inner.size_hint()
        }
    }
    impl ExactSizeIterator for CommandArgs<'_> {}

    pub struct CommandEnvs<'a> {
        iter: btree_map::Iter<'a, sys::Key, Option<OsString>>,
    }
    impl<'a> Iterator for CommandEnvs<'a> {
        type Item = (&'a OsStr, Option<&'a OsStr>);
        fn next(&mut self) -> Option<Self::Item> {
            self.iter.next().map(|(key, value)| (key.name(), value.as_deref()))
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.iter.size_hint()
        }
    }
    impl ExactSizeIterator for CommandEnvs<'_> {}
    impl fmt::Debug for CommandEnvs<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let vars = self.iter.clone().map(|(key, value)| (key.name(), value.as_deref()));
            f.debug_list().entries(vars).finish()
        }
    }

    #[unstable(feature = "command_resolved_envs")]
    pub struct CommandResolvedEnvs {
        inner: btree_map::IntoIter<sys::Key, OsString>,
    }
    impl Iterator for CommandResolvedEnvs {
        type Item = (OsString, OsString);
        fn next(&mut self) -> Option<(OsString, OsString)> {
            self.inner.next().map(|(key, value)| (key.name().into(), value))
        }
    }

    pub struct Stdio(sys::Stdio);

    impl Stdio {
        pub fn piped() -> Stdio {
            Stdio(sys::Stdio::Piped)
        }
        pub fn inherit() -> Stdio {
            Stdio(sys::Stdio::Inherit)
        }
        pub fn null() -> Stdio {
            Stdio(sys::Stdio::Null)
        }
        #[unstable(feature = "stdio_makes_pipe")]
        pub fn makes_pipe(&self) -> bool {
            matches!(self.0, sys::Stdio::Piped)
        }
    }
    impl fmt::Debug for Stdio {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Stdio").finish_non_exhaustive()
        }
    }
    impl From<sys::Owned> for Stdio {
        fn from(owned: sys::Owned) -> Stdio {
            Stdio(sys::Stdio::Owned(owned))
        }
    }
    impl From<io::Stdout> for Stdio {
        fn from(_: io::Stdout) -> Stdio {
            Stdio(sys::Stdio::Standard(1))
        }
    }
    impl From<io::Stderr> for Stdio {
        fn from(_: io::Stderr) -> Stdio {
            Stdio(sys::Stdio::Standard(2))
        }
    }

    macro_rules! owned_streams {
        ($($t:ty)*) => { $(
            impl From<$t> for Stdio {
                fn from(stream: $t) -> Stdio {
                    Stdio(sys::Stdio::Owned(sys::Owned::from(stream)))
                }
            }
        )* };
    }
    owned_streams! { File ChildStdin ChildStdout ChildStderr io::PipeReader io::PipeWriter }

    pub struct Child {
        pub(crate) handle: sys::Process,
        pub stdin: Option<ChildStdin>,
        pub stdout: Option<ChildStdout>,
        pub stderr: Option<ChildStderr>,
    }

    impl Child {
        pub fn id(&self) -> u32 {
            self.handle.id()
        }
        pub fn kill(&mut self) -> io::Result<()> {
            self.handle.kill()
        }
        pub fn wait(&mut self) -> io::Result<ExitStatus> {
            // The child can wait for the end of its input.
            drop(self.stdin.take());
            self.handle.wait().map(ExitStatus)
        }
        pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
            Ok(self.handle.try_wait()?.map(ExitStatus))
        }
        pub fn wait_with_output(mut self) -> io::Result<Output> {
            drop(self.stdin.take());
            let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
            match (self.stdout.take(), self.stderr.take()) {
                (None, None) => {}
                (Some(mut out), None) => {
                    out.read_to_end(&mut stdout)?;
                }
                (None, Some(mut err)) => {
                    err.read_to_end(&mut stderr)?;
                }
                // The child waits when either pipe is full.
                (Some(out), Some(err)) => {
                    sys::read_both((out.0, &mut stdout), (err.0, &mut stderr))?;
                }
            }
            let status = self.wait()?;
            Ok(Output { status, stdout, stderr })
        }
    }
    impl fmt::Debug for Child {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Child")
                .field("stdin", &self.stdin)
                .field("stdout", &self.stdout)
                .field("stderr", &self.stderr)
                .finish_non_exhaustive()
        }
    }

    pub struct ChildStdin(File);
    pub struct ChildStdout(File);
    pub struct ChildStderr(File);

    macro_rules! pipes {
        ($($name:ident)*) => { $(
            impl fmt::Debug for $name {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.debug_struct(stringify!($name)).finish_non_exhaustive()
                }
            }
            impl From<sys::Owned> for $name {
                fn from(owned: sys::Owned) -> $name {
                    $name(File::from(owned))
                }
            }
            impl From<$name> for sys::Owned {
                fn from(pipe: $name) -> sys::Owned {
                    sys::Owned::from(pipe.0)
                }
            }
            #[cfg(has_descriptors)]
            const _: () = {
                use crate::os::fd::*;
                impl AsRawFd for $name {
                    fn as_raw_fd(&self) -> RawFd {
                        self.0.as_raw_fd()
                    }
                }
                impl IntoRawFd for $name {
                    fn into_raw_fd(self) -> RawFd {
                        self.0.into_raw_fd()
                    }
                }
                impl AsFd for $name {
                    fn as_fd(&self) -> BorrowedFd<'_> {
                        self.0.as_fd()
                    }
                }
            };
            #[cfg(windows)]
            const _: () = {
                use crate::os::windows::io::*;
                impl AsRawHandle for $name {
                    fn as_raw_handle(&self) -> RawHandle {
                        self.0.as_raw_handle()
                    }
                }
                impl IntoRawHandle for $name {
                    fn into_raw_handle(self) -> RawHandle {
                        self.0.into_raw_handle()
                    }
                }
                impl AsHandle for $name {
                    fn as_handle(&self) -> BorrowedHandle<'_> {
                        self.0.as_handle()
                    }
                }
            };
        )* };
    }
    pipes! { ChildStdin ChildStdout ChildStderr }

    macro_rules! writers {
        ($($t:ty)*) => { $(
            impl Write for $t {
                fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                    (&self.0).write(buf)
                }
                fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
                    (&self.0).write_vectored(bufs)
                }
                fn flush(&mut self) -> io::Result<()> {
                    Ok(())
                }
            }
        )* };
    }
    writers! { ChildStdin &ChildStdin }

    macro_rules! readers {
        ($($name:ident)*) => { $(
            impl Read for $name {
                fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                    (&self.0).read(buf)
                }
                fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
                    (&self.0).read_vectored(bufs)
                }
            }
        )* };
    }
    readers! { ChildStdout ChildStderr }

    #[derive(PartialEq, Eq, Clone)]
    pub struct Output {
        pub status: ExitStatus,
        pub stdout: Vec<u8>,
        pub stderr: Vec<u8>,
    }
    impl Output {
        #[unstable(feature = "exit_status_error")]
        pub fn exit_ok(self) -> Result<Output, ExitStatusError> {
            self.status.exit_ok()?;
            Ok(self)
        }
    }
    impl fmt::Debug for Output {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let mut shown = f.debug_struct("Output");
            shown.field("status", &self.status);
            for (name, bytes) in [("stdout", &self.stdout), ("stderr", &self.stderr)] {
                match crate::str::from_utf8(bytes) {
                    Ok(text) => shown.field(name, &text),
                    Err(_) => shown.field(name, bytes),
                };
            }
            shown.finish()
        }
    }

    #[derive(PartialEq, Eq, Clone, Copy, Debug, Default)]
    pub struct ExitStatus(pub(crate) sys::Status);

    impl ExitStatus {
        #[unstable(feature = "exit_status_error")]
        pub fn exit_ok(&self) -> Result<(), ExitStatusError> {
            match self.success() {
                true => Ok(()),
                false => Err(ExitStatusError(*self)),
            }
        }
        pub fn success(&self) -> bool {
            self.code() == Some(0)
        }
        pub fn code(&self) -> Option<i32> {
            self.0.code()
        }
    }
    impl fmt::Display for ExitStatus {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            self.0.fmt(f)
        }
    }

    #[derive(PartialEq, Eq, Clone, Copy, Debug)]
    #[unstable(feature = "exit_status_error")]
    pub struct ExitStatusError(ExitStatus);

    impl ExitStatusError {
        #[unstable(feature = "exit_status_error")]
        pub fn code(&self) -> Option<i32> {
            self.0.code()
        }
        #[unstable(feature = "exit_status_error")]
        pub fn code_nonzero(&self) -> Option<NonZero<i32>> {
            NonZero::new(self.0.code()?)
        }
        #[unstable(feature = "exit_status_error")]
        pub fn into_status(&self) -> ExitStatus {
            self.0
        }
    }
    impl From<ExitStatusError> for ExitStatus {
        fn from(error: ExitStatusError) -> ExitStatus {
            error.0
        }
    }
    impl fmt::Display for ExitStatusError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "process exited unsuccessfully: {}", self.0)
        }
    }
    impl crate::error::Error for ExitStatusError {}

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct ExitCode(pub(crate) sys::Code);

    impl ExitCode {
        pub const SUCCESS: ExitCode = ExitCode(sys::Code::of(0));
        pub const FAILURE: ExitCode = ExitCode(sys::Code::of(1));
        #[unstable(feature = "exitcode_exit_method")]
        pub fn exit_process(self) -> ! {
            exit(self.__number())
        }
        pub(crate) fn __number(self) -> i32 {
            self.0.number()
        }
    }
    impl From<u8> for ExitCode {
        fn from(code: u8) -> ExitCode {
            ExitCode(sys::Code::of(code))
        }
    }

    /// The types `main` may return.
    pub trait Termination {
        fn report(self) -> ExitCode;
    }
    impl Termination for () {
        fn report(self) -> ExitCode {
            ExitCode::SUCCESS
        }
    }
    impl Termination for ! {
        fn report(self) -> ExitCode {
            self
        }
    }
    impl Termination for ExitCode {
        fn report(self) -> ExitCode {
            self
        }
    }
    impl<T: Termination, E: fmt::Debug> Termination for Result<T, E> {
        fn report(self) -> ExitCode {
            match self {
                Ok(value) => value.report(),
                Err(error) => {
                    let message = format_args!("Error: {error:?}\n");
                    if !io::__write_captured(message) {
                        // There is nobody left who could be told of a failure.
                        let _ = io::stderr().write_fmt(message);
                    }
                    ExitCode::FAILURE
                }
            }
        }
    }

    unsafe extern "C" {
        #[link_name = "exit"]
        fn c_exit(status: i32) -> !;
        #[link_name = "abort"]
        fn c_abort() -> !;
    }

    pub fn exit(code: i32) -> ! {
        io::__finish_output();
        crate::thread::__at_exit::run();
        unsafe { c_exit(code) }
    }
    pub fn abort() -> ! {
        unsafe { c_abort() }
    }
    pub fn id() -> u32 {
        sys::id()
    }
}

#[cfg(unix)]
pub mod __process_unix {
    use crate::collections::BTreeMap;
    use crate::ffi::{CString, OsStr, OsString, c_char, c_int, c_void};
    use crate::fmt;
    use crate::fs::File;
    use crate::io::{self, Error, ErrorKind, Read, Write};
    use crate::mem::MaybeUninit;
    use crate::os::fd::{AsFd, AsRawFd, FromRawFd, OwnedFd};
    use crate::os::unix::ffi::{OsStrExt, OsStringExt};
    use crate::os::unix::process::{CommandExt, ExitStatusExt};
    use crate::path::Path;
    use crate::process::{self, __Environment, ExitStatus};
    use crate::ptr;

    pub type Owned = OwnedFd;

    const SIGPIPE: c_int = 13;
    const EPERM: i32 = 1;
    const EINVAL: i32 = 22;

    /// Room for the attributes, the actions, and the signal sets of `posix_spawn`.
    type Opaque = MaybeUninit<[u64; 48]>;

    unsafe extern "C" {
        #[cfg(target_os = "macos")]
        fn _NSGetEnviron() -> *mut *const *const c_char;
        #[cfg(not(target_os = "macos"))]
        static mut environ: *const *const c_char;
        fn _exit(status: c_int) -> !;
        fn getpid() -> c_int;
        fn getppid() -> c_int;
        fn fork() -> c_int;
        fn execvp(file: *const c_char, argv: *const *const c_char) -> c_int;
        fn waitpid(pid: c_int, status: *mut c_int, options: c_int) -> c_int;
        fn kill(pid: c_int, signal: c_int) -> c_int;
        #[cfg(target_os = "linux")]
        fn pipe2(fds: *mut c_int, flags: c_int) -> c_int;
        #[cfg(not(target_os = "linux"))]
        fn pipe(fds: *mut c_int) -> c_int;
        fn fcntl(fd: c_int, command: c_int, ...) -> c_int;
        fn dup2(old: c_int, new: c_int) -> c_int;
        fn chdir(path: *const c_char) -> c_int;
        fn setgroups(count: usize, groups: *const u32) -> c_int;
        fn setgid(id: u32) -> c_int;
        fn setuid(id: u32) -> c_int;
        fn setpgid(pid: c_int, group: c_int) -> c_int;
        fn setsid() -> c_int;
        fn chroot(path: *const c_char) -> c_int;
        fn signal(number: c_int, handler: usize) -> usize;
        fn ioctl(fd: c_int, request: u64, ...) -> c_int;
        fn poll(fds: *mut PollFd, count: crate::ffi::c_ulong, timeout: c_int) -> c_int;
        fn sigemptyset(set: *mut Opaque) -> c_int;
        fn sigaddset(set: *mut Opaque, signal: c_int) -> c_int;
        fn posix_spawnattr_init(attributes: *mut Opaque) -> c_int;
        fn posix_spawnattr_destroy(attributes: *mut Opaque) -> c_int;
        fn posix_spawnattr_setflags(attributes: *mut Opaque, flags: i16) -> c_int;
        fn posix_spawnattr_setpgroup(attributes: *mut Opaque, group: c_int) -> c_int;
        fn posix_spawnattr_setsigdefault(attributes: *mut Opaque, set: *const Opaque) -> c_int;
        fn posix_spawn_file_actions_init(actions: *mut Opaque) -> c_int;
        fn posix_spawn_file_actions_destroy(actions: *mut Opaque) -> c_int;
        fn posix_spawn_file_actions_adddup2(actions: *mut Opaque, old: c_int, new: c_int) -> c_int;
        fn posix_spawnp(
            pid: *mut c_int,
            file: *const c_char,
            actions: *const Opaque,
            attributes: *const Opaque,
            argv: *const *const c_char,
            envp: *const *const c_char,
        ) -> c_int;
        fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    }

    #[repr(C)]
    struct PollFd {
        fd: c_int,
        events: i16,
        revents: i16,
    }

    fn check(result: c_int) -> io::Result<c_int> {
        match result {
            -1 => Err(Error::last_os_error()),
            _ => Ok(result),
        }
    }

    fn retry(mut call: impl FnMut() -> c_int) -> io::Result<c_int> {
        loop {
            match check(call()) {
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                result => return result,
            }
        }
    }

    /// The result of a function that returns the number of its error.
    fn check_code(code: c_int) -> io::Result<()> {
        match code {
            0 => Ok(()),
            _ => Err(Error::from_raw_os_error(code)),
        }
    }

    pub fn id() -> u32 {
        unsafe { getpid() as u32 }
    }
    pub fn parent_id() -> u32 {
        unsafe { getppid() as u32 }
    }

    /// The place of the list of variables.
    fn environment() -> *mut *const *const c_char {
        #[cfg(target_os = "macos")]
        return unsafe { _NSGetEnviron() };
        #[cfg(not(target_os = "macos"))]
        return &raw mut environ;
    }

    #[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
    pub struct Key(OsString);

    impl Key {
        pub fn new(name: &OsStr) -> Key {
            Key(name.into())
        }
        pub fn name(&self) -> &OsStr {
            &self.0
        }
    }

    #[derive(Clone, Copy, Default, PartialEq, Eq)]
    pub struct Code(u8);

    impl fmt::Debug for Code {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("unix_exit_status").field(&self.0).finish()
        }
    }

    impl Code {
        pub const fn of(code: u8) -> Code {
            Code(code)
        }
        pub fn number(self) -> i32 {
            self.0.into()
        }
    }

    pub enum Stdio {
        Inherit,
        Null,
        Piped,
        Owned(OwnedFd),
        /// The descriptor with this number of this process.
        Standard(c_int),
    }

    impl fmt::Debug for Stdio {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Stdio::Inherit => f.write_str("Inherit"),
                Stdio::Null => f.write_str("Null"),
                Stdio::Piped => f.write_str("MakePipe"),
                Stdio::Owned(fd) => f.debug_tuple("Fd").field(fd).finish(),
                Stdio::Standard(fd) => f.debug_tuple("StaticFd").field(fd).finish(),
            }
        }
    }

    /// What a child has as one of its standard streams.
    enum Stream {
        Same,
        /// A descriptor that the command keeps.
        Kept(c_int),
        Own(OwnedFd),
    }

    impl Stream {
        fn fd(&self) -> Option<c_int> {
            match self {
                Stream::Same => None,
                Stream::Kept(fd) => Some(*fd),
                Stream::Own(fd) => Some(fd.as_raw_fd()),
            }
        }
    }

    pub fn new_pipe() -> io::Result<(OwnedFd, OwnedFd)> {
        const CLOEXEC: c_int = 0x8_0000;
        let mut fds = [0; 2];
        #[cfg(target_os = "linux")]
        check(unsafe { pipe2(fds.as_mut_ptr(), CLOEXEC) })?;
        #[cfg(not(target_os = "linux"))]
        check(unsafe { pipe(fds.as_mut_ptr()) })?;
        let [reader, writer] = fds.map(|fd| unsafe { OwnedFd::from_raw_fd(fd) });
        #[cfg(not(target_os = "linux"))]
        for fd in fds {
            const F_SETFD: c_int = 2;
            const FD_CLOEXEC: c_int = 1;
            check(unsafe { fcntl(fd, F_SETFD, FD_CLOEXEC) })?;
        }
        Ok((reader, writer))
    }

    impl Stdio {
        /// The stream of the child, and the other end of its pipe.
        fn open(&self, is_input: bool) -> io::Result<(Stream, Option<File>)> {
            Ok(match self {
                Stdio::Inherit => (Stream::Same, None),
                // The numbers of the standard streams change before the program starts.
                Stdio::Owned(fd) if fd.as_raw_fd() <= 2 => (Stream::Own(fd.try_clone()?), None),
                Stdio::Owned(fd) => (Stream::Kept(fd.as_raw_fd()), None),
                Stdio::Standard(fd) => {
                    let fd = unsafe { crate::os::fd::BorrowedFd::borrow_raw(*fd) };
                    (Stream::Own(fd.try_clone_to_owned()?), None)
                }
                Stdio::Null => {
                    let mut options = File::options();
                    let null = options.read(is_input).write(!is_input).open("/dev/null")?;
                    (Stream::Own(null.into()), None)
                }
                Stdio::Piped => {
                    let (reader, writer) = new_pipe()?;
                    let (theirs, ours) = match is_input {
                        true => (reader, writer),
                        false => (writer, reader),
                    };
                    (Stream::Own(theirs), Some(File::from(ours)))
                }
            })
        }
    }

    type PreExec = Box<dyn FnMut() -> io::Result<()> + Send + Sync>;

    pub struct Command {
        program: CString,
        args: Vec<CString>,
        pub(crate) env: __Environment,
        dir: Option<CString>,
        root: Option<CString>,
        uid: Option<u32>,
        gid: Option<u32>,
        groups: Option<Box<[u32]>>,
        process_group: Option<c_int>,
        is_leader: bool,
        /// A text with a zero byte cannot be passed on.
        has_nul: bool,
        pre_exec: Vec<PreExec>,
        pub(crate) streams: [Option<Stdio>; 3],
    }

    pub type Arg = CString;

    pub fn as_text(text: &CString) -> &OsStr {
        OsStr::from_bytes(text.as_bytes())
    }

    /// The texts with a null pointer at the end.
    fn pointers(texts: &[CString]) -> Vec<*const c_char> {
        texts.iter().map(|t| t.as_ptr()).chain([ptr::null()]).collect()
    }

    impl Command {
        pub fn new(program: &OsStr) -> Command {
            let mut command = Command {
                program: CString::default(),
                args: Vec::new(),
                env: __Environment::default(),
                dir: None,
                root: None,
                uid: None,
                gid: None,
                groups: None,
                process_group: None,
                is_leader: false,
                has_nul: false,
                pre_exec: Vec::new(),
                streams: [None, None, None],
            };
            command.program = command.text(program);
            command.args.push(command.program.clone());
            command
        }

        fn text(&mut self, text: &OsStr) -> CString {
            CString::new(text.as_bytes()).unwrap_or_else(|_| {
                self.has_nul = true;
                c"<string-with-nul>".into()
            })
        }
        pub fn arg(&mut self, arg: &OsStr) {
            let arg = self.text(arg);
            self.args.push(arg);
        }
        pub fn current_dir(&mut self, dir: &Path) {
            self.dir = Some(self.text(dir.as_os_str()));
        }
        pub fn program(&self) -> &OsStr {
            as_text(&self.program)
        }
        pub fn args(&self) -> &[CString] {
            &self.args[1..]
        }
        pub fn get_current_dir(&self) -> Option<&Path> {
            self.dir.as_ref().map(|dir| Path::new(as_text(dir)))
        }

        pub fn show_program(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            if self.program != self.args[0] {
                write!(f, "[{:?}] ", self.program)?;
            }
            write!(f, "{:?}", self.args[0])
        }
        pub fn show_parts(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let mut shown = f.debug_struct("Command");
            shown.field("program", &self.program).field("args", &self.args);
            macro_rules! optional {
                ($($name:literal $value:expr;)*) => { $(
                    if $value.is_some() {
                        shown.field($name, &$value);
                    }
                )* };
            }
            optional! {
                "cwd" self.dir;
                "uid" self.uid;
                "gid" self.gid;
                "groups" self.groups;
                "stdin" self.streams[0];
                "stdout" self.streams[1];
                "stderr" self.streams[2];
                "pgroup" self.process_group;
            }
            shown.finish()
        }

        /// The list of variables for the child if it differs from that of this process.
        fn variables(&mut self) -> Option<Vec<CString>> {
            if self.env.is_unchanged() {
                return None;
            }
            let all: BTreeMap<Key, OsString> = self.env.all();
            let entry = |(Key(name), value): (Key, OsString)| {
                let mut entry = name.into_vec();
                entry.push(b'=');
                entry.extend(value.into_vec());
                self.text(OsStr::from_bytes(&entry))
            };
            Some(all.into_iter().map(entry).collect())
        }

        fn open_streams(
            &self,
            stdin: Stdio,
            others: Stdio,
        ) -> io::Result<([Stream; 3], [Option<File>; 3])> {
            let [input, output, error] = &self.streams;
            let (stdin, ours0) = input.as_ref().unwrap_or(&stdin).open(true)?;
            let (stdout, ours1) = output.as_ref().unwrap_or(&others).open(false)?;
            let (stderr, ours2) = error.as_ref().unwrap_or(&others).open(false)?;
            Ok(([stdin, stdout, stderr], [ours0, ours1, ours2]))
        }

        fn has_nul() -> Error {
            Error::__const(ErrorKind::InvalidInput, "nul byte found in provided data")
        }

        pub fn spawn(
            &mut self,
            stdin: Stdio,
            others: Stdio,
        ) -> io::Result<(Process, [Option<File>; 3])> {
            let variables = self.variables();
            if self.has_nul {
                return Err(Command::has_nul());
            }
            let argv = pointers(&self.args);
            let envp = variables.as_deref().map(pointers);
            let (theirs, ours) = self.open_streams(stdin, others)?;
            if let Some(pid) = self.posix_spawn(&theirs, &argv, envp.as_deref())? {
                return Ok((Process { pid, status: None }, ours));
            }
            // The child reports the error if the program does not start. Otherwise its end is
            // closed when the program starts.
            let (input, output) = new_pipe()?;
            let pid = check(unsafe { fork() })?;
            if pid == 0 {
                drop(input);
                let error = unsafe { self.replace_process(&theirs, &argv, envp.as_deref()) };
                let code = error.raw_os_error().unwrap_or(EINVAL);
                let _ = File::from(output).write_all(&code.to_ne_bytes());
                unsafe { _exit(1) };
            }
            drop(output);
            let mut child = Process { pid, status: None };
            let mut code = Vec::new();
            File::from(input).read_to_end(&mut code)?;
            match <[u8; 4]>::try_from(&code[..]) {
                Ok(code) => {
                    child.wait()?;
                    Err(Error::from_raw_os_error(i32::from_ne_bytes(code)))
                }
                Err(_) => Ok((child, ours)),
            }
        }

        pub fn exec(&mut self) -> Error {
            let variables = self.variables();
            if self.has_nul {
                return Command::has_nul();
            }
            let argv = pointers(&self.args);
            let envp = variables.as_deref().map(pointers);
            match self.open_streams(Stdio::Inherit, Stdio::Inherit) {
                Ok((theirs, _)) => unsafe {
                    self.replace_process(&theirs, &argv, envp.as_deref())
                },
                Err(e) => e,
            }
        }

        /// Sets up this process and starts the program in it. Returns only if that fails.
        ///
        /// # Safety
        /// In a forked child it calls only functions that a signal handler could call.
        unsafe fn replace_process(
            &mut self,
            streams: &[Stream; 3],
            argv: &[*const c_char],
            envp: Option<&[*const c_char]>,
        ) -> Error {
            let mut attempt = || -> io::Result<()> {
                for (number, stream) in streams.iter().enumerate() {
                    if let Some(fd) = stream.fd() {
                        retry(|| unsafe { dup2(fd, number as c_int) })?;
                    }
                }
                if let Some(groups) = &self.groups {
                    check(unsafe { setgroups(groups.len(), groups.as_ptr()) })?;
                }
                if let Some(gid) = self.gid {
                    check(unsafe { setgid(gid) })?;
                }
                if let Some(uid) = self.uid {
                    // Another user does not keep the groups of this one; only root has them to lose.
                    if self.groups.is_none()
                        && let Err(e) = check(unsafe { setgroups(0, ptr::null()) })
                        && e.raw_os_error() != Some(EPERM)
                    {
                        return Err(e);
                    }
                    check(unsafe { setuid(uid) })?;
                }
                if let Some(root) = &self.root {
                    check(unsafe { chroot(root.as_ptr()) })?;
                }
                if let Some(dir) = &self.dir {
                    check(unsafe { chdir(dir.as_ptr()) })?;
                }
                if let Some(group) = self.process_group {
                    check(unsafe { setpgid(0, group) })?;
                }
                if self.is_leader {
                    check(unsafe { setsid() })?;
                }
                // Programs do not expect that the signal is ignored.
                unsafe { signal(SIGPIPE, 0) };
                self.pre_exec.iter_mut().try_for_each(|f| f())
            };
            if let Err(e) = attempt() {
                return e;
            }
            let place = environment();
            let before = unsafe { *place };
            if let Some(envp) = envp {
                unsafe { *place = envp.as_ptr() };
            }
            unsafe { execvp(self.program.as_ptr(), argv.as_ptr()) };
            let error = Error::last_os_error();
            unsafe { *place = before };
            error
        }

        /// Starts the program without a copy of this process if the system can set it up.
        fn posix_spawn(
            &self,
            streams: &[Stream; 3],
            argv: &[*const c_char],
            envp: Option<&[*const c_char]>,
        ) -> io::Result<Option<c_int>> {
            const SETPGROUP: i16 = 2;
            const SETSIGDEF: i16 = 4;
            type AddChdir = unsafe extern "C" fn(*mut Opaque, *const c_char) -> c_int;

            let program = self.program.as_bytes();
            let is_path = program.contains(&b'/');
            let is_special = self.uid.is_some()
                || self.gid.is_some()
                || self.groups.is_some()
                || self.root.is_some()
                || self.is_leader
                || !self.pre_exec.is_empty()
                // The search uses the variables of this process.
                || self.env.changes_path() && !is_path;
            if is_special {
                return Ok(None);
            }
            let mut add_chdir = None;
            if let Some(dir) = &self.dir {
                // macOS looks for a relative path from the directory of the child.
                if cfg!(target_os = "macos") && is_path && program[0] != b'/' {
                    return Ok(None);
                }
                let anywhere = if cfg!(target_os = "macos") { -2isize as *mut c_void } else { ptr::null_mut() };
                let name = c"posix_spawn_file_actions_addchdir_np";
                let found = unsafe { dlsym(anywhere, name.as_ptr()) };
                if found.is_null() {
                    return Ok(None);
                }
                // SAFETY: the function has this type.
                let function = unsafe { crate::mem::transmute::<*mut c_void, AddChdir>(found) };
                add_chdir = Some((function, dir));
            }

            struct Prepared(Opaque, unsafe extern "C" fn(*mut Opaque) -> c_int);
            impl Drop for Prepared {
                fn drop(&mut self) {
                    unsafe { (self.1)(&mut self.0) };
                }
            }
            let mut attributes = Opaque::uninit();
            check_code(unsafe { posix_spawnattr_init(&mut attributes) })?;
            let mut attributes = Prepared(attributes, posix_spawnattr_destroy);
            let mut actions = Opaque::uninit();
            check_code(unsafe { posix_spawn_file_actions_init(&mut actions) })?;
            let mut actions = Prepared(actions, posix_spawn_file_actions_destroy);

            for (number, stream) in streams.iter().enumerate() {
                if let Some(fd) = stream.fd() {
                    let number = number as c_int;
                    check_code(unsafe {
                        posix_spawn_file_actions_adddup2(&mut actions.0, fd, number)
                    })?;
                }
            }
            if let Some((add_chdir, dir)) = add_chdir {
                check_code(unsafe { add_chdir(&mut actions.0, dir.as_ptr()) })?;
            }
            let mut flags = SETSIGDEF;
            let mut signals = Opaque::uninit();
            check(unsafe { sigemptyset(&mut signals) })?;
            check(unsafe { sigaddset(&mut signals, SIGPIPE) })?;
            check_code(unsafe { posix_spawnattr_setsigdefault(&mut attributes.0, &signals) })?;
            if let Some(group) = self.process_group {
                flags |= SETPGROUP;
                check_code(unsafe { posix_spawnattr_setpgroup(&mut attributes.0, group) })?;
            }
            check_code(unsafe { posix_spawnattr_setflags(&mut attributes.0, flags) })?;
            let envp = envp.map_or_else(|| unsafe { *environment() }, <[_]>::as_ptr);
            let mut pid = 0;
            check_code(unsafe {
                posix_spawnp(
                    &mut pid,
                    self.program.as_ptr(),
                    &actions.0,
                    &attributes.0,
                    argv.as_ptr(),
                    envp,
                )
            })?;
            Ok(Some(pid))
        }
    }

    impl CommandExt for process::Command {
        fn uid(&mut self, id: u32) -> &mut process::Command {
            self.__sys().uid = Some(id);
            self
        }
        fn gid(&mut self, id: u32) -> &mut process::Command {
            self.__sys().gid = Some(id);
            self
        }
        fn groups(&mut self, groups: &[u32]) -> &mut process::Command {
            self.__sys().groups = Some(groups.into());
            self
        }
        unsafe fn pre_exec<F>(&mut self, f: F) -> &mut process::Command
        where
            F: FnMut() -> io::Result<()> + Send + Sync + 'static,
        {
            self.__sys().pre_exec.push(Box::new(f));
            self
        }
        fn exec(&mut self) -> Error {
            self.__sys().exec()
        }
        fn arg0<S: AsRef<OsStr>>(&mut self, arg: S) -> &mut process::Command {
            let command = self.__sys();
            command.args[0] = command.text(arg.as_ref());
            self
        }
        fn process_group(&mut self, pgroup: i32) -> &mut process::Command {
            self.__sys().process_group = Some(pgroup);
            self
        }
        fn chroot<P: AsRef<Path>>(&mut self, dir: P) -> &mut process::Command {
            let command = self.__sys();
            command.root = Some(command.text(dir.as_ref().as_os_str()));
            if command.dir.is_none() {
                command.dir = Some(c"/".into());
            }
            self
        }
        fn setsid(&mut self, setsid: bool) -> &mut process::Command {
            self.__sys().is_leader = setsid;
            self
        }
    }

    pub struct Process {
        pid: c_int,
        /// The number can belong to another process once the child was waited for.
        status: Option<Status>,
    }

    impl Process {
        pub fn id(&self) -> u32 {
            self.pid as u32
        }
        pub fn kill(&mut self) -> io::Result<()> {
            const SIGKILL: c_int = 9;
            self.send_signal(SIGKILL)
        }
        pub fn send_signal(&self, signal: c_int) -> io::Result<()> {
            match self.status {
                Some(_) => Ok(()),
                None => check(unsafe { kill(self.pid, signal) }).map(drop),
            }
        }
        pub fn wait(&mut self) -> io::Result<Status> {
            if let Some(status) = self.status {
                return Ok(status);
            }
            let mut status = 0;
            retry(|| unsafe { waitpid(self.pid, &mut status, 0) })?;
            Ok(*self.status.insert(Status(status)))
        }
        pub fn try_wait(&mut self) -> io::Result<Option<Status>> {
            const WNOHANG: c_int = 1;
            if self.status.is_none() {
                let mut status = 0;
                if check(unsafe { waitpid(self.pid, &mut status, WNOHANG) })? != 0 {
                    self.status = Some(Status(status));
                }
            }
            Ok(self.status)
        }
    }

    impl crate::os::unix::process::ChildExt for process::Child {
        fn send_signal(&self, signal: i32) -> io::Result<()> {
            self.handle.send_signal(signal)
        }
    }

    /// What `waitpid` says about a process.
    #[derive(PartialEq, Eq, Clone, Copy, Default)]
    pub struct Status(c_int);

    impl Status {
        /// The number in the second byte that stands for a process that goes on.
        const CONTINUED: c_int = 0x13;

        pub fn code(self) -> Option<i32> {
            (self.0 & 0x7f == 0).then_some(self.0 >> 8 & 0xff)
        }
        fn signal(self) -> Option<i32> {
            let signal = self.0 & 0x7f;
            (signal != 0 && signal != 0x7f).then_some(signal)
        }
        fn is_continued(self) -> bool {
            match cfg!(target_os = "macos") {
                true => self.0 & 0xff == 0x7f && self.0 >> 8 == Status::CONTINUED,
                false => self.0 == 0xffff,
            }
        }
        fn stopped_signal(self) -> Option<i32> {
            let low = self.0 & if cfg!(target_os = "macos") { 0x7f } else { 0xff };
            (low == 0x7f && !self.is_continued()).then_some(self.0 >> 8 & 0xff)
        }
    }

    impl fmt::Debug for Status {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("unix_wait_status").field(&self.0).finish()
        }
    }

    impl fmt::Display for Status {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            if let Some(code) = self.code() {
                write!(f, "exit status: {code}")
            } else if let Some(signal) = self.signal() {
                let dumped = if self.0 & 0x80 != 0 { " (core dumped)" } else { "" };
                write!(f, "signal: {signal}{}{dumped}", Named(signal))
            } else if let Some(signal) = self.stopped_signal() {
                write!(f, "stopped (not terminated) by signal: {signal}{}", Named(signal))
            } else if self.is_continued() {
                write!(f, "continued (WIFCONTINUED)")
            } else {
                write!(f, "unrecognised wait status: {} {:#x}", self.0, self.0)
            }
        }
    }

    /// The name of a signal in parentheses.
    struct Named(c_int);

    impl fmt::Display for Named {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            #[cfg(target_os = "macos")]
            const NAMES: [&str; 31] = [
                "HUP", "INT", "QUIT", "ILL", "TRAP", "ABRT", "EMT", "FPE", "KILL", "BUS", "SEGV",
                "SYS", "PIPE", "ALRM", "TERM", "URG", "STOP", "TSTP", "CONT", "CHLD", "TTIN",
                "TTOU", "IO", "XCPU", "XFSZ", "VTALRM", "PROF", "WINCH", "INFO", "USR1", "USR2",
            ];
            #[cfg(not(target_os = "macos"))]
            const NAMES: [&str; 31] = [
                "HUP", "INT", "QUIT", "ILL", "TRAP", "ABRT", "BUS", "FPE", "KILL", "USR1", "SEGV",
                "USR2", "PIPE", "ALRM", "TERM", "STKFLT", "CHLD", "CONT", "STOP", "TSTP", "TTIN",
                "TTOU", "URG", "XCPU", "XFSZ", "VTALRM", "PROF", "WINCH", "IO", "PWR", "SYS",
            ];
            match NAMES.get(self.0 as usize - 1) {
                Some(name) => write!(f, " (SIG{name})"),
                None => Ok(()),
            }
        }
    }

    impl ExitStatusExt for ExitStatus {
        fn from_raw(raw: i32) -> ExitStatus {
            ExitStatus(Status(raw))
        }
        fn signal(&self) -> Option<i32> {
            self.0.signal()
        }
        fn core_dumped(&self) -> bool {
            self.0.signal().is_some() && self.0.0 & 0x80 != 0
        }
        fn stopped_signal(&self) -> Option<i32> {
            self.0.stopped_signal()
        }
        fn continued(&self) -> bool {
            self.0.is_continued()
        }
        fn into_raw(self) -> i32 {
            self.0.0
        }
    }

    fn set_nonblocking(file: &File, nonblocking: bool) -> io::Result<()> {
        const FIONBIO: u64 = if cfg!(target_os = "linux") { 0x5421 } else { 0x8004_667e };
        let mut on = c_int::from(nonblocking);
        check(unsafe { ioctl(file.as_raw_fd(), FIONBIO, &raw mut on) }).map(drop)
    }

    /// Reads two pipes to their ends.
    pub fn read_both(
        (mut out, stdout): (File, &mut Vec<u8>),
        (mut err, stderr): (File, &mut Vec<u8>),
    ) -> io::Result<()> {
        const POLLIN: i16 = 1;
        // Reads what is there and tells whether that was the end.
        let read = |file: &mut File, to: &mut Vec<u8>| match file.read_to_end(to) {
            Ok(_) => Ok(true),
            Err(e) if e.kind() == ErrorKind::WouldBlock => Ok(false),
            Err(e) => Err(e),
        };
        set_nonblocking(&out, true)?;
        set_nonblocking(&err, true)?;
        let mut fds = [&out, &err].map(|file| PollFd {
            fd: file.as_fd().as_raw_fd(),
            events: POLLIN,
            revents: 0,
        });
        loop {
            retry(|| unsafe { poll(fds.as_mut_ptr(), 2, -1) })?;
            if fds[0].revents != 0 && read(&mut out, stdout)? {
                set_nonblocking(&err, false)?;
                return err.read_to_end(stderr).map(drop);
            }
            if fds[1].revents != 0 && read(&mut err, stderr)? {
                set_nonblocking(&out, false)?;
                return out.read_to_end(stdout).map(drop);
            }
        }
    }
}
