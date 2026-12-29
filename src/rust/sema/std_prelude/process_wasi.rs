/// WASI Preview 1 starts no processes. A `Command` is only there to be described.
#[cfg(target_os = "wasi")]
pub(crate) mod __process_wasi {
    use crate::ffi::{OsStr, OsString, c_int};
    use crate::fmt;
    use crate::fs::File;
    use crate::io::{self, Error};
    use crate::os::fd::OwnedFd;
    use crate::path::{Path, PathBuf};
    use crate::process::__Environment;

    pub type Owned = OwnedFd;

    pub fn id() -> u32 {
        panic!("no pids on this platform")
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

    #[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
    pub struct Code(u8);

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

    pub struct Command {
        program: OsString,
        args: Vec<OsString>,
        pub(crate) env: __Environment,
        dir: Option<PathBuf>,
        pub(crate) streams: [Option<Stdio>; 3],
    }

    pub type Arg = OsString;

    pub fn as_text(text: &OsString) -> &OsStr {
        text
    }

    impl Command {
        pub fn new(program: &OsStr) -> Command {
            Command {
                program: program.into(),
                args: Vec::new(),
                env: __Environment::default(),
                dir: None,
                streams: [None, None, None],
            }
        }
        pub fn arg(&mut self, arg: &OsStr) {
            self.args.push(arg.into());
        }
        pub fn current_dir(&mut self, dir: &Path) {
            self.dir = Some(dir.into());
        }
        pub fn program(&self) -> &OsStr {
            &self.program
        }
        pub fn args(&self) -> &[OsString] {
            &self.args
        }
        pub fn get_current_dir(&self) -> Option<&Path> {
            self.dir.as_deref()
        }
        pub fn show_program(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{:?}", self.program)
        }
        pub fn show_parts(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let mut shown = f.debug_struct("Command");
            shown.field("program", &self.program).field("args", &self.args);
            if let Some(dir) = &self.dir {
                shown.field("cwd", dir);
            }
            shown.finish()
        }
        pub fn spawn(&mut self, _: Stdio, _: Stdio) -> io::Result<(Process, [Option<File>; 3])> {
            Err(Error::__UNSUPPORTED)
        }
    }

    pub enum Process {}

    impl Process {
        pub fn id(&self) -> u32 {
            match *self {}
        }
        pub fn kill(&mut self) -> io::Result<()> {
            match *self {}
        }
        pub fn wait(&mut self) -> io::Result<Status> {
            match *self {}
        }
        pub fn try_wait(&mut self) -> io::Result<Option<Status>> {
            match *self {}
        }
    }

    /// The end of a process, of which there is only the default: a success.
    #[derive(PartialEq, Eq, Clone, Copy, Default, Debug)]
    pub struct Status;

    impl Status {
        pub fn code(self) -> Option<i32> {
            Some(0)
        }
    }
    impl fmt::Display for Status {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("exit status: 0")
        }
    }

    pub fn read_both(_: (File, &mut Vec<u8>), _: (File, &mut Vec<u8>)) -> io::Result<()> {
        Err(Error::__UNSUPPORTED)
    }
}
