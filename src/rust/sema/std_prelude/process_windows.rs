#[cfg(windows)]
pub mod __process_windows {
    use crate::cmp;
    use crate::env::{self, __filled, __wide};
    use crate::ffi::{OsStr, OsString, c_void};
    use crate::fmt;
    use crate::fs::{self, File};
    use crate::io::{self, __win_cvt, Error, ErrorKind, Read};
    use crate::mem;
    use crate::os::windows::ffi::{OsStrExt, OsStringExt};
    use crate::os::windows::io::{AsHandle, AsRawHandle, BorrowedHandle, FromRawHandle};
    use crate::os::windows::io::{IntoRawHandle, OwnedHandle, RawHandle};
    use crate::os::windows::process::{ChildExt, CommandExt, ExitCodeExt, ExitStatusExt};
    use crate::path::{Path, PathBuf};
    use crate::process::{self, __Environment, ExitCode, ExitStatus};
    use crate::ptr;
    use crate::sync::{Mutex, PoisonError};

    pub type Owned = OwnedHandle;

    /// `STARTUPINFOW`.
    #[repr(C)]
    struct StartupInfo {
        size: u32,
        reserved: *mut u16,
        desktop: *mut u16,
        title: *mut u16,
        position: [u32; 2],
        extent: [u32; 2],
        chars: [u32; 2],
        fill: u32,
        flags: u32,
        show_window: u16,
        reserved2_size: u16,
        reserved2: *mut u8,
        streams: [RawHandle; 3],
    }

    /// `PROCESS_INFORMATION`.
    #[repr(C)]
    struct ProcessInformation {
        process: RawHandle,
        thread: RawHandle,
        process_id: u32,
        thread_id: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> RawHandle;
        fn GetCurrentProcessId() -> u32;
        fn GetProcessId(process: RawHandle) -> u32;
        fn GetStdHandle(number: u32) -> RawHandle;
        fn GetFullPathNameW(path: *const u16, size: u32, full: *mut u16, name: *mut *mut u16) -> u32;
        fn GetFileAttributesW(path: *const u16) -> u32;
        fn GetSystemDirectoryW(path: *mut u16, size: u32) -> u32;
        fn GetWindowsDirectoryW(path: *mut u16, size: u32) -> u32;
        #[rustfmt::skip]
        fn CompareStringOrdinal(
            a: *const u16, a_len: i32, b: *const u16, b_len: i32, ignores_case: i32,
        ) -> i32;
        #[rustfmt::skip]
        fn DuplicateHandle(
            from: RawHandle, handle: RawHandle, to: RawHandle, copy: *mut RawHandle, access: u32,
            is_inherited: i32, options: u32,
        ) -> i32;
        #[rustfmt::skip]
        fn CreateProcessW(
            program: *const u16, line: *mut u16, process: *const c_void, thread: *const c_void,
            inherits: i32, flags: u32, environment: *const u16, dir: *const u16,
            startup: *const StartupInfo, information: *mut ProcessInformation,
        ) -> i32;
        fn TerminateProcess(process: RawHandle, code: u32) -> i32;
        fn WaitForSingleObject(handle: RawHandle, milliseconds: u32) -> u32;
        fn GetExitCodeProcess(process: RawHandle, code: *mut u32) -> i32;
    }

    pub fn id() -> u32 {
        unsafe { GetCurrentProcessId() }
    }

    /// The name of a variable. The system does not tell the case of its letters apart.
    #[derive(Clone)]
    pub struct Key {
        name: OsString,
        units: Vec<u16>,
    }

    impl Key {
        pub fn new(name: &OsStr) -> Key {
            Key { name: name.into(), units: name.encode_wide().collect() }
        }
        pub fn name(&self) -> &OsStr {
            &self.name
        }
    }
    impl Ord for Key {
        fn cmp(&self, other: &Key) -> cmp::Ordering {
            let (a, b) = (&self.units, &other.units);
            let (a_len, b_len) = (a.len() as i32, b.len() as i32);
            match unsafe { CompareStringOrdinal(a.as_ptr(), a_len, b.as_ptr(), b_len, 1) } {
                0 => panic!("comparing environment keys failed: {}", Error::last_os_error()),
                order => order.cmp(&2),
            }
        }
    }
    impl PartialOrd for Key {
        fn partial_cmp(&self, other: &Key) -> Option<cmp::Ordering> {
            Some(self.cmp(other))
        }
    }
    impl PartialEq for Key {
        fn eq(&self, other: &Key) -> bool {
            self.cmp(other).is_eq()
        }
    }
    impl Eq for Key {}

    #[derive(Clone, Copy, Default, PartialEq, Eq)]
    pub struct Code(u32);

    impl fmt::Debug for Code {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("ExitCode").field(&self.0).finish()
        }
    }
    impl Code {
        pub const fn of(code: u8) -> Code {
            Code(code as u32)
        }
        pub fn number(self) -> i32 {
            self.0 as i32
        }
    }
    impl ExitCodeExt for ExitCode {
        fn from_raw(raw: u32) -> ExitCode {
            ExitCode(Code(raw))
        }
    }

    #[derive(PartialEq, Eq, Clone, Copy, Default)]
    pub struct Status(u32);

    impl Status {
        pub fn code(self) -> Option<i32> {
            Some(self.0 as i32)
        }
    }
    impl fmt::Debug for Status {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("ExitStatus").field(&self.0).finish()
        }
    }
    impl fmt::Display for Status {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            // The codes of exceptions are known in hexadecimal.
            match self.0 >> 31 {
                0 => write!(f, "exit code: {}", self.0),
                _ => write!(f, "exit code: {:#x}", self.0),
            }
        }
    }
    impl ExitStatusExt for ExitStatus {
        fn from_raw(raw: u32) -> ExitStatus {
            ExitStatus(Status(raw))
        }
    }

    pub enum Stdio {
        Inherit,
        Null,
        Piped,
        Owned(OwnedHandle),
        /// The standard stream with this number of this process.
        Standard(i32),
    }

    /// A copy of the handle that a child inherits.
    fn inheritable(handle: BorrowedHandle<'_>) -> io::Result<OwnedHandle> {
        const DUPLICATE_SAME_ACCESS: u32 = 2;
        let mut copy = ptr::null_mut();
        // SAFETY: the call makes the handle that it returns.
        unsafe {
            let (this, handle) = (GetCurrentProcess(), handle.as_raw_handle());
            __win_cvt(DuplicateHandle(this, handle, this, &mut copy, 0, 1, DUPLICATE_SAME_ACCESS))?;
            Ok(OwnedHandle::from_raw_handle(copy))
        }
    }

    impl Stdio {
        /// The stream `number` of the child, and the other end of its pipe. A child has no
        /// stream if this process has none that it could inherit.
        fn open(&self, number: i32) -> io::Result<(Option<OwnedHandle>, Option<File>)> {
            const PIPE_SIZE: u32 = 64 * 1024;
            let is_input = number == 0;
            let standard = |number: i32| {
                let handle = unsafe { GetStdHandle((-10 - number) as u32) };
                match handle.is_null() || handle.addr() == usize::MAX {
                    true => Ok((None, None)),
                    false => {
                        let handle = unsafe { BorrowedHandle::borrow_raw(handle) };
                        Ok((Some(inheritable(handle)?), None))
                    }
                }
            };
            match self {
                Stdio::Inherit => standard(number),
                Stdio::Standard(number) => standard(*number),
                Stdio::Owned(handle) => Ok((Some(inheritable(handle.as_handle())?), None)),
                Stdio::Null => {
                    let mut options = File::options();
                    let null = options.read(is_input).write(!is_input).open(r"\\.\NUL");
                    let null = null.map_err(|e| {
                        let stream = ["stdin", "stdout", "stderr"][number as usize];
                        let text = format!("failed to open NUL device for child {stream}: {e}");
                        Error::new(e.kind(), text)
                    })?;
                    Ok((Some(inheritable(null.as_handle())?), None))
                }
                Stdio::Piped => {
                    let (reader, writer) = crate::__std_streams::pipe_of(PIPE_SIZE)?;
                    let (theirs, ours) = match is_input {
                        true => (reader, writer),
                        false => (writer, reader),
                    };
                    Ok((Some(inheritable(theirs.0.as_handle())?), Some(ours.0.into())))
                }
            }
        }
    }

    #[derive(Debug)]
    pub enum Arg {
        Regular(OsString),
        /// Goes into the command line as it is.
        Raw(OsString),
    }

    pub fn as_text(arg: &Arg) -> &OsStr {
        match arg {
            Arg::Regular(text) | Arg::Raw(text) => text,
        }
    }

    /// The text without a zero at the end.
    fn units(text: &OsStr) -> io::Result<Vec<u16>> {
        let mut units = __wide(text)?;
        units.pop();
        Ok(units)
    }

    fn invalid<T>(message: &'static str) -> io::Result<T> {
        Err(Error::__const(ErrorKind::InvalidInput, message))
    }

    impl Arg {
        /// Appends the argument so that the C runtime of the child reads it back.
        fn append(&self, line: &mut Vec<u16>, always_quotes: bool) -> io::Result<()> {
            let text = match self {
                Arg::Regular(text) => units(text)?,
                Arg::Raw(text) => {
                    line.extend(units(text)?);
                    return Ok(());
                }
            };
            let is_blank = |unit: &u16| [b' ' as u16, b'\t' as u16].contains(unit);
            let is_quoted = always_quotes || text.is_empty() || text.iter().any(is_blank);
            // Backslashes count as themselves unless a quote follows.
            quote(line, &text, is_quoted, |line, unit, backslashes| {
                if unit == QUOTE {
                    line.extend(crate::iter::repeat_n(BACKSLASH, backslashes + 1));
                }
            });
            Ok(())
        }

        /// Appends the argument for the command interpreter, which has rules of its own.
        fn append_for_script(&self, line: &mut Vec<u16>, always_quotes: bool) -> io::Result<()> {
            let Arg::Regular(arg) = self else {
                return self.append(line, always_quotes);
            };
            let text = units(arg)?;
            if text.iter().any(|unit| [b'\r' as u16, b'\n' as u16].contains(unit)) {
                return invalid("batch file arguments are invalid");
            }
            let is_plain = |c: char| match c.is_ascii() {
                true => c.is_ascii_alphanumeric() || r"#$*+-./:?@\_".contains(c),
                false => !c.is_control(),
            };
            let is_quoted = always_quotes
                || matches!(text.last(), None | Some(&BACKSLASH))
                || !char::decode_utf16(text.iter().copied()).flatten().all(is_plain);
            quote(line, &text, is_quoted, |line, unit, backslashes| {
                const PERCENT: u16 = b'%' as u16;
                match unit {
                    QUOTE => {
                        line.extend(crate::iter::repeat_n(BACKSLASH, backslashes));
                        line.push(QUOTE);
                    }
                    // An empty variable keeps `%` from starting a name.
                    PERCENT => line.extend("%%cd:~,".encode_utf16()),
                    _ => {}
                }
            });
            Ok(())
        }
    }

    const QUOTE: u16 = b'"' as u16;
    const BACKSLASH: u16 = b'\\' as u16;

    /// Appends `text`. `escape` can put something before a unit other than a backslash, and gets
    /// the number of the backslashes in front of it.
    fn quote(
        line: &mut Vec<u16>,
        text: &[u16],
        is_quoted: bool,
        escape: impl Fn(&mut Vec<u16>, u16, usize),
    ) {
        if is_quoted {
            line.push(QUOTE);
        }
        let mut backslashes = 0;
        for unit in text {
            if *unit == BACKSLASH {
                backslashes += 1;
            } else {
                escape(line, *unit, backslashes);
                backslashes = 0;
            }
            line.push(*unit);
        }
        if is_quoted {
            line.extend(crate::iter::repeat_n(BACKSLASH, backslashes));
            line.push(QUOTE);
        }
    }

    /// The absolute form of a path that ends with a zero.
    fn full(path: &[u16]) -> io::Result<Vec<u16>> {
        let get = |full, size| unsafe { GetFullPathNameW(path.as_ptr(), size, full, ptr::null_mut()) };
        __wide(&__filled(get)?)
    }

    /// The path without the `\\?\` at its start, which many programs do not know, if it means
    /// the same.
    fn without_prefix(path: Vec<u16>) -> Vec<u16> {
        const MAX_PATH: usize = 260;
        let text = |text: &str| text.encode_utf16().collect::<Vec<u16>>();
        let Some(rest) = path.strip_prefix(&text(r"\\?\")[..]) else {
            return path;
        };
        let plain = match rest.strip_prefix(&text(r"UNC\")[..]) {
            Some(share) => [&text(r"\\")[..], share].concat(),
            None if rest.get(1..3) == Some(&text(r":\")[..]) => rest.to_vec(),
            None => return path,
        };
        match full(&plain) {
            Ok(full) if full == plain && path.len() <= MAX_PATH => plain,
            _ => path,
        }
    }

    /// The path for the start of a program.
    fn program_path(path: &Path) -> io::Result<Vec<u16>> {
        let units = __wide(path.as_os_str())?;
        let prefix = path.as_os_str().as_encoded_bytes().starts_with(br"\\?\");
        if prefix || path.is_absolute() {
            return fs::__long_path(&PathBuf::from(from_wide(&without_prefix(units))));
        }
        fs::__long_path(&PathBuf::from(from_wide(&full(&units)?)))
    }
    fn from_wide(units: &[u16]) -> OsString {
        OsString::from_wide(units.strip_suffix(&[0]).unwrap_or(units))
    }

    fn existing(path: &Path) -> Option<Vec<u16>> {
        const INVALID_FILE_ATTRIBUTES: u32 = u32::MAX;
        let path = program_path(path).ok()?;
        let attributes = unsafe { GetFileAttributesW(path.as_ptr()) };
        (attributes != INVALID_FILE_ATTRIBUTES).then_some(path)
    }

    /// Finds a program as the system does, but not in the current directory, and first in the
    /// directories that the child has as its `PATH`.
    fn find_program(program: &OsStr, child_path: Option<&OsStr>) -> io::Result<Vec<u16>> {
        let bytes = program.as_encoded_bytes();
        let is_separator = |b: &u8| matches!(b, b'\\' | b'/');
        let ends_in_separator = match bytes.starts_with(br"\\?\") {
            true => bytes.last() == Some(&b'\\'),
            false => bytes.last().is_some_and(is_separator),
        };
        if bytes.is_empty() || ends_in_separator {
            return invalid("program path has no file name");
        }
        if bytes.iter().any(is_separator) {
            let has_suffix =
                bytes.last_chunk::<4>().is_some_and(|end| end.eq_ignore_ascii_case(b".exe"));
            if !has_suffix {
                let mut with_suffix = program.to_os_string();
                with_suffix.push(".exe");
                if let Some(path) = existing(Path::new(&with_suffix)) {
                    return Ok(path);
                }
            }
            return program_path(Path::new(program));
        }
        units(program)?;
        let own_path = env::var_os("PATH");
        let directories = |paths: Option<&OsStr>| -> Vec<PathBuf> {
            let all = paths.into_iter().flat_map(|paths| env::split_paths(paths));
            all.filter(|dir| !dir.as_os_str().is_empty()).collect()
        };
        let mut own_dir = env::current_exe().ok();
        own_dir.as_mut().map(PathBuf::pop);
        let system = __filled(|path, size| unsafe { GetSystemDirectoryW(path, size) });
        let windows = __filled(|path, size| unsafe { GetWindowsDirectoryW(path, size) });
        let found = directories(child_path)
            .into_iter()
            .chain(own_dir)
            .chain(system.ok().map(PathBuf::from))
            .chain(windows.ok().map(PathBuf::from))
            .chain(directories(own_path.as_deref()))
            .find_map(|mut path| {
                path.push(program);
                if !bytes.contains(&b'.') {
                    path.set_extension("exe");
                }
                existing(&path)
            });
        found.ok_or(Error::__const(ErrorKind::NotFound, "program not found"))
    }

    pub struct Command {
        program: OsString,
        pub(crate) args: Vec<Arg>,
        pub(crate) env: __Environment,
        dir: Option<OsString>,
        flags: u32,
        show_window: Option<u16>,
        always_quotes: bool,
        inherits: bool,
        pub(crate) streams: [Option<Stdio>; 3],
    }

    impl Command {
        pub fn new(program: &OsStr) -> Command {
            Command {
                program: program.into(),
                args: Vec::new(),
                env: __Environment::default(),
                dir: None,
                flags: 0,
                show_window: None,
                always_quotes: false,
                inherits: true,
                streams: [None, None, None],
            }
        }
        pub fn arg(&mut self, arg: &OsStr) {
            self.args.push(Arg::Regular(arg.into()));
        }
        pub fn current_dir(&mut self, dir: &Path) {
            self.dir = Some(dir.as_os_str().into());
        }
        pub fn program(&self) -> &OsStr {
            &self.program
        }
        pub fn args(&self) -> &[Arg] {
            &self.args
        }
        pub fn get_current_dir(&self) -> Option<&Path> {
            self.dir.as_ref().map(Path::new)
        }

        /// The program and the command line, both with a zero at the end.
        fn line(&self, child_path: Option<&OsStr>) -> io::Result<(Vec<u16>, Vec<u16>)> {
            let program = find_program(&self.program, child_path)?;
            let resolved = full(&program)?;
            let end = resolved.len().saturating_sub(5);
            let extension = String::from_utf16_lossy(&resolved[end..]).to_ascii_lowercase();
            if !matches!(&extension[..], ".bat\0" | ".cmd\0") {
                let mut line = vec![QUOTE];
                line.extend(self.program.encode_wide());
                line.push(QUOTE);
                for arg in &self.args {
                    line.push(b' ' as u16);
                    arg.append(&mut line, self.always_quotes)?;
                }
                line.push(0);
                return Ok((program, line));
            }
            let script = &program[..program.len() - 1];
            if script.contains(&QUOTE) || script.last() == Some(&BACKSLASH) {
                return invalid("Windows file names may not contain `\"` or end with `\\`");
            }
            let mut line: Vec<u16> = "cmd.exe /e:ON /v:OFF /d /c \"\"".encode_utf16().collect();
            line.extend(script);
            line.push(QUOTE);
            for arg in &self.args {
                line.push(b' ' as u16);
                arg.append_for_script(&mut line, self.always_quotes)?;
            }
            line.extend([QUOTE, 0]);
            let mut interpreter = __filled(|path, size| unsafe { GetSystemDirectoryW(path, size) })?;
            interpreter.push(r"\cmd.exe");
            Ok((__wide(&interpreter)?, line))
        }

        pub fn spawn(
            &mut self,
            stdin: Stdio,
            others: Stdio,
        ) -> io::Result<(Process, [Option<File>; 3])> {
            const CREATE_UNICODE_ENVIRONMENT: u32 = 0x400;
            const STARTF_USESHOWWINDOW: u32 = 1;
            const STARTF_USESTDHANDLES: u32 = 0x100;
            /// Held while there are handles that every child would inherit.
            static LOCK: Mutex<()> = Mutex::new(());

            let environment = (!self.env.is_unchanged()).then(|| self.env.all());
            let path = environment.as_ref().and_then(|all| all.get(&Key::new(OsStr::new("PATH"))));
            let child_path = path.filter(|_| self.env.changes_path()).map(|path| &**path);
            let (program, mut line) = self.line(child_path)?;
            let mut block = Vec::new();
            for (key, value) in environment.iter().flatten() {
                block.extend(units(&key.name)?);
                block.push(b'=' as u16);
                block.extend(__wide(value)?);
            }
            // The list ends with an empty text, also if there is nothing else.
            block.extend([0, 0]);
            let dir = self.dir.as_ref().map(|dir| __wide(dir).map(without_prefix)).transpose()?;

            let _guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
            let (mut theirs, mut ours) = ([None, None, None], [None, None, None]);
            for (i, stream) in self.streams.iter().enumerate() {
                let default = if i == 0 { &stdin } else { &others };
                (theirs[i], ours[i]) = stream.as_ref().unwrap_or(default).open(i as i32)?;
            }
            // SAFETY: zeros are valid for all parts of both.
            let (mut startup, mut started) =
                unsafe { (mem::zeroed::<StartupInfo>(), mem::zeroed::<ProcessInformation>()) };
            startup.size = size_of::<StartupInfo>() as u32;
            if theirs.iter().any(Option::is_some) {
                startup.flags |= STARTF_USESTDHANDLES;
                let raw = |handle: &Option<OwnedHandle>| {
                    handle.as_ref().map_or(ptr::null_mut(), OwnedHandle::as_raw_handle)
                };
                startup.streams = [raw(&theirs[0]), raw(&theirs[1]), raw(&theirs[2])];
            }
            if let Some(show_window) = self.show_window {
                startup.flags |= STARTF_USESHOWWINDOW;
                startup.show_window = show_window;
            }
            __win_cvt(unsafe {
                CreateProcessW(
                    program.as_ptr(),
                    line.as_mut_ptr(),
                    ptr::null(),
                    ptr::null(),
                    self.inherits.into(),
                    self.flags | CREATE_UNICODE_ENVIRONMENT,
                    environment.map_or(ptr::null(), |_| block.as_ptr()),
                    dir.as_ref().map_or(ptr::null(), |dir| dir.as_ptr()),
                    &startup,
                    &mut started,
                )
            })?;
            // SAFETY: the call has made both handles.
            let (handle, thread) = unsafe {
                let handle = OwnedHandle::from_raw_handle(started.process);
                (handle, OwnedHandle::from_raw_handle(started.thread))
            };
            Ok((Process { handle, thread }, ours))
        }
    }

    impl fmt::Debug for Command {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            self.program.fmt(f)?;
            for arg in &self.args {
                f.write_str(" ")?;
                match arg {
                    Arg::Regular(text) => text.fmt(f)?,
                    Arg::Raw(text) => f.write_str(&text.to_string_lossy())?,
                }
            }
            Ok(())
        }
    }

    impl CommandExt for process::Command {
        fn creation_flags(&mut self, flags: u32) -> &mut process::Command {
            self.__sys().flags = flags;
            self
        }
        fn show_window(&mut self, cmd_show: u16) -> &mut process::Command {
            self.__sys().show_window = Some(cmd_show);
            self
        }
        fn force_quotes(&mut self, enabled: bool) -> &mut process::Command {
            self.__sys().always_quotes = enabled;
            self
        }
        fn raw_arg<S: AsRef<OsStr>>(&mut self, text_to_append_as_is: S) -> &mut process::Command {
            self.__sys().args.push(Arg::Raw(text_to_append_as_is.as_ref().into()));
            self
        }
        fn async_pipes(&mut self, _always_async: bool) -> &mut process::Command {
            self
        }
        fn inherit_handles(&mut self, inherit_handles: bool) -> &mut process::Command {
            self.__sys().inherits = inherit_handles;
            self
        }
    }

    pub struct Process {
        handle: OwnedHandle,
        thread: OwnedHandle,
    }

    impl Process {
        pub fn id(&self) -> u32 {
            unsafe { GetProcessId(self.handle.as_raw_handle()) }
        }
        pub fn kill(&mut self) -> io::Result<()> {
            const ERROR_ACCESS_DENIED: i32 = 5;
            match __win_cvt(unsafe { TerminateProcess(self.handle.as_raw_handle(), 1) }) {
                // The process has ended before.
                Err(e)
                    if e.raw_os_error() == Some(ERROR_ACCESS_DENIED) && self.try_wait().is_ok() =>
                {
                    Ok(())
                }
                result => result,
            }
        }
        /// Waits for the end, and returns nothing if it does not come in time.
        fn wait_for(&self, milliseconds: u32) -> io::Result<Option<Status>> {
            const WAIT_TIMEOUT: u32 = 258;
            match unsafe { WaitForSingleObject(self.handle.as_raw_handle(), milliseconds) } {
                0 => {
                    let mut code = 0;
                    __win_cvt(unsafe { GetExitCodeProcess(self.handle.as_raw_handle(), &mut code) })?;
                    Ok(Some(Status(code)))
                }
                WAIT_TIMEOUT => Ok(None),
                _ => Err(Error::last_os_error()),
            }
        }
        pub fn wait(&mut self) -> io::Result<Status> {
            loop {
                if let Some(status) = self.wait_for(u32::MAX)? {
                    return Ok(status);
                }
            }
        }
        pub fn try_wait(&mut self) -> io::Result<Option<Status>> {
            self.wait_for(0)
        }
    }

    impl ChildExt for process::Child {
        fn main_thread_handle(&self) -> BorrowedHandle<'_> {
            self.handle.thread.as_handle()
        }
    }
    impl AsRawHandle for process::Child {
        fn as_raw_handle(&self) -> RawHandle {
            self.handle.handle.as_raw_handle()
        }
    }
    impl AsHandle for process::Child {
        fn as_handle(&self) -> BorrowedHandle<'_> {
            self.handle.handle.as_handle()
        }
    }
    impl IntoRawHandle for process::Child {
        fn into_raw_handle(self) -> RawHandle {
            OwnedHandle::from(self).into_raw_handle()
        }
    }
    impl From<process::Child> for OwnedHandle {
        fn from(child: process::Child) -> OwnedHandle {
            child.handle.handle
        }
    }
    impl FromRawHandle for process::Stdio {
        unsafe fn from_raw_handle(handle: RawHandle) -> process::Stdio {
            unsafe { OwnedHandle::from_raw_handle(handle) }.into()
        }
    }

    /// Reads both streams to their ends.
    pub fn read_both(
        (mut out, stdout): (File, &mut Vec<u8>),
        (mut err, stderr): (File, &mut Vec<u8>),
    ) -> io::Result<()> {
        // A child that waits because one pipe is full does not end the other.
        crate::thread::scope(|s| {
            let other = s.spawn(move || err.read_to_end(stderr));
            let result = out.read_to_end(stdout);
            let other = other.join().unwrap_or_else(|e| crate::panic::resume_unwind(e));
            result.and(other).map(drop)
        })
    }
}
