pub mod backtrace {
    use crate::__frames::{Frame, trace};
    use crate::env;
    use crate::fmt;
    use crate::hint::black_box;
    use crate::path::{MAIN_SEPARATOR, Path, PathBuf};
    use crate::sync::atomic::{AtomicU8, Ordering};
    use crate::vec::Vec;

    #[non_exhaustive]
    #[derive(PartialEq, Eq, Debug)]
    pub enum BacktraceStatus {
        Unsupported,
        Disabled,
        Captured,
    }

    /// The calls of a thread that have not returned.
    pub struct Backtrace {
        inner: Inner,
    }

    enum Inner {
        Unsupported,
        Disabled,
        /// All frames, and the number of those that belong to the capture.
        Captured(Vec<BacktraceFrame>, usize),
    }

    #[unstable(feature = "backtrace_frames")]
    pub struct BacktraceFrame {
        /// The address behind the call.
        address: usize,
    }

    impl Backtrace {
        fn is_enabled() -> bool {
            static IS_ENABLED: AtomicU8 = AtomicU8::new(0);
            match IS_ENABLED.load(Ordering::Relaxed) {
                0 => {}
                known => return known == 2,
            }
            let asked = env::var("RUST_LIB_BACKTRACE").or_else(|_| env::var("RUST_BACKTRACE"));
            let is_enabled = asked.is_ok_and(|value| value != "0");
            IS_ENABLED.store(1 + is_enabled as u8, Ordering::Relaxed);
            is_enabled
        }

        #[inline(never)]
        pub fn capture() -> Backtrace {
            match Self::is_enabled() {
                true => Self::create(Self::capture),
                false => Self::disabled(),
            }
        }

        #[inline(never)]
        pub fn force_capture() -> Backtrace {
            Self::create(Self::force_capture)
        }

        pub const fn disabled() -> Backtrace {
            Backtrace { inner: Inner::Disabled }
        }

        /// The frames, of which those up to that of `by` belong to the capture.
        #[inline(never)]
        fn create(by: fn() -> Backtrace) -> Backtrace {
            let mut frames = Vec::new();
            let mut own = 0;
            trace(&mut |address| {
                frames.push(BacktraceFrame { address });
                if own == 0 && Frame::at(address).is_some_and(|f| f.start() == by as usize) {
                    own = frames.len();
                }
                true
            });
            let inner = match frames.is_empty() {
                true => Inner::Unsupported,
                false => Inner::Captured(frames, own),
            };
            Backtrace { inner }
        }

        #[must_use]
        pub fn status(&self) -> BacktraceStatus {
            match self.inner {
                Inner::Unsupported => BacktraceStatus::Unsupported,
                Inner::Disabled => BacktraceStatus::Disabled,
                Inner::Captured(..) => BacktraceStatus::Captured,
            }
        }

        #[must_use]
        pub fn frames(&self) -> &[BacktraceFrame] {
            match &self.inner {
                Inner::Captured(frames, _) => frames,
                _ => &[],
            }
        }
    }

    impl fmt::Display for Backtrace {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let (frames, own) = match &self.inner {
                Inner::Unsupported => return f.write_str("unsupported backtrace"),
                Inner::Disabled => return f.write_str("disabled backtrace"),
                Inner::Captured(frames, own) => (frames, *own),
            };
            let is_full = f.alternate();
            let mut printer = Printer::new(f, is_full);
            let hidden = if is_full { 0 } else { own };
            frames[hidden..].iter().try_for_each(|frame| printer.print(frame.address))
        }
    }

    impl fmt::Debug for Backtrace {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let (frames, own) = match &self.inner {
                Inner::Unsupported => return f.write_str("<unsupported>"),
                Inner::Disabled => return f.write_str("<disabled>"),
                Inner::Captured(frames, own) => (frames, *own),
            };
            f.write_str("Backtrace ")?;
            f.debug_list().entries(frames[own..].iter().filter_map(Symbol::of)).finish()
        }
    }

    impl fmt::Debug for BacktraceFrame {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_list().entries(Symbol::of(self)).finish()
        }
    }

    /// A frame of the program for `Debug`.
    struct Symbol {
        name: &'static str,
        place: Option<Place>,
    }

    /// The file, the line, and the column, which can be 0.
    type Place = (&'static str, u32, u32);

    impl Symbol {
        fn of(frame: &BacktraceFrame) -> Option<Self> {
            Self::at(frame.address)
        }

        fn at(address: usize) -> Option<Self> {
            let frame = Frame::at(address)?;
            Some(Self { name: frame.name()?, place: frame.line() })
        }
    }

    impl fmt::Debug for Symbol {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{{ fn: \"{}\"", self.name)?;
            if let Some((file, line, _)) = self.place {
                let directory = env::current_dir().ok();
                write!(f, ", file: \"{}\", line: {line}", Shown { file, directory: &directory })?;
            }
            f.write_str(" }")
        }
    }

    /// The name of a source file, from the working directory if it is there. One that the
    /// compiler got without a directory is taken for one of these.
    struct Shown<'a> {
        file: &'static str,
        directory: &'a Option<PathBuf>,
    }

    impl fmt::Display for Shown<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let file = Path::new(self.file);
            let inside = match file.is_absolute() || file.starts_with(".") {
                true => self.directory.as_ref().and_then(|dir| file.strip_prefix(dir).ok()),
                false => self.directory.as_ref().map(|_| file),
            };
            match inside {
                Some(inside) => write!(f, ".{MAIN_SEPARATOR}{}", inside.display()),
                None => f.write_str(self.file),
            }
        }
    }

    /// Writes frames as the standard library does.
    struct Printer<'a, 'b> {
        f: &'a mut fmt::Formatter<'b>,
        is_full: bool,
        count: usize,
        directory: Option<PathBuf>,
    }

    impl<'a, 'b> Printer<'a, 'b> {
        fn new(f: &'a mut fmt::Formatter<'b>, is_full: bool) -> Self {
            let directory = if is_full { None } else { env::current_dir().ok() };
            Self { f, is_full, count: 0, directory }
        }

        /// Writes that `count` frames are not shown.
        fn omit(&mut self, count: usize) -> fmt::Result {
            let s = if count > 1 { "s" } else { "" };
            writeln!(self.f, "      [... omitted {count} frame{s} ...]")
        }

        fn print(&mut self, address: usize) -> fmt::Result {
            const WIDTH: usize = 2 + 2 * size_of::<usize>();
            let symbol = Symbol::at(address);
            // The compiler has made the function.
            if symbol.is_none() && !self.is_full {
                return Ok(());
            }
            write!(self.f, "{:4}: ", self.count)?;
            self.count += 1;
            if self.is_full {
                write!(self.f, "{:1$?} - ", address as *const (), WIDTH)?;
            }
            writeln!(self.f, "{}", symbol.as_ref().map_or("<unknown>", |s| s.name))?;
            let Some((file, line, column)) = symbol.and_then(|s| s.place) else {
                return Ok(());
            };
            let indent = if self.is_full { WIDTH } else { 0 };
            let file = Shown { file, directory: &self.directory };
            write!(self.f, "{:indent$}             at {file}:{line}", "")?;
            match column {
                0 => writeln!(self.f),
                _ => writeln!(self.f, ":{column}"),
            }
        }
    }

    /// The frames of the thread, for the message of a panic.
    pub(crate) struct __Stack {
        pub is_full: bool,
    }

    impl fmt::Display for __Stack {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            const LIMIT: usize = 100;
            writeln!(f, "stack backtrace:")?;
            let is_full = self.is_full;
            let mut printer = Printer::new(f, is_full);
            // Those above the program and those of the panic itself are not in a short one. Between
            // others, it tells their number.
            let (mut is_shown, mut seen, mut result) = (is_full, 0, Ok(()));
            let mut hidden = None;
            trace(&mut |address| {
                if !is_full {
                    let name = Frame::at(address).and_then(|f| f.name()).unwrap_or_default();
                    seen += 1;
                    if seen > LIMIT {
                        return false;
                    }
                    if name.contains("__rust_end_short_backtrace") {
                        is_shown = true;
                        return true;
                    }
                    if is_shown && name.contains("__rust_begin_short_backtrace") {
                        (is_shown, hidden) = (false, Some(0));
                        return true;
                    }
                }
                if is_shown {
                    result = match hidden.take() {
                        Some(count @ 1..) => printer.omit(count),
                        _ => Ok(()),
                    };
                    result = result.and_then(|()| printer.print(address));
                } else if let Some(count) = &mut hidden {
                    *count += usize::from(Symbol::at(address).is_some());
                }
                result.is_ok()
            });
            result?;
            if !is_full {
                f.write_str(
                    "note: Some details are omitted, \
                     run with `RUST_BACKTRACE=full` for a verbose backtrace.\n",
                )?;
            }
            Ok(())
        }
    }

    /// The frames above that of this function are not in a short backtrace.
    #[inline(never)]
    pub fn __rust_begin_short_backtrace<F: FnOnce() -> T, T>(f: F) -> T {
        let result = f();
        // The call is not the last action.
        black_box(());
        result
    }

    /// The frames of what this function calls are not in a short backtrace.
    #[inline(never)]
    pub fn __rust_end_short_backtrace<F: FnOnce() -> T, T>(f: F) -> T {
        let result = f();
        black_box(());
        result
    }
}
