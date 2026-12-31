pub mod path {
    use crate::borrow::{Borrow, Cow, ToOwned};
    use crate::boxed::Box;
    use crate::cmp::Ordering;
    use crate::collections::TryReserveError;
    use crate::ffi::{OsStr, OsString};
    use crate::fmt;
    use crate::hash::{Hash, Hasher};
    use crate::iter::FusedIterator;
    use crate::ops::{Deref, DerefMut};
    use crate::str::FromStr;
    use crate::string::String;
    use crate::vec::Vec;
    use crate::{env, fs, io, mem};

    pub const MAIN_SEPARATOR: char = if cfg!(windows) { '\\' } else { '/' };
    pub const MAIN_SEPARATOR_STR: &str = if cfg!(windows) { "\\" } else { "/" };

    #[rustc_const_unstable(feature = "const_path_separators")]
    pub const fn is_separator(c: char) -> bool { c == '/' || c == MAIN_SEPARATOR }

    const fn __is_sep(b: u8) -> bool { is_separator(b as char) }
    /// In a verbatim path `/` is an ordinary character.
    const fn __is_verbatim_sep(b: u8) -> bool { b as char == MAIN_SEPARATOR }

    /// The part `bytes` of an `OsStr`, cut next to ASCII characters.
    fn __os(bytes: &[u8]) -> &OsStr { unsafe { OsStr::from_encoded_bytes_unchecked(bytes) } }

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
    pub enum Prefix<'a> {
        Verbatim(&'a OsStr),
        VerbatimUNC(&'a OsStr, &'a OsStr),
        VerbatimDisk(u8),
        DeviceNS(&'a OsStr),
        UNC(&'a OsStr, &'a OsStr),
        Disk(u8),
    }
    impl<'a> Prefix<'a> {
        pub fn is_verbatim(&self) -> bool {
            matches!(*self, Prefix::Verbatim(_) | Prefix::VerbatimDisk(_) | Prefix::VerbatimUNC(..))
        }
        fn has_implicit_root(&self) -> bool { !matches!(*self, Prefix::Disk(_)) }
        fn len(&self) -> usize {
            let share = |name: &OsStr| if name.is_empty() { 0 } else { 1 + name.len() };
            match *self {
                Prefix::Verbatim(name) | Prefix::DeviceNS(name) => 4 + name.len(),
                Prefix::VerbatimUNC(server, name) => 8 + server.len() + share(name),
                Prefix::VerbatimDisk(_) => 6,
                Prefix::UNC(server, name) => 2 + server.len() + share(name),
                Prefix::Disk(_) => 2,
            }
        }
        fn parse(path: &'a [u8]) -> Option<Prefix<'a>> {
            if !cfg!(windows) {
                return None;
            }
            let drive = |name: &[u8]| match name {
                [letter, b':', ..] if letter.is_ascii_alphabetic() => Some(letter.to_ascii_uppercase()),
                _ => None,
            };
            let rest = match path {
                [a, b, rest @ ..] if __is_sep(*a) && __is_sep(*b) => rest,
                _ => return drive(path).map(Prefix::Disk),
            };
            match rest {
                [b'?', b'\\', rest @ ..] if path.starts_with(b"\\\\") => {
                    if let [b'U', b'N', b'C', sep, rest @ ..] = rest
                        && __is_sep(*sep)
                    {
                        let (server, rest) = __split_first(rest, __is_verbatim_sep);
                        let (share, _) = __split_first(rest, __is_verbatim_sep);
                        return Some(Prefix::VerbatimUNC(__os(server), __os(share)));
                    }
                    let (name, _) = __split_first(rest, __is_verbatim_sep);
                    match drive(name) {
                        Some(letter) if name.len() == 2 => Some(Prefix::VerbatimDisk(letter)),
                        _ => Some(Prefix::Verbatim(__os(name))),
                    }
                }
                [b'.', sep, rest @ ..] if __is_sep(*sep) => {
                    Some(Prefix::DeviceNS(__os(__split_first(rest, __is_sep).0)))
                }
                _ => {
                    let (server, rest) = __split_first(rest, __is_sep);
                    let (share, _) = __split_first(rest, __is_sep);
                    (!server.is_empty() && !share.is_empty())
                        .then(|| Prefix::UNC(__os(server), __os(share)))
                }
            }
        }
    }

    /// What precedes and what follows the first separator.
    fn __split_first(path: &[u8], is_sep: fn(u8) -> bool) -> (&[u8], &[u8]) {
        match path.iter().position(|&b| is_sep(b)) {
            Some(i) => (&path[..i], &path[i + 1..]),
            None => (path, &[]),
        }
    }

    #[derive(Copy, Clone, Eq, Debug)]
    pub struct PrefixComponent<'a> {
        raw: &'a OsStr,
        parsed: Prefix<'a>,
    }
    impl<'a> PrefixComponent<'a> {
        pub fn kind(&self) -> Prefix<'a> { self.parsed }
        pub fn as_os_str(&self) -> &'a OsStr { self.raw }
    }
    impl<'a> PartialEq for PrefixComponent<'a> {
        fn eq(&self, other: &PrefixComponent<'a>) -> bool { self.parsed == other.parsed }
    }
    impl<'a> PartialOrd for PrefixComponent<'a> {
        fn partial_cmp(&self, other: &PrefixComponent<'a>) -> Option<Ordering> {
            Some(self.cmp(other))
        }
    }
    impl Ord for PrefixComponent<'_> {
        fn cmp(&self, other: &Self) -> Ordering { self.parsed.cmp(&other.parsed) }
    }
    impl Hash for PrefixComponent<'_> {
        fn hash<H: Hasher>(&self, state: &mut H) { self.parsed.hash(state) }
    }

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
    pub enum Component<'a> {
        Prefix(PrefixComponent<'a>),
        RootDir,
        CurDir,
        ParentDir,
        Normal(&'a OsStr),
    }
    impl<'a> Component<'a> {
        pub fn as_os_str(self) -> &'a OsStr {
            match self {
                Component::Prefix(p) => p.as_os_str(),
                Component::RootDir => OsStr::new(MAIN_SEPARATOR_STR),
                Component::CurDir => OsStr::new("."),
                Component::ParentDir => OsStr::new(".."),
                Component::Normal(name) => name,
            }
        }
    }

    /// The part of a path that an iteration from one of its ends visits next.
    #[derive(Copy, Clone, PartialEq, PartialOrd)]
    enum State {
        Prefix,
        /// The root, or a leading `.`.
        Start,
        Body,
        Done,
    }

    #[derive(Clone)]
    pub struct Components<'a> {
        /// The bytes that neither end has visited.
        path: &'a [u8],
        prefix: Option<Prefix<'a>>,
        /// Whether a separator starts the path after the prefix.
        has_root_sep: bool,
        front: State,
        back: State,
    }
    impl<'a> Components<'a> {
        fn is_verbatim(&self) -> bool { self.prefix.is_some_and(|p| p.is_verbatim()) }
        fn is_sep(&self, b: u8) -> bool {
            if self.is_verbatim() { __is_verbatim_sep(b) } else { __is_sep(b) }
        }
        fn has_root(&self) -> bool {
            self.has_root_sep || self.prefix.is_some_and(|p| p.has_implicit_root())
        }
        fn finished(&self) -> bool { self.back == State::Done || self.front > self.back }
        /// The length of the prefix while it is not visited.
        fn prefix_len(&self) -> usize {
            if self.front == State::Prefix { self.prefix.map_or(0, |p| p.len()) } else { 0 }
        }
        fn starts_with_cur_dir(&self) -> bool {
            !self.has_root()
                && match &self.path[self.prefix_len()..] {
                    [b'.'] => true,
                    [b'.', next, ..] => self.is_sep(*next),
                    _ => false,
                }
        }
        fn len_before_body(&self) -> usize {
            let has_start = self.has_root_sep || self.starts_with_cur_dir();
            self.prefix_len() + (self.front <= State::Start && has_start) as usize
        }

        // Each of these returns the length to visit and the component there, if it is one.
        fn prefix(&self, raw: &'a [u8]) -> (usize, Option<Component<'a>>) {
            let component = |parsed| Component::Prefix(PrefixComponent { raw: __os(raw), parsed });
            (raw.len(), self.prefix.map(component))
        }
        fn start(&self) -> (usize, Option<Component<'a>>) {
            match self.prefix {
                _ if self.has_root_sep => (1, Some(Component::RootDir)),
                Some(p) if p.has_implicit_root() && !p.is_verbatim() => (0, Some(Component::RootDir)),
                None if self.starts_with_cur_dir() => (1, Some(Component::CurDir)),
                _ => (0, None),
            }
        }
        fn named(&self, name: &'a [u8], has_sep: bool) -> (usize, Option<Component<'a>>) {
            let component = match name {
                b"" => None,
                b"." => self.is_verbatim().then_some(Component::CurDir),
                b".." => Some(Component::ParentDir),
                _ => Some(Component::Normal(__os(name))),
            };
            (name.len() + has_sep as usize, component)
        }
        fn body_first(&self) -> (usize, Option<Component<'a>>) {
            let sep = self.path.iter().position(|&b| self.is_sep(b));
            self.named(&self.path[..sep.unwrap_or(self.path.len())], sep.is_some())
        }
        fn body_last(&self) -> (usize, Option<Component<'a>>) {
            let body = &self.path[self.len_before_body()..];
            let sep = body.iter().rposition(|&b| self.is_sep(b));
            self.named(&body[sep.map_or(0, |i| i + 1)..], sep.is_some())
        }

        pub fn as_path(&self) -> &'a Path {
            let mut rest = self.clone();
            while rest.front == State::Body
                && !rest.path.is_empty()
                && let (len, None) = rest.body_first()
            {
                rest.path = &rest.path[len..];
            }
            while rest.back == State::Body
                && rest.path.len() > rest.len_before_body()
                && let (len, None) = rest.body_last()
            {
                rest.path = &rest.path[..rest.path.len() - len];
            }
            Path::new(__os(rest.path))
        }
    }
    impl<'a> Iterator for Components<'a> {
        type Item = Component<'a>;
        fn next(&mut self) -> Option<Component<'a>> {
            while !self.finished() {
                let (state, (len, component)) = match self.front {
                    State::Prefix => (State::Start, self.prefix(&self.path[..self.prefix_len()])),
                    State::Start => (State::Body, self.start()),
                    State::Body if !self.path.is_empty() => (State::Body, self.body_first()),
                    _ => (State::Done, (0, None)),
                };
                self.front = state;
                self.path = &self.path[len..];
                if component.is_some() {
                    return component;
                }
            }
            None
        }
    }
    impl<'a> DoubleEndedIterator for Components<'a> {
        fn next_back(&mut self) -> Option<Component<'a>> {
            while !self.finished() {
                let (state, (len, component)) = match self.back {
                    State::Body if self.path.len() > self.len_before_body() => (State::Body, self.body_last()),
                    State::Body => (State::Start, (0, None)),
                    State::Start => (State::Prefix, self.start()),
                    _ => (State::Done, (0, self.prefix(self.path).1)),
                };
                self.back = state;
                self.path = &self.path[..self.path.len() - len];
                if component.is_some() {
                    return component;
                }
            }
            None
        }
    }
    impl<'a> PartialEq for Components<'a> {
        fn eq(&self, other: &Components<'a>) -> bool {
            let is_whole = |c: &Components<'a>| c.front == State::Prefix && c.back == State::Body;
            if is_whole(self) && is_whole(other) && self.path == other.path {
                return true;
            }
            // Paths often share their first components.
            self.clone().rev().eq(other.clone().rev())
        }
    }
    impl Eq for Components<'_> {}
    impl<'a> PartialOrd for Components<'a> {
        fn partial_cmp(&self, other: &Components<'a>) -> Option<Ordering> { Some(self.cmp(other)) }
    }
    impl Ord for Components<'_> {
        fn cmp(&self, other: &Self) -> Ordering { Iterator::cmp(self.clone(), other.clone()) }
    }
    impl fmt::Debug for Components<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let rest: Vec<Component<'_>> = self.as_path().components().collect();
            f.debug_tuple("Components").field(&rest).finish()
        }
    }

    #[derive(Clone)]
    pub struct Iter<'a> {
        inner: Components<'a>,
    }
    impl<'a> Iter<'a> {
        pub fn as_path(&self) -> &'a Path { self.inner.as_path() }
    }
    impl<'a> Iterator for Iter<'a> {
        type Item = &'a OsStr;
        fn next(&mut self) -> Option<&'a OsStr> { self.inner.next().map(Component::as_os_str) }
    }
    impl<'a> DoubleEndedIterator for Iter<'a> {
        fn next_back(&mut self) -> Option<&'a OsStr> {
            self.inner.next_back().map(Component::as_os_str)
        }
    }
    impl fmt::Debug for Iter<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let rest: Vec<&OsStr> = self.as_path().iter().collect();
            f.debug_tuple("Iter").field(&rest).finish()
        }
    }

    #[derive(Copy, Clone, Debug)]
    pub struct Ancestors<'a> {
        next: Option<&'a Path>,
    }
    impl<'a> Iterator for Ancestors<'a> {
        type Item = &'a Path;
        fn next(&mut self) -> Option<&'a Path> {
            let next = self.next;
            self.next = next.and_then(Path::parent);
            next
        }
    }
    impl FusedIterator for Components<'_> {}
    impl FusedIterator for Iter<'_> {}
    impl FusedIterator for Ancestors<'_> {}

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct StripPrefixError(());
    impl fmt::Display for StripPrefixError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("prefix not found") }
    }
    impl crate::error::Error for StripPrefixError {}

    /// What `components` yields after `prefix`, or `None` if it starts otherwise.
    fn __after<'a, 'b, I, J>(mut components: I, prefix: J) -> Option<I>
    where
        I: Iterator<Item = Component<'a>>,
        J: Iterator<Item = Component<'b>>,
    {
        for expected in prefix {
            if components.next()? != expected {
                return None;
            }
        }
        Some(components)
    }

    /// Splits a file name before its dot at `at`; a dot that starts it belongs to the name.
    fn __split_name(name: &OsStr, at: Option<usize>) -> (&OsStr, Option<&OsStr>) {
        let bytes = name.as_encoded_bytes();
        match at {
            Some(dot) if dot > 0 => (__os(&bytes[..dot]), Some(__os(&bytes[dot + 1..]))),
            _ => (name, None),
        }
    }

    fn __check_extension(extension: &OsStr) {
        if extension.as_encoded_bytes().iter().any(|&b| __is_sep(b)) {
            panic!("extension cannot contain path separators: {extension:?}");
        }
    }

    #[repr(transparent)]
    pub struct Path {
        inner: OsStr,
    }
    impl Path {
        #[rustc_const_unstable(feature = "const_convert")]
        pub const fn new<S: AsRef<OsStr> + ?Sized>(s: &S) -> &Path {
            unsafe { &*(s.as_ref() as *const OsStr as *const Path) }
        }
        pub fn as_os_str(&self) -> &OsStr { &self.inner }
        pub fn as_mut_os_str(&mut self) -> &mut OsStr { &mut self.inner }
        pub fn to_str(&self) -> Option<&str> { self.inner.to_str() }
        pub fn to_string_lossy(&self) -> Cow<'_, str> { self.inner.to_string_lossy() }
        pub fn to_path_buf(&self) -> PathBuf { PathBuf::from(self.inner.to_os_string()) }
        pub fn into_path_buf(self: Box<Path>) -> PathBuf {
            let inner = unsafe { Box::from_raw(Box::into_raw(self) as *mut OsStr) };
            PathBuf::from(OsString::from(inner))
        }
        pub fn display(&self) -> Display<'_> { Display { path: self } }
        pub fn is_empty(&self) -> bool { self.inner.is_empty() }

        pub fn is_absolute(&self) -> bool {
            self.has_root() && (!cfg!(windows) || self.components().prefix.is_some())
        }
        pub fn is_relative(&self) -> bool { !self.is_absolute() }
        pub fn has_root(&self) -> bool { self.components().has_root() }

        pub fn components(&self) -> Components<'_> {
            let path = self.inner.as_encoded_bytes();
            let prefix = Prefix::parse(path);
            let rest = &path[prefix.map_or(0, |p| p.len())..];
            Components {
                path,
                prefix,
                has_root_sep: rest.first().is_some_and(|&b| __is_sep(b)),
                front: State::Prefix,
                back: State::Body,
            }
        }
        pub fn iter(&self) -> Iter<'_> { Iter { inner: self.components() } }
        pub fn ancestors(&self) -> Ancestors<'_> { Ancestors { next: Some(self) } }
        pub fn parent(&self) -> Option<&Path> {
            let mut components = self.components();
            match components.next_back()? {
                Component::Prefix(_) | Component::RootDir => None,
                _ => Some(components.as_path()),
            }
        }

        pub fn file_name(&self) -> Option<&OsStr> {
            match self.components().next_back()? {
                Component::Normal(name) => Some(name),
                _ => None,
            }
        }
        fn split_extension(&self) -> Option<(&OsStr, Option<&OsStr>)> {
            let name = self.file_name()?;
            Some(__split_name(name, name.as_encoded_bytes().iter().rposition(|&b| b == b'.')))
        }
        pub fn file_stem(&self) -> Option<&OsStr> { Some(self.split_extension()?.0) }
        pub fn extension(&self) -> Option<&OsStr> { self.split_extension()?.1 }
        pub fn file_prefix(&self) -> Option<&OsStr> {
            let name = self.file_name()?;
            let dot = name.as_encoded_bytes()[1..].iter().position(|&b| b == b'.');
            Some(__split_name(name, dot.map(|i| i + 1)).0)
        }

        pub fn starts_with<P: AsRef<Path>>(&self, base: P) -> bool {
            __after(self.components(), base.as_ref().components()).is_some()
        }
        pub fn ends_with<P: AsRef<Path>>(&self, child: P) -> bool {
            __after(self.components().rev(), child.as_ref().components().rev()).is_some()
        }
        pub fn strip_prefix<P: AsRef<Path>>(&self, base: P) -> Result<&Path, StripPrefixError> {
            match __after(self.components(), base.as_ref().components()) {
                Some(rest) => Ok(rest.as_path()),
                None => Err(StripPrefixError(())),
            }
        }
        pub fn trim_prefix<P: AsRef<Path>>(&self, base: P) -> &Path {
            self.strip_prefix(base).unwrap_or(self)
        }

        pub fn join<P: AsRef<Path>>(&self, path: P) -> PathBuf {
            let mut buf = self.to_path_buf();
            buf.push(path);
            buf
        }
        pub fn with_file_name<S: AsRef<OsStr>>(&self, file_name: S) -> PathBuf {
            let mut buf = self.to_path_buf();
            buf.set_file_name(file_name);
            buf
        }
        /// The old extension goes first: that of `..a` leaves `..`, which has no name to extend.
        pub fn with_extension<S: AsRef<OsStr>>(&self, extension: S) -> PathBuf {
            let mut buf = self.to_path_buf();
            buf.truncate(self.inner.len() - self.extension().map_or(0, |e| e.len()));
            buf.set_extension(extension);
            buf
        }
        pub fn with_added_extension<S: AsRef<OsStr>>(&self, extension: S) -> PathBuf {
            let mut buf = self.to_path_buf();
            buf.add_extension(extension);
            buf
        }

        pub fn metadata(&self) -> io::Result<fs::Metadata> { fs::metadata(self) }
        pub fn symlink_metadata(&self) -> io::Result<fs::Metadata> { fs::symlink_metadata(self) }
        pub fn canonicalize(&self) -> io::Result<PathBuf> { fs::canonicalize(self) }
        pub fn read_link(&self) -> io::Result<PathBuf> { fs::read_link(self) }
        pub fn read_dir(&self) -> io::Result<fs::ReadDir> { fs::read_dir(self) }
        pub fn exists(&self) -> bool { fs::metadata(self).is_ok() }
        pub fn try_exists(&self) -> io::Result<bool> { fs::exists(self) }
        pub fn is_file(&self) -> bool { fs::metadata(self).is_ok_and(|m| m.is_file()) }
        pub fn is_dir(&self) -> bool { fs::metadata(self).is_ok_and(|m| m.is_dir()) }
        pub fn is_symlink(&self) -> bool { fs::symlink_metadata(self).is_ok_and(|m| m.is_symlink()) }
    }
    impl PartialEq for Path {
        fn eq(&self, other: &Path) -> bool { self.components() == other.components() }
    }
    impl Eq for Path {}
    impl PartialOrd for Path {
        fn partial_cmp(&self, other: &Path) -> Option<Ordering> { Some(self.cmp(other)) }
    }
    impl Ord for Path {
        fn cmp(&self, other: &Path) -> Ordering {
            Ord::cmp(&self.components(), &other.components())
        }
    }
    impl Hash for Path {
        /// Hashes the names that `components` lists, and their lengths.
        fn hash<H: Hasher>(&self, state: &mut H) {
            let components = self.components();
            let mut rest = components.path;
            if let Some(prefix) = components.prefix {
                prefix.hash(state);
                rest = &rest[prefix.len()..];
            }
            let mut lengths = 0usize;
            let mut is_first = components.prefix.is_none();
            loop {
                let sep = rest.iter().position(|&b| components.is_sep(b));
                let name = &rest[..sep.unwrap_or(rest.len())];
                // A `.` counts at the start of a path and in a verbatim path only.
                if !name.is_empty() && (is_first || name != b"." || components.is_verbatim()) {
                    lengths = lengths.wrapping_add(name.len()).rotate_right(2);
                    state.write(name);
                }
                let Some(sep) = sep else {
                    break;
                };
                rest = &rest[sep + 1..];
                is_first = false;
            }
            state.write_usize(lengths);
        }
    }
    impl fmt::Debug for Path {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { fmt::Debug::fmt(&self.inner, f) }
    }
    impl ToOwned for Path {
        type Owned = PathBuf;
        fn to_owned(&self) -> PathBuf { self.to_path_buf() }
    }

    pub struct Display<'a> {
        path: &'a Path,
    }
    impl fmt::Debug for Display<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { fmt::Debug::fmt(self.path, f) }
    }
    impl fmt::Display for Display<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Display::fmt(&self.path.inner.display(), f)
        }
    }

    #[derive(Clone, Default)]
    pub struct PathBuf {
        inner: OsString,
    }
    impl PathBuf {
        pub const fn new() -> PathBuf { PathBuf { inner: OsString::new() } }
        pub fn with_capacity(capacity: usize) -> PathBuf {
            PathBuf { inner: OsString::with_capacity(capacity) }
        }
        pub fn as_path(&self) -> &Path { self }
        pub fn as_mut_os_string(&mut self) -> &mut OsString { &mut self.inner }
        pub fn into_os_string(self) -> OsString { self.inner }
        pub fn into_string(self) -> Result<String, PathBuf> {
            self.inner.into_string().map_err(PathBuf::from)
        }
        pub fn into_boxed_path(self) -> Box<Path> {
            unsafe { Box::from_raw(Box::into_raw(self.inner.into_boxed_os_str()) as *mut Path) }
        }
        pub fn leak<'a>(self) -> &'a mut Path { Box::leak(self.into_boxed_path()) }

        fn truncate(&mut self, len: usize) {
            let mut bytes = mem::take(&mut self.inner).into_encoded_bytes();
            bytes.truncate(len);
            self.inner = unsafe { OsString::from_encoded_bytes_unchecked(bytes) };
        }

        pub fn push<P: AsRef<Path>>(&mut self, path: P) {
            let path = path.as_ref();
            let tail = path.components();
            let own = self.components();
            if tail.prefix.is_some() || path.is_absolute() {
                self.inner.clear();
            } else if own.is_verbatim() && !path.is_empty() {
                self.inner = __join_verbatim(own.collect(), tail);
                return;
            } else if tail.has_root() {
                let len = own.prefix_len();
                self.truncate(len);
            } else {
                let is_drive = matches!(own.prefix, Some(Prefix::Disk(_))) && own.path.len() == 2;
                if !is_drive && own.path.last().is_some_and(|&b| !__is_sep(b)) {
                    self.inner.push(MAIN_SEPARATOR_STR);
                }
            }
            self.inner.push(path);
        }
        pub fn pop(&mut self) -> bool {
            let Some(len) = self.parent().map(|p| p.inner.len()) else {
                return false;
            };
            self.truncate(len);
            true
        }
        pub fn set_file_name<S: AsRef<OsStr>>(&mut self, file_name: S) {
            if self.file_name().is_some() {
                self.pop();
            }
            self.push(file_name.as_ref());
        }
        /// The offset of the end of `part`, a part of this path.
        fn end_of(&self, part: &OsStr) -> usize {
            let end = part.as_encoded_bytes().as_ptr_range().end;
            end as usize - self.inner.as_encoded_bytes().as_ptr() as usize
        }
        pub fn set_extension<S: AsRef<OsStr>>(&mut self, extension: S) -> bool {
            let extension = extension.as_ref();
            __check_extension(extension);
            let Some(end) = self.file_stem().map(|stem| self.end_of(stem)) else {
                return false;
            };
            self.truncate(end);
            if !extension.is_empty() {
                self.inner.push(".");
                self.inner.push(extension);
            }
            true
        }
        pub fn add_extension<S: AsRef<OsStr>>(&mut self, extension: S) -> bool {
            let extension = extension.as_ref();
            __check_extension(extension);
            let Some(end) = self.file_name().map(|name| self.end_of(name)) else {
                return false;
            };
            if !extension.is_empty() {
                self.truncate(end);
                self.inner.push(".");
                self.inner.push(extension);
            }
            true
        }

        pub fn capacity(&self) -> usize { self.inner.capacity() }
        pub fn clear(&mut self) { self.inner.clear() }
        pub fn reserve(&mut self, additional: usize) { self.inner.reserve(additional) }
        pub fn reserve_exact(&mut self, additional: usize) { self.inner.reserve_exact(additional) }
        pub fn try_reserve(&mut self, additional: usize) -> Result<(), TryReserveError> {
            self.inner.try_reserve(additional)
        }
        pub fn try_reserve_exact(&mut self, additional: usize) -> Result<(), TryReserveError> {
            self.inner.try_reserve_exact(additional)
        }
        pub fn shrink_to_fit(&mut self) { self.inner.shrink_to_fit() }
        pub fn shrink_to(&mut self, min_capacity: usize) { self.inner.shrink_to(min_capacity) }
    }

    /// Appends `tail` to a verbatim path. The system does not interpret `.` and `..` in one, so
    /// they are resolved here.
    fn __join_verbatim<'a>(mut parts: Vec<Component<'a>>, tail: Components<'a>) -> OsString {
        for component in tail {
            match component {
                Component::RootDir => {
                    parts.truncate(1);
                    parts.push(component);
                }
                Component::CurDir => {}
                Component::ParentDir => {
                    if let Some(Component::Normal(_)) = parts.last() {
                        parts.pop();
                    }
                }
                _ => parts.push(component),
            }
        }
        let mut joined = OsString::new();
        let mut needs_sep = false;
        for component in parts {
            if needs_sep && component != Component::RootDir {
                joined.push(MAIN_SEPARATOR_STR);
            }
            joined.push(component.as_os_str());
            needs_sep = component != Component::RootDir;
        }
        joined
    }

    impl Deref for PathBuf {
        type Target = Path;
        fn deref(&self) -> &Path { Path::new(&self.inner) }
    }
    impl DerefMut for PathBuf {
        fn deref_mut(&mut self) -> &mut Path {
            unsafe { &mut *(&mut *self.inner as *mut OsStr as *mut Path) }
        }
    }
    impl Borrow<Path> for PathBuf {
        fn borrow(&self) -> &Path { self }
    }
    impl PartialEq for PathBuf {
        fn eq(&self, other: &PathBuf) -> bool { **self == **other }
    }
    impl Eq for PathBuf {}
    impl PartialOrd for PathBuf {
        fn partial_cmp(&self, other: &PathBuf) -> Option<Ordering> { Some(self.cmp(other)) }
    }
    impl Ord for PathBuf {
        fn cmp(&self, other: &PathBuf) -> Ordering { (**self).cmp(&**other) }
    }
    impl Hash for PathBuf {
        fn hash<H: Hasher>(&self, state: &mut H) { (**self).hash(state) }
    }
    impl fmt::Debug for PathBuf {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { fmt::Debug::fmt(&**self, f) }
    }
    impl From<OsString> for PathBuf {
        fn from(s: OsString) -> PathBuf { PathBuf { inner: s } }
    }
    impl From<String> for PathBuf {
        fn from(s: String) -> PathBuf { PathBuf::from(OsString::from(s)) }
    }
    impl<T: ?Sized + AsRef<OsStr>> From<&T> for PathBuf {
        fn from(s: &T) -> PathBuf { PathBuf::from(s.as_ref().to_os_string()) }
    }
    impl From<PathBuf> for OsString {
        fn from(path: PathBuf) -> OsString { path.inner }
    }
    impl FromStr for PathBuf {
        type Err = crate::convert::Infallible;
        fn from_str(s: &str) -> Result<PathBuf, crate::convert::Infallible> { Ok(PathBuf::from(s)) }
    }
    impl<P: AsRef<Path>> Extend<P> for PathBuf {
        fn extend<I: IntoIterator<Item = P>>(&mut self, iter: I) {
            for path in iter {
                self.push(path);
            }
        }
    }
    impl<P: AsRef<Path>> FromIterator<P> for PathBuf {
        fn from_iter<I: IntoIterator<Item = P>>(iter: I) -> PathBuf {
            let mut buf = PathBuf::new();
            buf.extend(iter);
            buf
        }
    }

    macro_rules! __as_path {
        ($($t:ty: |$s:ident| $path:expr;)*) => { $(
            impl AsRef<Path> for $t {
                fn as_ref(&self) -> &Path {
                    let $s = self;
                    $path
                }
            }
        )* };
    }
    __as_path! {
        Path: |s| s;
        PathBuf: |s| s;
        str: |s| Path::new(s);
        String: |s| Path::new(s);
        OsStr: |s| Path::new(s);
        OsString: |s| Path::new(s);
        Cow<'_, OsStr>: |s| Path::new(s);
        Component<'_>: |s| Path::new(s.as_os_str());
        Components<'_>: |s| s.as_path();
        Iter<'_>: |s| s.as_path();
    }
    macro_rules! __as_os_str {
        ($($t:ty)*) => { $(
            impl AsRef<OsStr> for $t {
                fn as_ref(&self) -> &OsStr { AsRef::<Path>::as_ref(self).as_os_str() }
            }
        )* };
    }
    __as_os_str!(Path PathBuf Component<'_> Components<'_> Iter<'_>);
    macro_rules! __iterate_path {
        ($($t:ty)*) => { $(
            impl<'a> IntoIterator for &'a $t {
                type Item = &'a OsStr;
                type IntoIter = Iter<'a>;
                fn into_iter(self) -> Iter<'a> { self.iter() }
            }
        )* };
    }
    __iterate_path!(Path PathBuf);

    pub fn absolute<P: AsRef<Path>>(path: P) -> io::Result<PathBuf> {
        let path = path.as_ref();
        if path.is_empty() {
            let message = "cannot make an empty path absolute";
            return Err(io::Error::new(io::ErrorKind::InvalidInput, message));
        }
        #[cfg(windows)]
        {
            if path.components().is_verbatim() {
                return Ok(path.to_path_buf());
            }
            fs::__full_path(path)
        }
        #[cfg(not(windows))]
        {
            let bytes = path.inner.as_encoded_bytes();
            let mut components = path.trim_prefix(".").components();
            let mut all = if !path.is_absolute() {
                env::current_dir()?
            } else if bytes.starts_with(b"//") && !bytes.starts_with(b"///") {
                // POSIX leaves the meaning of exactly two leading slashes to the system.
                components.next();
                PathBuf::from("//")
            } else {
                PathBuf::new()
            };
            all.extend(components);
            // A final slash requires a directory.
            if bytes.ends_with(b"/") {
                all.push("");
            }
            Ok(all)
        }
    }
}

pub mod fs {
    use crate::ffi::OsString;
    use crate::fmt;
    use crate::hash::{Hash, Hasher};
    use crate::io::{self, Error, ErrorKind, IoSlice, IoSliceMut, Read, Seek, SeekFrom, Write};
    use crate::path::{Path, PathBuf};
    use crate::sync::Arc;
    use crate::time::{Duration, SystemTime, UNIX_EPOCH};

    pub use self::sys::{
        canonicalize, copy, hard_link, metadata, read_dir, read_link, remove_dir, remove_dir_all,
        remove_file, rename, set_permissions, set_times, set_times_nofollow, symlink_metadata,
        DirEntry, File, ReadDir,
    };
    #[cfg(has_descriptors)]
    pub(crate) use self::sys::c_path as __c_path;
    #[cfg(windows)]
    pub(crate) use self::sys::{full_path as __full_path, symlink as __symlink, w_path as __long_path};

    const NOT_A_FILE: &str =
        "the source path is neither a regular file nor a symlink to a regular file";
    const NO_ACCESS_FOR_CREATION: &str =
        "creating or truncating a file requires write or append access";
    const NO_ACCESS: &str = "must specify at least one of read, write, or append access";
    const APPEND_AND_TRUNCATE: &str = "append and truncate cannot both be enabled";

    impl File {
        pub fn open<P: AsRef<Path>>(path: P) -> io::Result<File> {
            OpenOptions::new().read(true).open(path)
        }
        #[unstable(feature = "file_buffered")]
        pub fn open_buffered<P: AsRef<Path>>(path: P) -> io::Result<io::BufReader<File>> {
            File::open(path).map(io::BufReader::new)
        }
        pub fn create<P: AsRef<Path>>(path: P) -> io::Result<File> {
            OpenOptions::new().write(true).create(true).truncate(true).open(path)
        }
        #[unstable(feature = "file_buffered")]
        pub fn create_buffered<P: AsRef<Path>>(path: P) -> io::Result<io::BufWriter<File>> {
            File::create(path).map(io::BufWriter::new)
        }
        pub fn create_new<P: AsRef<Path>>(path: P) -> io::Result<File> {
            OpenOptions::new().read(true).write(true).create_new(true).open(path)
        }
        pub fn options() -> OpenOptions { OpenOptions::new() }
        pub fn set_modified(&self, time: SystemTime) -> io::Result<()> {
            self.set_times(FileTimes::new().set_modified(time))
        }
        /// The number of bytes from the current position to the end, if known.
        fn remaining(&self) -> Option<usize> {
            let len = self.metadata().ok()?.len();
            let position = self.__seek(SeekFrom::Current(0)).ok()?;
            Some(len.saturating_sub(position) as usize)
        }
    }

    macro_rules! __file_io {
        ($($file:ty),*) => { $(
            impl Read for $file {
                fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> { self.__read(buf) }
                fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
                    self.__read_vectored(bufs)
                }
                fn read_buf(&mut self, cursor: io::BorrowedCursor<'_, u8>) -> io::Result<()> {
                    io::__read_into(cursor, |buf| self.__read(buf))
                }
                fn is_read_vectored(&self) -> bool { cfg!(has_descriptors) }
                fn read_to_end(&mut self, buf: &mut Vec<u8>) -> io::Result<usize> {
                    let size = self.remaining();
                    buf.try_reserve(size.unwrap_or(0))?;
                    io::__read_all(self, buf, size)
                }
                fn read_to_string(&mut self, buf: &mut String) -> io::Result<usize> {
                    let size = self.remaining();
                    buf.try_reserve(size.unwrap_or(0))?;
                    io::__read_all_text(self, buf, size)
                }
            }
            impl Write for $file {
                fn write(&mut self, buf: &[u8]) -> io::Result<usize> { self.__write(buf) }
                fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
                    self.__write_vectored(bufs)
                }
                fn is_write_vectored(&self) -> bool { cfg!(has_descriptors) }
                fn flush(&mut self) -> io::Result<()> { Ok(()) }
            }
            impl Seek for $file {
                fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> { self.__seek(pos) }
            }
        )* };
    }
    __file_io!(File, &File, Arc<File>);

    /// Why a lock could not be taken without waiting.
    pub enum TryLockError {
        Error(Error),
        WouldBlock,
    }
    impl fmt::Debug for TryLockError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                TryLockError::Error(e) => fmt::Debug::fmt(e, f),
                TryLockError::WouldBlock => fmt::Debug::fmt("WouldBlock", f),
            }
        }
    }
    impl fmt::Display for TryLockError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Display::fmt(match self {
                TryLockError::Error(_) => "lock acquisition failed due to I/O error",
                TryLockError::WouldBlock => {
                    "lock acquisition failed because the operation would block"
                }
            }, f)
        }
    }
    impl crate::error::Error for TryLockError {
        fn source(&self) -> Option<&(dyn crate::error::Error + 'static)> {
            match self {
                TryLockError::Error(e) => e.source(),
                TryLockError::WouldBlock => None,
            }
        }
    }
    impl From<TryLockError> for Error {
        fn from(e: TryLockError) -> Error {
            match e {
                TryLockError::Error(e) => e,
                TryLockError::WouldBlock => ErrorKind::WouldBlock.into(),
            }
        }
    }

    #[derive(Clone, Debug)]
    pub struct OpenOptions(sys::OpenOptions);
    impl OpenOptions {
        pub fn new() -> OpenOptions { OpenOptions(sys::OpenOptions::new()) }
        pub fn read(&mut self, read: bool) -> &mut OpenOptions {
            self.0.read = read;
            self
        }
        pub fn write(&mut self, write: bool) -> &mut OpenOptions {
            self.0.write = write;
            self
        }
        pub fn append(&mut self, append: bool) -> &mut OpenOptions {
            self.0.append = append;
            self
        }
        pub fn truncate(&mut self, truncate: bool) -> &mut OpenOptions {
            self.0.truncate = truncate;
            self
        }
        pub fn create(&mut self, create: bool) -> &mut OpenOptions {
            self.0.create = create;
            self
        }
        pub fn create_new(&mut self, create_new: bool) -> &mut OpenOptions {
            self.0.create_new = create_new;
            self
        }
        pub fn open<P: AsRef<Path>>(&self, path: P) -> io::Result<File> {
            sys::open(path.as_ref(), self)
        }
        /// Rejects the combinations of access and creation flags without a meaning.
        fn check(&self) -> io::Result<()> {
            let o = &self.0;
            let creates = o.create || o.create_new || o.truncate;
            let message = if creates && !o.write && !o.append {
                NO_ACCESS_FOR_CREATION
            } else if o.append && o.truncate && !o.create_new {
                APPEND_AND_TRUNCATE
            } else if !o.read && !o.write && !o.append {
                NO_ACCESS
            } else {
                return Ok(());
            };
            Err(Error::new(ErrorKind::InvalidInput, message))
        }
    }

    #[derive(Clone)]
    pub struct Metadata(sys::FileAttr);
    impl Metadata {
        pub fn file_type(&self) -> FileType { FileType(self.0.file_type()) }
        pub fn is_dir(&self) -> bool { self.file_type().is_dir() }
        pub fn is_file(&self) -> bool { self.file_type().is_file() }
        pub fn is_symlink(&self) -> bool { self.file_type().is_symlink() }
        pub fn len(&self) -> u64 { self.0.size() }
        pub fn permissions(&self) -> Permissions { Permissions(self.0.permissions()) }
        pub fn modified(&self) -> io::Result<SystemTime> { Ok(self.0.modified()) }
        pub fn accessed(&self) -> io::Result<SystemTime> { Ok(self.0.accessed()) }
        pub fn created(&self) -> io::Result<SystemTime> { self.0.created() }
    }
    impl fmt::Debug for Metadata {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let mut d = f.debug_struct("Metadata");
            d.field("file_type", &self.file_type());
            d.field("permissions", &self.permissions());
            d.field("len", &self.len());
            d.field("modified", &self.0.modified());
            d.field("accessed", &self.0.accessed());
            if let Ok(created) = self.created() {
                d.field("created", &created);
            }
            d.finish_non_exhaustive()
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq, Hash)]
    pub struct FileType(sys::FileType);
    impl FileType {
        pub fn is_dir(&self) -> bool { self.0.is_dir() }
        pub fn is_file(&self) -> bool { self.0.is_file() }
        pub fn is_symlink(&self) -> bool { self.0.is_symlink() }
    }
    impl fmt::Debug for FileType {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("FileType")
                .field("is_file", &self.is_file())
                .field("is_dir", &self.is_dir())
                .field("is_symlink", &self.is_symlink())
                .finish_non_exhaustive()
        }
    }

    #[derive(Clone, PartialEq, Eq, Debug)]
    pub struct Permissions(sys::FilePermissions);
    impl Permissions {
        pub fn readonly(&self) -> bool { self.0.readonly() }
        pub fn set_readonly(&mut self, readonly: bool) { self.0.set_readonly(readonly) }
    }

    /// The timestamps that `File::set_times` changes.
    #[derive(Copy, Clone, Debug, Default)]
    pub struct FileTimes(sys::FileTimes);
    impl FileTimes {
        pub fn new() -> FileTimes { FileTimes::default() }
        pub fn set_accessed(mut self, t: SystemTime) -> FileTimes {
            self.0.accessed = Some(t);
            self
        }
        pub fn set_modified(mut self, t: SystemTime) -> FileTimes {
            self.0.modified = Some(t);
            self
        }
    }

    impl fmt::Debug for DirEntry {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_tuple("DirEntry").field(&self.path()).finish()
        }
    }

    #[derive(Debug)]
    pub struct DirBuilder {
        inner: sys::DirBuilder,
        recursive: bool,
    }
    impl DirBuilder {
        pub fn new() -> DirBuilder { DirBuilder { inner: sys::DirBuilder::new(), recursive: false } }
        pub fn recursive(&mut self, recursive: bool) -> &mut DirBuilder {
            self.recursive = recursive;
            self
        }
        pub fn create<P: AsRef<Path>>(&self, path: P) -> io::Result<()> {
            let path = path.as_ref();
            if self.recursive { self.create_all(path) } else { self.inner.mkdir(path) }
        }
        fn create_all(&self, path: &Path) -> io::Result<()> {
            // Creating a directory fails with `NotFound` while its parent is missing.
            let mut missing = Vec::new();
            for dir in path.ancestors() {
                if dir.as_os_str().is_empty() || dir.parent().is_none() {
                    break;
                }
                match self.inner.mkdir(dir) {
                    Ok(()) => break,
                    Err(e) if e.kind() == ErrorKind::NotFound => missing.push(dir),
                    Err(e) if e.kind() == ErrorKind::AlreadyExists && dir.is_dir() => break,
                    Err(e) => return Err(e),
                }
            }
            for dir in missing.into_iter().rev() {
                match self.inner.mkdir(dir) {
                    // Another process may have created the directory in between.
                    Err(e) if e.kind() != ErrorKind::AlreadyExists || !dir.is_dir() => return Err(e),
                    _ => {}
                }
            }
            Ok(())
        }
    }

    pub fn read<P: AsRef<Path>>(path: P) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        File::open(path)?.read_to_end(&mut bytes)?;
        Ok(bytes)
    }
    pub fn read_to_string<P: AsRef<Path>>(path: P) -> io::Result<String> {
        let mut text = String::new();
        File::open(path)?.read_to_string(&mut text)?;
        Ok(text)
    }
    pub fn write<P: AsRef<Path>, C: AsRef<[u8]>>(path: P, contents: C) -> io::Result<()> {
        File::create(path)?.write_all(contents.as_ref())
    }
    pub fn create_dir<P: AsRef<Path>>(path: P) -> io::Result<()> { DirBuilder::new().create(path) }
    pub fn create_dir_all<P: AsRef<Path>>(path: P) -> io::Result<()> {
        DirBuilder::new().recursive(true).create(path)
    }
    pub fn exists<P: AsRef<Path>>(path: P) -> io::Result<bool> {
        #[cfg(windows)]
        let found = sys::find(path.as_ref());
        #[cfg(not(windows))]
        let found = metadata(path).map(|_| ());
        match found {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e),
        }
    }
    pub fn soft_link<P: AsRef<Path>, Q: AsRef<Path>>(original: P, link: Q) -> io::Result<()> {
        sys::soft_link(original.as_ref(), link.as_ref())
    }

    /// Opens the source of a copy, which must be a regular file.
    fn open_source(from: &Path) -> io::Result<(File, Metadata)> {
        let reader = File::open(from)?;
        let metadata = reader.metadata()?;
        if metadata.is_file() {
            Ok((reader, metadata))
        } else {
            Err(Error::__const(ErrorKind::InvalidInput, NOT_A_FILE))
        }
    }

    /// `result`, with "not found" counted as success: the entry is gone either way.
    fn allow_missing(result: io::Result<()>) -> io::Result<()> {
        match result {
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            result => result,
        }
    }

    #[cfg(unix)]
    #[allow(non_camel_case_types)]
    mod sys {
        use super::*;
        use crate::ffi::{c_char, c_int, c_void, CStr, CString, OsStr};
        use crate::io::{__cvt, __cvt_r, __errno};
        use crate::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, IntoRawFd, OwnedFd, RawFd};
        use crate::os::unix::ffi::{OsStrExt, OsStringExt};
        use crate::os::unix::fs::{
            DirBuilderExt, DirEntryExt, FileExt, FileTypeExt, MetadataExt, OpenOptionsExt,
            PermissionsExt,
        };

        #[cfg(target_os = "macos")]
        type mode_t = u16;
        #[cfg(not(target_os = "macos"))]
        type mode_t = u32;

        #[derive(Copy, Clone)]
        #[repr(C)]
        struct timespec {
            tv_sec: i64,
            tv_nsec: i64,
        }

        #[cfg(target_os = "macos")]
        mod target {
            pub use crate::os::darwin::raw::stat;

            pub const O_APPEND: i32 = 0x8;
            pub const O_CREAT: i32 = 0x200;
            pub const O_TRUNC: i32 = 0x400;
            pub const O_EXCL: i32 = 0x800;
            pub const O_NOFOLLOW: i32 = 0x100;
            pub const O_DIRECTORY: i32 = 0x10_0000;
            pub const O_CLOEXEC: i32 = 0x100_0000;
            pub const F_DUPFD_CLOEXEC: i32 = 67;
            pub const AT_FDCWD: i32 = -2;
            pub const AT_REMOVEDIR: i32 = 0x80;
            pub const ELOOP: i32 = 62;

            #[repr(C)]
            pub struct dirent {
                pub d_ino: u64,
                d_seekoff: u64,
                d_reclen: u16,
                d_namlen: u16,
                pub d_type: u8,
                pub d_name: [crate::ffi::c_char; 1024],
            }
        }
        #[cfg(target_os = "linux")]
        mod target {
            pub use crate::os::linux::raw::stat;

            pub const O_APPEND: i32 = 0x400;
            pub const O_CREAT: i32 = 0x40;
            pub const O_TRUNC: i32 = 0x200;
            pub const O_EXCL: i32 = 0x80;
            #[cfg(target_arch = "x86_64")]
            pub const O_NOFOLLOW: i32 = 0x2_0000;
            #[cfg(target_arch = "x86_64")]
            pub const O_DIRECTORY: i32 = 0x1_0000;
            #[cfg(target_arch = "aarch64")]
            pub const O_NOFOLLOW: i32 = 0x8000;
            #[cfg(target_arch = "aarch64")]
            pub const O_DIRECTORY: i32 = 0x4000;
            pub const O_CLOEXEC: i32 = 0x8_0000;
            pub const F_DUPFD_CLOEXEC: i32 = 1030;
            pub const AT_FDCWD: i32 = -100;
            pub const AT_REMOVEDIR: i32 = 0x200;
            pub const ELOOP: i32 = 40;

            #[repr(C)]
            pub struct dirent {
                pub d_ino: u64,
                d_off: i64,
                d_reclen: u16,
                pub d_type: u8,
                pub d_name: [crate::ffi::c_char; 256],
            }
        }
        use self::target::*;

        const O_RDONLY: c_int = 0;
        const O_WRONLY: c_int = 1;
        const O_RDWR: c_int = 2;
        const O_ACCMODE: c_int = 3;
        const F_GETFL: c_int = 3;
        const LOCK_SH: c_int = 1;
        const LOCK_EX: c_int = 2;
        const LOCK_NB: c_int = 4;
        const LOCK_UN: c_int = 8;
        const ENOTDIR: i32 = 20;
        const DT_UNKNOWN: u8 = 0;
        const DT_DIR: u8 = 4;
        const S_IFMT: mode_t = 0o170000;
        const S_IFIFO: mode_t = 0o010000;
        const S_IFCHR: mode_t = 0o020000;
        const S_IFDIR: mode_t = 0o040000;
        const S_IFBLK: mode_t = 0o060000;
        const S_IFREG: mode_t = 0o100000;
        const S_IFLNK: mode_t = 0o120000;
        const S_IFSOCK: mode_t = 0o140000;
        /// The most buffers that one vectored call accepts.
        const IOV_MAX: usize = 1024;
        #[cfg(target_os = "macos")]
        const TRANSFER_MAX: usize = c_int::MAX as usize - 1;
        #[cfg(not(target_os = "macos"))]
        const TRANSFER_MAX: usize = isize::MAX as usize;

        unsafe extern "C" {
            #[link_name = "open"]
            fn c_open(path: *const c_char, flags: c_int, ...) -> c_int;
            fn openat(dir: c_int, path: *const c_char, flags: c_int, ...) -> c_int;
            #[link_name = "read"]
            fn c_read(fd: c_int, buf: *mut c_void, count: usize) -> isize;
            #[link_name = "write"]
            fn c_write(fd: c_int, buf: *const c_void, count: usize) -> isize;
            fn readv(fd: c_int, bufs: *const c_void, count: c_int) -> isize;
            fn writev(fd: c_int, bufs: *const c_void, count: c_int) -> isize;
            fn pread(fd: c_int, buf: *mut c_void, count: usize, offset: i64) -> isize;
            fn pwrite(fd: c_int, buf: *const c_void, count: usize, offset: i64) -> isize;
            fn lseek(fd: c_int, offset: i64, whence: c_int) -> i64;
            fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
            fn flock(fd: c_int, operation: c_int) -> c_int;
            fn ftruncate(fd: c_int, length: i64) -> c_int;
            #[cfg(not(target_os = "macos"))]
            fn fsync(fd: c_int) -> c_int;
            #[cfg(not(target_os = "macos"))]
            fn fdatasync(fd: c_int) -> c_int;
            fn fchmod(fd: c_int, mode: mode_t) -> c_int;
            fn chmod(path: *const c_char, mode: mode_t) -> c_int;
            fn mkdir(path: *const c_char, mode: mode_t) -> c_int;
            fn rmdir(path: *const c_char) -> c_int;
            fn unlink(path: *const c_char) -> c_int;
            fn unlinkat(dir: c_int, path: *const c_char, flags: c_int) -> c_int;
            #[link_name = "rename"]
            fn c_rename(from: *const c_char, to: *const c_char) -> c_int;
            #[link_name = "symlink"]
            fn c_symlink(original: *const c_char, link: *const c_char) -> c_int;
            fn readlink(path: *const c_char, buf: *mut c_char, size: usize) -> isize;
            fn realpath(path: *const c_char, resolved: *mut c_char) -> *mut c_char;
            fn free(p: *mut c_void);
            fn opendir(path: *const c_char) -> *mut c_void;
            fn fdopendir(fd: c_int) -> *mut c_void;
            fn readdir(dir: *mut c_void) -> *mut dirent;
            fn closedir(dir: *mut c_void) -> c_int;
            fn dirfd(dir: *mut c_void) -> c_int;
            #[link_name = "stat"]
            fn c_stat(path: *const c_char, buf: *mut stat) -> c_int;
            #[link_name = "lstat"]
            fn c_lstat(path: *const c_char, buf: *mut stat) -> c_int;
            fn fstat(fd: c_int, buf: *mut stat) -> c_int;
            fn linkat(
                from_dir: c_int, from: *const c_char, to_dir: c_int, to: *const c_char, flags: c_int,
            ) -> c_int;
        }
        #[cfg(target_os = "macos")]
        #[link(name = "c")]
        unsafe extern "C" {
            fn fsetattrlist(
                fd: c_int, list: *mut c_void, buf: *mut c_void, size: usize, options: u32,
            ) -> c_int;
            fn setattrlist(
                path: *const c_char, list: *mut c_void, buf: *mut c_void, size: usize, options: u32,
            ) -> c_int;
            fn fclonefileat(from: c_int, dir: c_int, to: *const c_char, flags: c_int) -> c_int;
            fn copyfile_state_alloc() -> *mut c_void;
            fn copyfile_state_free(state: *mut c_void) -> c_int;
            fn copyfile_state_get(state: *mut c_void, flag: u32, value: *mut c_void) -> c_int;
            fn fcopyfile(from: c_int, to: c_int, state: *mut c_void, flags: u32) -> c_int;
        }
        #[cfg(target_os = "linux")]
        unsafe extern "C" {
            fn futimens(fd: c_int, times: *const timespec) -> c_int;
            fn utimensat(
                dir: c_int, path: *const c_char, times: *const timespec, flags: c_int,
            ) -> c_int;
            fn syscall(number: crate::ffi::c_long, ...) -> crate::ffi::c_long;
        }

        /// The path as a C string.
        pub fn c_path<P: AsRef<Path> + ?Sized>(path: &P) -> io::Result<CString> {
            CString::new(path.as_ref().as_os_str().as_bytes()).map_err(|_| {
                Error::__const(ErrorKind::InvalidInput, "file name contained an unexpected NUL byte")
            })
        }
        /// The path a C function returned.
        fn os_path(name: &CStr) -> PathBuf { PathBuf::from(OsStr::from_bytes(name.to_bytes())) }

        fn time(secs: i64, nanos: i64) -> SystemTime {
            let whole = Duration::from_secs(secs.unsigned_abs());
            let start = if secs < 0 { UNIX_EPOCH - whole } else { UNIX_EPOCH + whole };
            start + Duration::from_nanos(nanos as u64)
        }
        fn to_timespec(time: SystemTime) -> timespec {
            match time.duration_since(UNIX_EPOCH) {
                Ok(d) => timespec { tv_sec: d.as_secs() as i64, tv_nsec: d.subsec_nanos() as i64 },
                Err(e) => {
                    // The nanoseconds count forward from the second before the time.
                    let (secs, nanos) = (e.duration().as_secs() as i64, e.duration().subsec_nanos());
                    if nanos == 0 {
                        timespec { tv_sec: -secs, tv_nsec: 0 }
                    } else {
                        timespec { tv_sec: -secs - 1, tv_nsec: 1_000_000_000 - nanos as i64 }
                    }
                }
            }
        }

        /// An open file descriptor.
        pub struct File(OwnedFd);
        impl File {
            fn fd(&self) -> c_int { self.0.as_raw_fd() }
            pub fn sync_all(&self) -> io::Result<()> {
                #[cfg(target_os = "macos")]
                const F_FULLFSYNC: c_int = 51;
                #[cfg(target_os = "macos")]
                return __cvt_r(|| unsafe { fcntl(self.fd(), F_FULLFSYNC) }).map(drop);
                #[cfg(not(target_os = "macos"))]
                return __cvt_r(|| unsafe { fsync(self.fd()) }).map(drop);
            }
            pub fn sync_data(&self) -> io::Result<()> {
                #[cfg(target_os = "macos")]
                return self.sync_all();
                #[cfg(not(target_os = "macos"))]
                return __cvt_r(|| unsafe { fdatasync(self.fd()) }).map(drop);
            }
            pub fn set_len(&self, size: u64) -> io::Result<()> {
                let size = i64::try_from(size).map_err(|e| Error::new(ErrorKind::InvalidInput, e))?;
                __cvt_r(|| unsafe { ftruncate(self.fd(), size) }).map(drop)
            }
            pub fn metadata(&self) -> io::Result<Metadata> { FileAttr::of_fd(self.fd()).map(Metadata) }
            pub fn try_clone(&self) -> io::Result<File> { self.0.try_clone().map(File) }
            pub fn set_permissions(&self, perm: Permissions) -> io::Result<()> {
                __cvt_r(|| unsafe { fchmod(self.fd(), perm.0.mode.0) }).map(drop)
            }
            #[cfg(target_os = "macos")]
            pub fn set_times(&self, times: super::FileTimes) -> io::Result<()> {
                times.0.apply(|list, values, size| unsafe { fsetattrlist(self.fd(), list, values, size, 0) })
            }
            #[cfg(target_os = "linux")]
            pub fn set_times(&self, times: super::FileTimes) -> io::Result<()> {
                __cvt(unsafe { futimens(self.fd(), times.0.specs().as_ptr()) }).map(drop)
            }

            pub fn lock(&self) -> io::Result<()> { self.flock(LOCK_EX) }
            pub fn lock_shared(&self) -> io::Result<()> { self.flock(LOCK_SH) }
            pub fn unlock(&self) -> io::Result<()> { self.flock(LOCK_UN) }
            pub fn try_lock(&self) -> Result<(), TryLockError> { self.try_flock(LOCK_EX) }
            pub fn try_lock_shared(&self) -> Result<(), TryLockError> { self.try_flock(LOCK_SH) }
            fn flock(&self, operation: c_int) -> io::Result<()> {
                __cvt(unsafe { flock(self.fd(), operation) }).map(drop)
            }
            fn try_flock(&self, operation: c_int) -> Result<(), TryLockError> {
                self.flock(operation | LOCK_NB).map_err(|e| match e.kind() {
                    ErrorKind::WouldBlock => TryLockError::WouldBlock,
                    _ => TryLockError::Error(e),
                })
            }

            pub(super) fn __read(&self, buf: &mut [u8]) -> io::Result<usize> {
                let count = buf.len().min(TRANSFER_MAX);
                Ok(__cvt(unsafe { c_read(self.fd(), buf.as_mut_ptr().cast(), count) })? as usize)
            }
            pub(super) fn __write(&self, buf: &[u8]) -> io::Result<usize> {
                let count = buf.len().min(TRANSFER_MAX);
                Ok(__cvt(unsafe { c_write(self.fd(), buf.as_ptr().cast(), count) })? as usize)
            }
            // `IoSlice` and `IoSliceMut` have the layout of `iovec`.
            pub(super) fn __read_vectored(&self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
                let count = bufs.len().min(IOV_MAX) as c_int;
                Ok(__cvt(unsafe { readv(self.fd(), bufs.as_mut_ptr().cast(), count) })? as usize)
            }
            pub(super) fn __write_vectored(&self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
                let count = bufs.len().min(IOV_MAX) as c_int;
                Ok(__cvt(unsafe { writev(self.fd(), bufs.as_ptr().cast(), count) })? as usize)
            }
            pub(super) fn __seek(&self, pos: SeekFrom) -> io::Result<u64> {
                let (whence, offset) = match pos {
                    SeekFrom::Start(offset) => (0, offset as i64),
                    SeekFrom::Current(offset) => (1, offset),
                    SeekFrom::End(offset) => (2, offset),
                };
                Ok(__cvt(unsafe { lseek(self.fd(), offset, whence) })? as u64)
            }
        }
        impl FileExt for File {
            fn read_at(&self, buf: &mut [u8], offset: u64) -> io::Result<usize> {
                let count = buf.len().min(TRANSFER_MAX);
                let read = unsafe { pread(self.fd(), buf.as_mut_ptr().cast(), count, offset as i64) };
                Ok(__cvt(read)? as usize)
            }
            fn write_at(&self, buf: &[u8], offset: u64) -> io::Result<usize> {
                let count = buf.len().min(TRANSFER_MAX);
                let written = unsafe { pwrite(self.fd(), buf.as_ptr().cast(), count, offset as i64) };
                Ok(__cvt(written)? as usize)
            }
        }
        impl fmt::Debug for File {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let mut d = f.debug_struct("File");
                d.field("fd", &self.fd());
                if let Some(path) = path_of_fd(self.fd()) {
                    d.field("path", &path);
                }
                let flags = unsafe { fcntl(self.fd(), F_GETFL) };
                let access = flags & O_ACCMODE;
                if flags != -1 && access != O_ACCMODE {
                    d.field("read", &(access != O_WRONLY)).field("write", &(access != O_RDONLY));
                }
                d.finish()
            }
        }
        #[cfg(target_os = "macos")]
        fn path_of_fd(fd: c_int) -> Option<PathBuf> {
            const F_GETPATH: c_int = 50;
            let mut buf = [0u8; 1024];
            __cvt(unsafe { fcntl(fd, F_GETPATH, buf.as_mut_ptr()) }).ok()?;
            CStr::from_bytes_until_nul(&buf).ok().map(os_path)
        }
        #[cfg(target_os = "linux")]
        fn path_of_fd(fd: c_int) -> Option<PathBuf> { read_link(format!("/proc/self/fd/{fd}")).ok() }

        impl AsFd for File {
            fn as_fd(&self) -> BorrowedFd<'_> { self.0.as_fd() }
        }
        impl AsRawFd for File {
            fn as_raw_fd(&self) -> RawFd { self.fd() }
        }
        impl IntoRawFd for File {
            fn into_raw_fd(self) -> RawFd { self.0.into_raw_fd() }
        }
        impl FromRawFd for File {
            unsafe fn from_raw_fd(fd: RawFd) -> File { File(unsafe { OwnedFd::from_raw_fd(fd) }) }
        }
        impl From<OwnedFd> for File {
            fn from(fd: OwnedFd) -> File { File(fd) }
        }
        impl From<File> for OwnedFd {
            fn from(file: File) -> OwnedFd { file.0 }
        }

        #[derive(Clone, Debug)]
        pub struct OpenOptions {
            pub(crate) read: bool,
            pub(crate) write: bool,
            pub(crate) append: bool,
            pub(crate) truncate: bool,
            pub(crate) create: bool,
            pub(crate) create_new: bool,
            custom_flags: i32,
            mode: Mode,
        }
        impl OpenOptions {
            pub fn new() -> OpenOptions {
                OpenOptions {
                    read: false,
                    write: false,
                    append: false,
                    truncate: false,
                    create: false,
                    create_new: false,
                    custom_flags: 0,
                    mode: Mode(0o666),
                }
            }
        }
        impl OpenOptionsExt for super::OpenOptions {
            fn mode(&mut self, mode: u32) -> &mut super::OpenOptions {
                self.0.mode = Mode(mode as mode_t);
                self
            }
            fn custom_flags(&mut self, flags: i32) -> &mut super::OpenOptions {
                self.0.custom_flags = flags;
                self
            }
        }
        pub fn open(path: &Path, options: &super::OpenOptions) -> io::Result<File> {
            options.check()?;
            let path = c_path(path)?;
            let o = &options.0;
            let access = match (o.read, o.write || o.append) {
                (true, true) => O_RDWR,
                (false, true) => O_WRONLY,
                _ => O_RDONLY,
            };
            let creation = match (o.create_new, o.create, o.truncate) {
                (true, _, _) => O_CREAT | O_EXCL,
                (false, true, true) => O_CREAT | O_TRUNC,
                (false, true, false) => O_CREAT,
                (false, false, true) => O_TRUNC,
                (false, false, false) => 0,
            };
            let append = if o.append { O_APPEND } else { 0 };
            let flags = O_CLOEXEC | access | append | creation | (o.custom_flags & !O_ACCMODE);
            let fd = __cvt_r(|| unsafe { c_open(path.as_ptr(), flags, o.mode.0 as c_int) })?;
            Ok(unsafe { File::from_raw_fd(fd) })
        }

        /// File mode bits, shown in octal and as `ls -l` shows them.
        #[derive(Copy, Clone, PartialEq, Eq)]
        pub struct Mode(mode_t);
        impl Mode {
            fn kind(self) -> mode_t { self.0 & S_IFMT }
        }
        impl fmt::Debug for Mode {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let mode = self.0;
                write!(f, "0o{mode:06o}")?;
                let kind = match self.kind() {
                    S_IFDIR => 'd',
                    S_IFBLK => 'b',
                    S_IFCHR => 'c',
                    S_IFLNK => 'l',
                    S_IFIFO => 'p',
                    S_IFREG => '-',
                    _ => return Ok(()),
                };
                write!(f, " ({kind}")?;
                // Each class has the bits `rwx` and one special bit shown in place of `x`.
                let sticky = if kind == 'd' { ['t', 'T'] } else { ['x', '-'] };
                for (shift, special, shown) in [(6, 0o4000, ['s', 'S']), (3, 0o2000, ['s', 'S']), (0, 0o1000, sticky)] {
                    let bits = mode >> shift;
                    f.write_str(if bits & 4 != 0 { "r" } else { "-" })?;
                    f.write_str(if bits & 2 != 0 { "w" } else { "-" })?;
                    let [both, only_special] = if mode & special != 0 { shown } else { ['x', '-'] };
                    write!(f, "{}", if bits & 1 != 0 { both } else { only_special })?;
                }
                f.write_str(")")
            }
        }

        #[derive(Clone, PartialEq, Eq, Debug)]
        pub struct FilePermissions {
            mode: Mode,
        }
        impl FilePermissions {
            pub fn readonly(&self) -> bool { self.mode.0 & 0o222 == 0 }
            pub fn set_readonly(&mut self, readonly: bool) {
                if readonly { self.mode.0 &= !0o222 } else { self.mode.0 |= 0o222 }
            }
        }
        impl PermissionsExt for Permissions {
            fn mode(&self) -> u32 { self.0.mode.0 as u32 }
            fn set_mode(&mut self, mode: u32) { self.0.mode = Mode(mode as mode_t); }
            fn from_mode(mode: u32) -> Permissions {
                Permissions(FilePermissions { mode: Mode(mode as mode_t) })
            }
        }

        #[derive(Copy, Clone)]
        pub struct FileType(Mode);
        impl FileType {
            pub fn is_dir(&self) -> bool { self.0.kind() == S_IFDIR }
            pub fn is_file(&self) -> bool { self.0.kind() == S_IFREG }
            pub fn is_symlink(&self) -> bool { self.0.kind() == S_IFLNK }
        }
        impl PartialEq for FileType {
            fn eq(&self, other: &FileType) -> bool { self.0.kind() == other.0.kind() }
        }
        impl Eq for FileType {}
        impl Hash for FileType {
            fn hash<H: Hasher>(&self, state: &mut H) { self.0.kind().hash(state) }
        }
        impl FileTypeExt for super::FileType {
            fn is_block_device(&self) -> bool { self.0.0.kind() == S_IFBLK }
            fn is_char_device(&self) -> bool { self.0.0.kind() == S_IFCHR }
            fn is_fifo(&self) -> bool { self.0.0.kind() == S_IFIFO }
            fn is_socket(&self) -> bool { self.0.0.kind() == S_IFSOCK }
        }

        #[derive(Copy, Clone, Debug, Default)]
        pub struct FileTimes {
            pub(crate) accessed: Option<SystemTime>,
            pub(crate) modified: Option<SystemTime>,
            #[cfg(target_os = "macos")]
            created: Option<SystemTime>,
        }
        impl FileTimes {
            /// Calls `set` with an attribute list, the values, and their size.
            #[cfg(target_os = "macos")]
            fn apply(
                self,
                set: impl FnOnce(*mut c_void, *mut c_void, usize) -> c_int,
            ) -> io::Result<()> {
                #[repr(C)]
                struct attrlist {
                    bitmapcount: u16,
                    reserved: u16,
                    commonattr: u32,
                    volattr: u32,
                    dirattr: u32,
                    fileattr: u32,
                    forkattr: u32,
                }
                const ATTR_BIT_MAP_COUNT: u16 = 5;
                // The values follow each other in the order of their bits.
                let given = [(0x200, self.created), (0x400, self.modified), (0x1000, self.accessed)];
                let mut list = attrlist {
                    bitmapcount: ATTR_BIT_MAP_COUNT,
                    reserved: 0,
                    commonattr: 0,
                    volattr: 0,
                    dirattr: 0,
                    fileattr: 0,
                    forkattr: 0,
                };
                let mut values = Vec::new();
                for (bit, time) in given {
                    if let Some(time) = time {
                        list.commonattr |= bit;
                        values.push(to_timespec(time));
                    }
                }
                let size = values.len() * size_of::<timespec>();
                __cvt(set((&raw mut list).cast(), values.as_mut_ptr().cast(), size)).map(drop)
            }
            /// The times of the access and of the change, as `utimensat` takes them.
            #[cfg(target_os = "linux")]
            fn specs(self) -> [timespec; 2] {
                const UTIME_OMIT: timespec = timespec { tv_sec: 0, tv_nsec: 0x3fff_fffe };
                [self.accessed, self.modified].map(|time| time.map_or(UTIME_OMIT, to_timespec))
            }
        }
        #[cfg(target_os = "macos")]
        impl crate::os::macos::fs::FileTimesExt for super::FileTimes {
            fn set_created(mut self, t: SystemTime) -> super::FileTimes {
                self.0.created = Some(t);
                self
            }
        }

        #[derive(Clone)]
        pub struct FileAttr {
            stat: stat,
            #[cfg(target_os = "linux")]
            created: Option<SystemTime>,
        }
        impl FileAttr {
            pub fn file_type(&self) -> FileType { FileType(Mode(self.stat.st_mode)) }
            pub fn size(&self) -> u64 { self.stat.st_size as u64 }
            pub fn permissions(&self) -> FilePermissions {
                FilePermissions { mode: Mode(self.stat.st_mode) }
            }
            pub fn modified(&self) -> SystemTime { time(self.stat.st_mtime, self.stat.st_mtime_nsec) }
            pub fn accessed(&self) -> SystemTime { time(self.stat.st_atime, self.stat.st_atime_nsec) }
        }
        #[cfg(target_os = "macos")]
        impl FileAttr {
            pub fn created(&self) -> io::Result<SystemTime> {
                Ok(time(self.stat.st_birthtime, self.stat.st_birthtime_nsec))
            }
            fn read(call: impl FnOnce(*mut stat) -> c_int) -> io::Result<FileAttr> {
                let mut stat = unsafe { crate::mem::zeroed() };
                __cvt(call(&mut stat))?;
                Ok(FileAttr { stat })
            }
            fn of_fd(fd: c_int) -> io::Result<FileAttr> {
                FileAttr::read(|buf| unsafe { fstat(fd, buf) })
            }
            fn of_path(path: &CStr, follow: bool) -> io::Result<FileAttr> {
                let call = if follow { c_stat } else { c_lstat };
                FileAttr::read(|buf| unsafe { call(path.as_ptr(), buf) })
            }
        }
        #[cfg(target_os = "linux")]
        impl FileAttr {
            pub fn created(&self) -> io::Result<SystemTime> {
                self.created.ok_or_else(|| {
                    Error::__const(
                        ErrorKind::Uncategorized,
                        "creation time is not available for the filesystem",
                    )
                })
            }
            /// Reads the attributes with `statx`, which also tells the creation time, or with
            /// `fallback` if the kernel does not have it.
            fn read(
                dir: c_int,
                path: &CStr,
                flags: c_int,
                fallback: impl FnOnce(*mut stat) -> c_int,
            ) -> io::Result<FileAttr> {
                #[cfg(target_arch = "x86_64")]
                const SYS_STATX: crate::ffi::c_long = 332;
                #[cfg(target_arch = "aarch64")]
                const SYS_STATX: crate::ffi::c_long = 291;
                const STATX_BASIC_STATS: u32 = 0x7ff;
                const STATX_BTIME: u32 = 0x800;
                const ENOSYS: i32 = 38;
                #[derive(Copy, Clone)]
                #[repr(C)]
                struct statx_timestamp {
                    tv_sec: i64,
                    tv_nsec: u32,
                    __pad: i32,
                }
                #[repr(C)]
                struct statx {
                    stx_mask: u32,
                    stx_blksize: u32,
                    stx_attributes: u64,
                    stx_nlink: u32,
                    stx_uid: u32,
                    stx_gid: u32,
                    stx_mode: u16,
                    __pad0: u16,
                    stx_ino: u64,
                    stx_size: u64,
                    stx_blocks: u64,
                    stx_attributes_mask: u64,
                    stx_atime: statx_timestamp,
                    stx_btime: statx_timestamp,
                    stx_ctime: statx_timestamp,
                    stx_mtime: statx_timestamp,
                    stx_rdev_major: u32,
                    stx_rdev_minor: u32,
                    stx_dev_major: u32,
                    stx_dev_minor: u32,
                    __spare: [u64; 14],
                }
                // The encoding of device numbers in user space.
                fn makedev(major: u32, minor: u32) -> u64 {
                    let (major, minor) = (major as u64, minor as u64);
                    (major & 0xffff_f000) << 32
                        | (major & 0xfff) << 8
                        | (minor & 0xffff_ff00) << 12
                        | (minor & 0xff)
                }
                let mut stat: stat = unsafe { crate::mem::zeroed() };
                let mut x: statx = unsafe { crate::mem::zeroed() };
                let mask = STATX_BASIC_STATS | STATX_BTIME;
                let result =
                    __cvt(unsafe { syscall(SYS_STATX, dir, path.as_ptr(), flags, mask, &raw mut x) });
                match result {
                    Ok(_) => {}
                    Err(e) if e.raw_os_error() == Some(ENOSYS) => {
                        __cvt(fallback(&mut stat))?;
                        return Ok(FileAttr { stat, created: None });
                    }
                    Err(e) => return Err(e),
                }
                stat.st_dev = makedev(x.stx_dev_major, x.stx_dev_minor);
                stat.st_ino = x.stx_ino;
                stat.st_nlink = x.stx_nlink as _;
                stat.st_mode = x.stx_mode as u32;
                stat.st_uid = x.stx_uid;
                stat.st_gid = x.stx_gid;
                stat.st_rdev = makedev(x.stx_rdev_major, x.stx_rdev_minor);
                stat.st_size = x.stx_size as i64;
                stat.st_blksize = x.stx_blksize as _;
                stat.st_blocks = x.stx_blocks as i64;
                (stat.st_atime, stat.st_atime_nsec) = (x.stx_atime.tv_sec, x.stx_atime.tv_nsec as i64);
                (stat.st_mtime, stat.st_mtime_nsec) = (x.stx_mtime.tv_sec, x.stx_mtime.tv_nsec as i64);
                (stat.st_ctime, stat.st_ctime_nsec) = (x.stx_ctime.tv_sec, x.stx_ctime.tv_nsec as i64);
                let created = (x.stx_mask & STATX_BTIME != 0)
                    .then(|| time(x.stx_btime.tv_sec, x.stx_btime.tv_nsec as i64));
                Ok(FileAttr { stat, created })
            }
            fn of_fd(fd: c_int) -> io::Result<FileAttr> {
                const AT_EMPTY_PATH: c_int = 0x1000;
                FileAttr::read(fd, c"", AT_EMPTY_PATH, |buf| unsafe { fstat(fd, buf) })
            }
            fn of_path(path: &CStr, follow: bool) -> io::Result<FileAttr> {
                const AT_SYMLINK_NOFOLLOW: c_int = 0x100;
                let (call, flags): (unsafe extern "C" fn(_, _) -> _, _) =
                    if follow { (c_stat, 0) } else { (c_lstat, AT_SYMLINK_NOFOLLOW) };
                FileAttr::read(AT_FDCWD, path, flags, |buf| unsafe { call(path.as_ptr(), buf) })
            }
        }
        impl MetadataExt for Metadata {
            fn dev(&self) -> u64 { self.0.stat.st_dev as u64 }
            fn ino(&self) -> u64 { self.0.stat.st_ino }
            fn mode(&self) -> u32 { self.0.stat.st_mode as u32 }
            fn nlink(&self) -> u64 { self.0.stat.st_nlink as u64 }
            fn uid(&self) -> u32 { self.0.stat.st_uid }
            fn gid(&self) -> u32 { self.0.stat.st_gid }
            fn rdev(&self) -> u64 { self.0.stat.st_rdev as u64 }
            fn size(&self) -> u64 { self.0.stat.st_size as u64 }
            fn atime(&self) -> i64 { self.0.stat.st_atime }
            fn atime_nsec(&self) -> i64 { self.0.stat.st_atime_nsec }
            fn mtime(&self) -> i64 { self.0.stat.st_mtime }
            fn mtime_nsec(&self) -> i64 { self.0.stat.st_mtime_nsec }
            fn ctime(&self) -> i64 { self.0.stat.st_ctime }
            fn ctime_nsec(&self) -> i64 { self.0.stat.st_ctime_nsec }
            fn blksize(&self) -> u64 { self.0.stat.st_blksize as u64 }
            fn blocks(&self) -> u64 { self.0.stat.st_blocks as u64 }
        }
        #[cfg(target_os = "macos")]
        impl crate::os::macos::fs::MetadataExt for Metadata {
            fn as_raw_stat(&self) -> &stat { &self.0.stat }
            fn st_lspare(&self) -> u32 { self.0.stat.st_lspare as u32 }
            fn st_qspare(&self) -> [u64; 2] { self.0.stat.st_qspare.map(|part| part as u64) }
            fn st_birthtime(&self) -> i64 { self.0.stat.st_birthtime }
            fn st_birthtime_nsec(&self) -> i64 { self.0.stat.st_birthtime_nsec }
            fn st_flags(&self) -> u32 { self.0.stat.st_flags }
            fn st_gen(&self) -> u32 { self.0.stat.st_gen }
        }
        #[cfg(target_os = "linux")]
        impl crate::os::linux::fs::MetadataExt for Metadata {
            fn as_raw_stat(&self) -> &stat { &self.0.stat }
        }

        /// An open directory, closed when its iterator and all entries are gone.
        struct Stream {
            dir: *mut c_void,
            root: PathBuf,
        }
        // The stream is read only through `&mut ReadDir`.
        unsafe impl Send for Stream {}
        unsafe impl Sync for Stream {}
        impl Drop for Stream {
            fn drop(&mut self) { unsafe { closedir(self.dir) }; }
        }

        pub struct ReadDir {
            stream: Arc<Stream>,
            done: bool,
        }
        impl ReadDir {
            fn new(dir: *mut c_void, root: PathBuf) -> io::Result<ReadDir> {
                if dir.is_null() {
                    return Err(Error::last_os_error());
                }
                Ok(ReadDir { stream: Arc::new(Stream { dir, root }), done: false })
            }
        }
        impl fmt::Debug for ReadDir {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_tuple("ReadDir").field(&self.stream.root).finish()
            }
        }
        impl Iterator for ReadDir {
            type Item = io::Result<DirEntry>;
            fn next(&mut self) -> Option<io::Result<DirEntry>> {
                while !self.done {
                    // A null pointer means an error only if `errno` was set by the call.
                    let entry = unsafe {
                        *__errno() = 0;
                        readdir(self.stream.dir)
                    };
                    if entry.is_null() {
                        self.done = true;
                        let error = Error::last_os_error();
                        return (error.raw_os_error() != Some(0)).then_some(Err(error));
                    }
                    let name = unsafe { CStr::from_ptr((&raw const (*entry).d_name).cast()) };
                    if name != c"." && name != c".." {
                        return Some(Ok(DirEntry {
                            ino: unsafe { (*entry).d_ino },
                            kind: unsafe { (*entry).d_type },
                            name: name.to_owned(),
                            stream: self.stream.clone(),
                        }));
                    }
                }
                None
            }
        }

        pub struct DirEntry {
            stream: Arc<Stream>,
            ino: u64,
            kind: u8,
            name: CString,
        }
        impl DirEntry {
            pub fn path(&self) -> PathBuf { self.stream.root.join(OsStr::from_bytes(self.name.to_bytes())) }
            pub fn file_name(&self) -> OsString { OsStr::from_bytes(self.name.to_bytes()).to_os_string() }
            pub fn metadata(&self) -> io::Result<Metadata> { symlink_metadata(self.path()) }
            pub fn file_type(&self) -> io::Result<super::FileType> {
                if self.kind == DT_UNKNOWN {
                    return self.metadata().map(|m| m.file_type());
                }
                // `DTTOIF`: the entry kinds are the type bits of a file mode.
                Ok(super::FileType(FileType(Mode((self.kind as mode_t) << 12))))
            }
        }
        impl DirEntryExt for DirEntry {
            fn ino(&self) -> u64 { self.ino }
        }
        pub fn read_dir<P: AsRef<Path>>(path: P) -> io::Result<ReadDir> {
            let dir = c_path(&path)?;
            ReadDir::new(unsafe { opendir(dir.as_ptr()) }, path.as_ref().to_path_buf())
        }

        #[derive(Debug)]
        pub struct DirBuilder {
            mode: Mode,
        }
        impl DirBuilder {
            pub fn new() -> DirBuilder { DirBuilder { mode: Mode(0o777) } }
            pub fn mkdir(&self, path: &Path) -> io::Result<()> {
                let path = c_path(path)?;
                __cvt(unsafe { mkdir(path.as_ptr(), self.mode.0) }).map(drop)
            }
        }
        impl DirBuilderExt for super::DirBuilder {
            fn mode(&mut self, mode: u32) -> &mut super::DirBuilder {
                self.inner.mode = Mode(mode as mode_t);
                self
            }
        }

        pub fn metadata<P: AsRef<Path>>(path: P) -> io::Result<Metadata> {
            FileAttr::of_path(&c_path(&path)?, true).map(Metadata)
        }
        pub fn symlink_metadata<P: AsRef<Path>>(path: P) -> io::Result<Metadata> {
            FileAttr::of_path(&c_path(&path)?, false).map(Metadata)
        }
        pub fn remove_file<P: AsRef<Path>>(path: P) -> io::Result<()> {
            let path = c_path(&path)?;
            __cvt(unsafe { unlink(path.as_ptr()) }).map(drop)
        }
        pub fn remove_dir<P: AsRef<Path>>(path: P) -> io::Result<()> {
            let path = c_path(&path)?;
            __cvt(unsafe { rmdir(path.as_ptr()) }).map(drop)
        }
        pub fn rename<P: AsRef<Path>, Q: AsRef<Path>>(from: P, to: Q) -> io::Result<()> {
            let (from, to) = (c_path(&from)?, c_path(&to)?);
            __cvt(unsafe { c_rename(from.as_ptr(), to.as_ptr()) }).map(drop)
        }
        pub fn hard_link<P: AsRef<Path>, Q: AsRef<Path>>(original: P, link_path: Q) -> io::Result<()> {
            let (original, new) = (c_path(&original)?, c_path(&link_path)?);
            // POSIX leaves open whether `link` follows a symbolic link; `linkat` does not.
            __cvt(unsafe { linkat(AT_FDCWD, original.as_ptr(), AT_FDCWD, new.as_ptr(), 0) }).map(drop)
        }
        pub fn soft_link(original: &Path, link: &Path) -> io::Result<()> {
            let (original, link) = (c_path(original)?, c_path(link)?);
            __cvt(unsafe { c_symlink(original.as_ptr(), link.as_ptr()) }).map(drop)
        }
        pub fn set_permissions<P: AsRef<Path>>(path: P, perm: Permissions) -> io::Result<()> {
            let path = c_path(&path)?;
            __cvt_r(|| unsafe { chmod(path.as_ptr(), perm.0.mode.0) }).map(drop)
        }
        pub fn set_times<P: AsRef<Path>>(path: P, times: super::FileTimes) -> io::Result<()> {
            set_times_at(path.as_ref(), times, true)
        }
        pub fn set_times_nofollow<P: AsRef<Path>>(path: P, times: super::FileTimes) -> io::Result<()> {
            set_times_at(path.as_ref(), times, false)
        }
        #[cfg(target_os = "macos")]
        fn set_times_at(path: &Path, times: super::FileTimes, follow: bool) -> io::Result<()> {
            const FSOPT_NOFOLLOW: u32 = 1;
            let path = c_path(path)?;
            let options = if follow { 0 } else { FSOPT_NOFOLLOW };
            times.0.apply(|list, values, size| unsafe {
                setattrlist(path.as_ptr(), list, values, size, options)
            })
        }
        #[cfg(target_os = "linux")]
        fn set_times_at(path: &Path, times: super::FileTimes, follow: bool) -> io::Result<()> {
            const AT_SYMLINK_NOFOLLOW: c_int = 0x100;
            let path = c_path(path)?;
            let flags = if follow { 0 } else { AT_SYMLINK_NOFOLLOW };
            let times = times.0.specs();
            __cvt(unsafe { utimensat(AT_FDCWD, path.as_ptr(), times.as_ptr(), flags) }).map(drop)
        }
        pub fn read_link<P: AsRef<Path>>(path: P) -> io::Result<PathBuf> {
            let path = c_path(&path)?;
            let mut buf = vec![0u8; 256];
            loop {
                let read = unsafe { readlink(path.as_ptr(), buf.as_mut_ptr().cast(), buf.len()) };
                let read = __cvt(read)? as usize;
                // A full buffer may hold only the start of the link.
                if read < buf.len() {
                    buf.truncate(read);
                    return Ok(PathBuf::from(OsString::from_vec(buf)));
                }
                buf.resize(buf.len() * 2, 0);
            }
        }
        pub fn canonicalize<P: AsRef<Path>>(path: P) -> io::Result<PathBuf> {
            let path = c_path(&path)?;
            unsafe {
                let resolved = realpath(path.as_ptr(), crate::ptr::null_mut());
                if resolved.is_null() {
                    return Err(Error::last_os_error());
                }
                let result = os_path(CStr::from_ptr(resolved));
                free(resolved.cast());
                Ok(result)
            }
        }

        pub fn remove_dir_all<P: AsRef<Path>>(path: P) -> io::Result<()> {
            if symlink_metadata(&path)?.is_symlink() {
                remove_file(path)
            } else {
                remove_tree(None, &c_path(&path)?)
            }
        }
        /// Removes the directory `name` in `parent`. Entries are named relative to open
        /// directories, so that replacing a directory with a link cannot redirect the removal.
        fn remove_tree(parent: Option<c_int>, name: &CStr) -> io::Result<()> {
            let at = parent.unwrap_or(AT_FDCWD);
            let flags = O_CLOEXEC | O_RDONLY | O_NOFOLLOW | O_DIRECTORY;
            let fd = match __cvt_r(|| unsafe { openat(at, name.as_ptr(), flags) }) {
                Ok(fd) => unsafe { OwnedFd::from_raw_fd(fd) },
                // The entry is not a directory.
                Err(e) if parent.is_some() && matches!(e.raw_os_error(), Some(ENOTDIR | ELOOP)) => {
                    return __cvt(unsafe { unlinkat(at, name.as_ptr(), 0) }).map(drop);
                }
                Err(e) => return Err(e),
            };
            let entries = ReadDir::new(unsafe { fdopendir(fd.as_raw_fd()) }, PathBuf::new())?;
            // The stream owns the descriptor now.
            let _ = fd.into_raw_fd();
            let dir = unsafe { dirfd(entries.stream.dir) };
            for entry in entries {
                let entry = entry?;
                allow_missing(if entry.kind == DT_DIR || entry.kind == DT_UNKNOWN {
                    remove_tree(Some(dir), &entry.name)
                } else {
                    __cvt(unsafe { unlinkat(dir, entry.name.as_ptr(), 0) }).map(drop)
                })?;
            }
            allow_missing(__cvt(unsafe { unlinkat(at, name.as_ptr(), AT_REMOVEDIR) }).map(drop))
        }

        /// Creates the target of a copy with the permissions of the source.
        fn open_target(to: &Path, source: &Metadata) -> io::Result<(File, Metadata)> {
            let perm = source.permissions();
            let mut options = super::OpenOptions::new();
            let writer = options.mode(perm.mode()).write(true).create(true).truncate(true).open(to)?;
            let metadata = writer.metadata()?;
            // An existing file keeps its mode when it is opened; pipes and devices keep it always.
            if metadata.is_file() {
                writer.set_permissions(perm)?;
            }
            Ok((writer, metadata))
        }
        #[cfg(not(target_os = "macos"))]
        pub fn copy<P: AsRef<Path>, Q: AsRef<Path>>(from: P, to: Q) -> io::Result<u64> {
            let (mut reader, metadata) = open_source(from.as_ref())?;
            let (mut writer, _) = open_target(to.as_ref(), &metadata)?;
            io::copy(&mut reader, &mut writer)
        }
        #[cfg(target_os = "macos")]
        pub fn copy<P: AsRef<Path>, Q: AsRef<Path>>(from: P, to: Q) -> io::Result<u64> {
            const COPYFILE_DATA: u32 = 1 << 3;
            const COPYFILE_ALL: u32 = 0xf;
            const COPYFILE_STATE_COPIED: u32 = 8;
            const EEXIST: i32 = 17;
            const EXDEV: i32 = 18;
            const ENOTSUP: i32 = 45;
            struct State(*mut c_void);
            impl Drop for State {
                fn drop(&mut self) { unsafe { copyfile_state_free(self.0) }; }
            }

            let (reader, metadata) = open_source(from.as_ref())?;
            let target = c_path(&to)?;
            match __cvt(unsafe { fclonefileat(reader.fd(), AT_FDCWD, target.as_ptr(), 0) }) {
                Ok(_) => return Ok(metadata.len()),
                // The target exists or the volume cannot clone.
                Err(e) if matches!(e.raw_os_error(), Some(ENOTSUP | EEXIST | EXDEV)) => {}
                Err(e) => return Err(e),
            }
            let (writer, target) = open_target(to.as_ref(), &metadata)?;
            let state = State(unsafe { copyfile_state_alloc() });
            if state.0.is_null() {
                return Err(Error::last_os_error());
            }
            let flags = if target.is_file() { COPYFILE_ALL } else { COPYFILE_DATA };
            let mut copied = 0i64;
            __cvt(unsafe { fcopyfile(reader.fd(), writer.fd(), state.0, flags) })?;
            __cvt(unsafe {
                copyfile_state_get(state.0, COPYFILE_STATE_COPIED, (&raw mut copied).cast())
            })?;
            Ok(copied as u64)
        }
    }

    /// The files of the directories that the host opens for a program. They have no
    /// permissions, and the C library does not make links or set times.
    #[cfg(target_os = "wasi")]
    mod sys {
        use super::*;
        use crate::ffi::{CStr, CString, OsStr, c_char, c_int, c_long, c_ulong, c_void};
        use crate::io::{__cvt, __errno};
        use crate::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, IntoRawFd, OwnedFd, RawFd};
        use crate::os::wasi::ffi::OsStrExt;

        const O_WRONLY: c_int = 1;
        const O_RDWR: c_int = 2;
        const O_CREAT: c_int = 0x40;
        const O_EXCL: c_int = 0x80;
        const O_TRUNC: c_int = 0x200;
        const O_APPEND: c_int = 0x400;
        const S_IFMT: u32 = 0o170000;
        const S_IFDIR: u32 = 0o040000;
        const S_IFREG: u32 = 0o100000;
        const S_IFLNK: u32 = 0o120000;
        const DT_UNKNOWN: u8 = 0;

        #[derive(Copy, Clone)]
        #[repr(C)]
        struct Timespec {
            secs: i64,
            nanos: c_long,
        }
        /// `struct stat`.
        #[derive(Clone)]
        #[repr(C)]
        pub struct FileAttr {
            dev: u64,
            ino: u64,
            nlink: c_int,
            mode: u32,
            uid: u32,
            gid: u32,
            rdev: u64,
            size: i64,
            blksize: c_int,
            blocks: i64,
            accessed: Timespec,
            modified: Timespec,
            changed: Timespec,
        }
        /// `struct dirent`.
        #[repr(C)]
        struct Dirent {
            ino: c_ulong,
            off: c_long,
            reclen: u16,
            kind: u8,
            name: [c_char; 256],
        }

        unsafe extern "C" {
            #[link_name = "open"]
            fn c_open(path: *const c_char, flags: c_int, ...) -> c_int;
            #[link_name = "read"]
            fn c_read(fd: c_int, buf: *mut c_void, count: usize) -> isize;
            #[link_name = "write"]
            fn c_write(fd: c_int, buf: *const c_void, count: usize) -> isize;
            fn readv(fd: c_int, bufs: *const c_void, count: c_int) -> isize;
            fn writev(fd: c_int, bufs: *const c_void, count: c_int) -> isize;
            fn lseek(fd: c_int, offset: i64, whence: c_int) -> i64;
            fn ftruncate(fd: c_int, length: i64) -> c_int;
            fn fsync(fd: c_int) -> c_int;
            fn fdatasync(fd: c_int) -> c_int;
            fn mkdir(path: *const c_char, mode: u32) -> c_int;
            fn rmdir(path: *const c_char) -> c_int;
            fn unlink(path: *const c_char) -> c_int;
            #[link_name = "rename"]
            fn c_rename(from: *const c_char, to: *const c_char) -> c_int;
            fn opendir(path: *const c_char) -> *mut c_void;
            fn readdir(dir: *mut c_void) -> *mut Dirent;
            fn closedir(dir: *mut c_void) -> c_int;
            #[link_name = "stat"]
            fn c_stat(path: *const c_char, buf: *mut FileAttr) -> c_int;
            #[link_name = "lstat"]
            fn c_lstat(path: *const c_char, buf: *mut FileAttr) -> c_int;
            fn fstat(fd: c_int, buf: *mut FileAttr) -> c_int;
        }

        /// The path as a C string.
        pub fn c_path<P: AsRef<Path> + ?Sized>(path: &P) -> io::Result<CString> {
            CString::new(path.as_ref().as_os_str().as_bytes()).map_err(|_| {
                Error::__const(ErrorKind::InvalidInput, "file name contained an unexpected NUL byte")
            })
        }
        fn unsupported<T>() -> io::Result<T> { Err(Error::__UNSUPPORTED) }

        /// An open file descriptor.
        pub struct File(OwnedFd);
        impl File {
            fn fd(&self) -> c_int { self.0.as_raw_fd() }
            pub fn sync_all(&self) -> io::Result<()> {
                __cvt(unsafe { fsync(self.fd()) }).map(drop)
            }
            pub fn sync_data(&self) -> io::Result<()> {
                __cvt(unsafe { fdatasync(self.fd()) }).map(drop)
            }
            pub fn set_len(&self, size: u64) -> io::Result<()> {
                let size = i64::try_from(size).map_err(|e| Error::new(ErrorKind::InvalidInput, e))?;
                __cvt(unsafe { ftruncate(self.fd(), size) }).map(drop)
            }
            pub fn metadata(&self) -> io::Result<Metadata> {
                FileAttr::read(|buf| unsafe { fstat(self.fd(), buf) })
            }
            pub fn try_clone(&self) -> io::Result<File> { self.0.try_clone().map(File) }
            pub fn set_permissions(&self, _: Permissions) -> io::Result<()> { unsupported() }
            pub fn set_times(&self, _: super::FileTimes) -> io::Result<()> { unsupported() }
            pub fn lock(&self) -> io::Result<()> { unsupported() }
            pub fn lock_shared(&self) -> io::Result<()> { unsupported() }
            pub fn unlock(&self) -> io::Result<()> { unsupported() }
            pub fn try_lock(&self) -> Result<(), TryLockError> {
                Err(TryLockError::Error(Error::__UNSUPPORTED))
            }
            pub fn try_lock_shared(&self) -> Result<(), TryLockError> { self.try_lock() }

            pub(super) fn __read(&self, buf: &mut [u8]) -> io::Result<usize> {
                let read = unsafe { c_read(self.fd(), buf.as_mut_ptr().cast(), buf.len()) };
                Ok(__cvt(read)? as usize)
            }
            pub(super) fn __write(&self, buf: &[u8]) -> io::Result<usize> {
                let written = unsafe { c_write(self.fd(), buf.as_ptr().cast(), buf.len()) };
                Ok(__cvt(written)? as usize)
            }
            // `IoSlice` and `IoSliceMut` have the layout of `iovec`.
            pub(super) fn __read_vectored(&self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
                let count = bufs.len() as c_int;
                Ok(__cvt(unsafe { readv(self.fd(), bufs.as_mut_ptr().cast(), count) })? as usize)
            }
            pub(super) fn __write_vectored(&self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
                let count = bufs.len() as c_int;
                Ok(__cvt(unsafe { writev(self.fd(), bufs.as_ptr().cast(), count) })? as usize)
            }
            pub(super) fn __seek(&self, pos: SeekFrom) -> io::Result<u64> {
                let (whence, offset) = match pos {
                    SeekFrom::Start(offset) => (0, offset as i64),
                    SeekFrom::Current(offset) => (1, offset),
                    SeekFrom::End(offset) => (2, offset),
                };
                Ok(__cvt(unsafe { lseek(self.fd(), offset, whence) })? as u64)
            }
        }
        impl fmt::Debug for File {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_struct("File").field("fd", &self.fd()).finish()
            }
        }
        impl AsFd for File {
            fn as_fd(&self) -> BorrowedFd<'_> { self.0.as_fd() }
        }
        impl AsRawFd for File {
            fn as_raw_fd(&self) -> RawFd { self.fd() }
        }
        impl IntoRawFd for File {
            fn into_raw_fd(self) -> RawFd { self.0.into_raw_fd() }
        }
        impl FromRawFd for File {
            unsafe fn from_raw_fd(fd: RawFd) -> File { File(unsafe { OwnedFd::from_raw_fd(fd) }) }
        }
        impl From<OwnedFd> for File {
            fn from(fd: OwnedFd) -> File { File(fd) }
        }
        impl From<File> for OwnedFd {
            fn from(file: File) -> OwnedFd { file.0 }
        }

        #[derive(Clone, Debug)]
        pub struct OpenOptions {
            pub(crate) read: bool,
            pub(crate) write: bool,
            pub(crate) append: bool,
            pub(crate) truncate: bool,
            pub(crate) create: bool,
            pub(crate) create_new: bool,
        }
        impl OpenOptions {
            pub fn new() -> OpenOptions {
                OpenOptions {
                    read: false,
                    write: false,
                    append: false,
                    truncate: false,
                    create: false,
                    create_new: false,
                }
            }
        }
        pub fn open(path: &Path, options: &super::OpenOptions) -> io::Result<File> {
            options.check()?;
            let path = c_path(path)?;
            let o = &options.0;
            let mut flags = match (o.read, o.write || o.append) {
                (true, true) => O_RDWR,
                (false, true) => O_WRONLY,
                _ => 0,
            };
            for (is_set, flag) in [
                (o.append, O_APPEND),
                (o.create || o.create_new, O_CREAT),
                (o.create_new, O_EXCL),
                (o.truncate && !o.create_new, O_TRUNC),
            ] {
                flags |= if is_set { flag } else { 0 };
            }
            let fd = __cvt(unsafe { c_open(path.as_ptr(), flags, 0o666 as c_int) })?;
            Ok(unsafe { File::from_raw_fd(fd) })
        }

        #[derive(Clone, PartialEq, Eq, Debug)]
        pub struct FilePermissions {
            readonly: bool,
        }
        impl FilePermissions {
            pub fn readonly(&self) -> bool { self.readonly }
            pub fn set_readonly(&mut self, readonly: bool) { self.readonly = readonly; }
        }

        #[derive(Copy, Clone, PartialEq, Eq, Hash)]
        pub struct FileType(u32);
        impl FileType {
            pub fn is_dir(&self) -> bool { self.0 == S_IFDIR }
            pub fn is_file(&self) -> bool { self.0 == S_IFREG }
            pub fn is_symlink(&self) -> bool { self.0 == S_IFLNK }
        }

        #[derive(Copy, Clone, Debug, Default)]
        pub struct FileTimes {
            pub(crate) accessed: Option<SystemTime>,
            pub(crate) modified: Option<SystemTime>,
        }

        impl FileAttr {
            fn read(call: impl FnOnce(*mut FileAttr) -> c_int) -> io::Result<Metadata> {
                let mut found = unsafe { crate::mem::zeroed() };
                __cvt(call(&mut found))?;
                Ok(Metadata(found))
            }
            pub fn file_type(&self) -> FileType { FileType(self.mode & S_IFMT) }
            pub fn size(&self) -> u64 { self.size as u64 }
            pub fn permissions(&self) -> FilePermissions { FilePermissions { readonly: false } }
            pub fn modified(&self) -> SystemTime { self.modified.time() }
            pub fn accessed(&self) -> SystemTime { self.accessed.time() }
            pub fn created(&self) -> io::Result<SystemTime> { unsupported() }
        }
        impl Timespec {
            fn time(self) -> SystemTime {
                UNIX_EPOCH + Duration::new(self.secs as u64, self.nanos as u32)
            }
        }

        /// An open directory, closed when its iterator and all entries are gone.
        struct Stream {
            dir: *mut c_void,
            root: PathBuf,
        }
        // The stream is read only through `&mut ReadDir`.
        unsafe impl Send for Stream {}
        unsafe impl Sync for Stream {}
        impl Drop for Stream {
            fn drop(&mut self) { unsafe { closedir(self.dir) }; }
        }

        pub struct ReadDir {
            stream: Arc<Stream>,
            done: bool,
        }
        impl fmt::Debug for ReadDir {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_tuple("ReadDir").field(&self.stream.root).finish()
            }
        }
        impl Iterator for ReadDir {
            type Item = io::Result<DirEntry>;
            fn next(&mut self) -> Option<io::Result<DirEntry>> {
                while !self.done {
                    // A null pointer means an error only if `errno` was set by the call.
                    let entry = unsafe {
                        *__errno() = 0;
                        readdir(self.stream.dir)
                    };
                    if entry.is_null() {
                        self.done = true;
                        let error = Error::last_os_error();
                        return (error.raw_os_error() != Some(0)).then_some(Err(error));
                    }
                    let name = unsafe { CStr::from_ptr((&raw const (*entry).name).cast()) };
                    if name != c"." && name != c".." {
                        let kind = unsafe { (*entry).kind };
                        let (name, stream) = (name.to_owned(), self.stream.clone());
                        return Some(Ok(DirEntry { stream, kind, name }));
                    }
                }
                None
            }
        }

        pub struct DirEntry {
            stream: Arc<Stream>,
            kind: u8,
            name: CString,
        }
        impl DirEntry {
            pub fn path(&self) -> PathBuf { self.stream.root.join(self.file_name()) }
            pub fn file_name(&self) -> OsString { OsStr::from_bytes(self.name.to_bytes()).to_os_string() }
            pub fn metadata(&self) -> io::Result<Metadata> { symlink_metadata(self.path()) }
            pub fn file_type(&self) -> io::Result<super::FileType> {
                if self.kind == DT_UNKNOWN {
                    return self.metadata().map(|m| m.file_type());
                }
                // `DTTOIF`: the entry kinds are the type bits of a file mode.
                Ok(super::FileType(FileType(u32::from(self.kind) << 12)))
            }
        }
        pub fn read_dir<P: AsRef<Path>>(path: P) -> io::Result<ReadDir> {
            let root = path.as_ref().to_path_buf();
            let dir = unsafe { opendir(c_path(&path)?.as_ptr()) };
            if dir.is_null() {
                return Err(Error::last_os_error());
            }
            Ok(ReadDir { stream: Arc::new(Stream { dir, root }), done: false })
        }

        #[derive(Debug)]
        pub struct DirBuilder(());
        impl DirBuilder {
            pub fn new() -> DirBuilder { DirBuilder(()) }
            pub fn mkdir(&self, path: &Path) -> io::Result<()> {
                let path = c_path(path)?;
                __cvt(unsafe { mkdir(path.as_ptr(), 0o777) }).map(drop)
            }
        }

        pub fn metadata<P: AsRef<Path>>(path: P) -> io::Result<Metadata> {
            let path = c_path(&path)?;
            FileAttr::read(|buf| unsafe { c_stat(path.as_ptr(), buf) })
        }
        pub fn symlink_metadata<P: AsRef<Path>>(path: P) -> io::Result<Metadata> {
            let path = c_path(&path)?;
            FileAttr::read(|buf| unsafe { c_lstat(path.as_ptr(), buf) })
        }
        pub fn remove_file<P: AsRef<Path>>(path: P) -> io::Result<()> {
            let path = c_path(&path)?;
            __cvt(unsafe { unlink(path.as_ptr()) }).map(drop)
        }
        pub fn remove_dir<P: AsRef<Path>>(path: P) -> io::Result<()> {
            let path = c_path(&path)?;
            __cvt(unsafe { rmdir(path.as_ptr()) }).map(drop)
        }
        pub fn rename<P: AsRef<Path>, Q: AsRef<Path>>(from: P, to: Q) -> io::Result<()> {
            let (from, to) = (c_path(&from)?, c_path(&to)?);
            __cvt(unsafe { c_rename(from.as_ptr(), to.as_ptr()) }).map(drop)
        }
        pub fn hard_link<P: AsRef<Path>, Q: AsRef<Path>>(_: P, _: Q) -> io::Result<()> {
            unsupported()
        }
        pub fn soft_link(_: &Path, _: &Path) -> io::Result<()> { unsupported() }
        pub fn read_link<P: AsRef<Path>>(_: P) -> io::Result<PathBuf> { unsupported() }
        pub fn canonicalize<P: AsRef<Path>>(_: P) -> io::Result<PathBuf> { unsupported() }
        pub fn set_permissions<P: AsRef<Path>>(_: P, _: Permissions) -> io::Result<()> {
            unsupported()
        }
        pub fn set_times<P: AsRef<Path>>(_: P, _: super::FileTimes) -> io::Result<()> { unsupported() }
        pub fn set_times_nofollow<P: AsRef<Path>>(_: P, _: super::FileTimes) -> io::Result<()> {
            unsupported()
        }
        pub fn remove_dir_all<P: AsRef<Path>>(path: P) -> io::Result<()> {
            let path = path.as_ref();
            if !symlink_metadata(path)?.is_dir() {
                return remove_file(path);
            }
            for entry in read_dir(path)? {
                let entry = entry?;
                allow_missing(match entry.file_type()?.is_dir() {
                    true => remove_dir_all(entry.path()),
                    false => remove_file(entry.path()),
                })?;
            }
            allow_missing(remove_dir(path))
        }
        pub fn copy<P: AsRef<Path>, Q: AsRef<Path>>(from: P, to: Q) -> io::Result<u64> {
            let (mut reader, _) = open_source(from.as_ref())?;
            io::copy(&mut reader, &mut File::create(to)?)
        }
    }

    #[cfg(windows)]
    #[allow(non_snake_case, non_camel_case_types, clippy::upper_case_acronyms)]
    mod sys {
        use super::*;
        use crate::ffi::{c_void, OsStr};
        use crate::io::__win_cvt;
        use crate::os::windows::ffi::{OsStrExt, OsStringExt};
        use crate::os::windows::fs::{FileExt, FileTimesExt, FileTypeExt, MetadataExt, OpenOptionsExt};
        use crate::os::windows::io::{
            AsHandle, AsRawHandle, BorrowedHandle, FromRawHandle, IntoRawHandle, OwnedHandle, RawHandle,
        };
        use crate::ptr;

        const GENERIC_READ: u32 = 0x8000_0000;
        const GENERIC_WRITE: u32 = 0x4000_0000;
        /// `FILE_GENERIC_WRITE` without `FILE_WRITE_DATA`: every write goes to the end.
        const APPEND_ONLY: u32 = 0x0012_0114;
        const FILE_SHARE_ALL: u32 = 7;
        const CREATE_NEW: u32 = 1;
        const OPEN_EXISTING: u32 = 3;
        const OPEN_ALWAYS: u32 = 4;
        const TRUNCATE_EXISTING: u32 = 5;
        const FILE_ATTRIBUTE_READONLY: u32 = 0x1;
        const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        const FILE_WRITE_ATTRIBUTES: u32 = 0x100;
        const IO_REPARSE_TAG_SYMLINK: u32 = 0xA000_000C;
        const IO_REPARSE_TAG_MOUNT_POINT: u32 = 0xA000_0003;
        /// Set in the tags of links and mount points, which name another entry.
        const NAME_SURROGATE: u32 = 0x2000_0000;
        const ERROR_FILE_NOT_FOUND: i32 = 2;
        const ERROR_NO_MORE_FILES: i32 = 18;
        const ERROR_LOCK_VIOLATION: i32 = 33;
        const ERROR_HANDLE_EOF: i32 = 38;
        const ERROR_BROKEN_PIPE: i32 = 109;
        const ERROR_ALREADY_EXISTS: u32 = 183;
        const ERROR_IO_PENDING: i32 = 997;

        #[derive(Copy, Clone, Default)]
        #[repr(C)]
        struct FILETIME {
            low: u32,
            high: u32,
        }
        #[repr(C)]
        struct OVERLAPPED {
            Internal: usize,
            InternalHigh: usize,
            Offset: u32,
            OffsetHigh: u32,
            hEvent: RawHandle,
        }
        impl OVERLAPPED {
            fn at(offset: u64) -> OVERLAPPED {
                OVERLAPPED {
                    Internal: 0,
                    InternalHigh: 0,
                    Offset: offset as u32,
                    OffsetHigh: (offset >> 32) as u32,
                    hEvent: ptr::null_mut(),
                }
            }
        }
        #[repr(C)]
        struct BY_HANDLE_FILE_INFORMATION {
            dwFileAttributes: u32,
            ftCreationTime: FILETIME,
            ftLastAccessTime: FILETIME,
            ftLastWriteTime: FILETIME,
            dwVolumeSerialNumber: u32,
            nFileSizeHigh: u32,
            nFileSizeLow: u32,
            nNumberOfLinks: u32,
            nFileIndexHigh: u32,
            nFileIndexLow: u32,
        }
        #[derive(Clone)]
        #[repr(C)]
        struct WIN32_FIND_DATAW {
            dwFileAttributes: u32,
            ftCreationTime: FILETIME,
            ftLastAccessTime: FILETIME,
            ftLastWriteTime: FILETIME,
            nFileSizeHigh: u32,
            nFileSizeLow: u32,
            dwReserved0: u32,
            dwReserved1: u32,
            cFileName: [u16; 260],
            cAlternateFileName: [u16; 14],
        }

        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn CreateFileW(
                name: *const u16, access: u32, share: u32, security: *const c_void, creation: u32,
                flags: u32, template: RawHandle,
            ) -> RawHandle;
            fn ReadFile(
                file: RawHandle, buf: *mut u8, count: u32, read: *mut u32, at: *mut OVERLAPPED,
            ) -> i32;
            fn WriteFile(
                file: RawHandle, buf: *const u8, count: u32, written: *mut u32, at: *mut OVERLAPPED,
            ) -> i32;
            fn GetOverlappedResult(
                file: RawHandle, at: *const OVERLAPPED, count: *mut u32, wait: i32,
            ) -> i32;
            fn FlushFileBuffers(file: RawHandle) -> i32;
            fn SetFilePointerEx(file: RawHandle, distance: i64, new: *mut i64, method: u32) -> i32;
            fn SetFileInformationByHandle(
                file: RawHandle, class: i32, info: *const c_void, size: u32,
            ) -> i32;
            fn GetFileInformationByHandle(
                file: RawHandle, info: *mut BY_HANDLE_FILE_INFORMATION,
            ) -> i32;
            fn GetFileInformationByHandleEx(
                file: RawHandle, class: i32, info: *mut c_void, size: u32,
            ) -> i32;
            fn GetFinalPathNameByHandleW(file: RawHandle, buf: *mut u16, size: u32, flags: u32) -> u32;
            fn GetFullPathNameW(
                name: *const u16, size: u32, buf: *mut u16, part: *mut *mut u16,
            ) -> u32;
            fn SetFileTime(
                file: RawHandle, created: *const FILETIME, accessed: *const FILETIME,
                modified: *const FILETIME,
            ) -> i32;
            fn SetFileAttributesW(name: *const u16, attributes: u32) -> i32;
            fn LockFileEx(
                file: RawHandle, flags: u32, reserved: u32, low: u32, high: u32, at: *mut OVERLAPPED,
            ) -> i32;
            fn UnlockFile(file: RawHandle, low: u32, high: u32, count_low: u32, count_high: u32) -> i32;
            fn CreateDirectoryW(name: *const u16, security: *const c_void) -> i32;
            fn RemoveDirectoryW(name: *const u16) -> i32;
            fn DeleteFileW(name: *const u16) -> i32;
            fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32;
            fn CreateHardLinkW(name: *const u16, existing: *const u16, security: *const c_void) -> i32;
            fn CreateSymbolicLinkW(name: *const u16, target: *const u16, flags: u32) -> u8;
            fn CopyFileExW(
                from: *const u16, to: *const u16, progress: *const c_void, data: *mut c_void,
                cancel: *mut i32, flags: u32,
            ) -> i32;
            fn DeviceIoControl(
                device: RawHandle, code: u32, input: *const c_void, input_size: u32,
                output: *mut c_void, output_size: u32, returned: *mut u32, at: *mut OVERLAPPED,
            ) -> i32;
            fn FindFirstFileW(name: *const u16, data: *mut WIN32_FIND_DATAW) -> RawHandle;
            fn FindNextFileW(find: RawHandle, data: *mut WIN32_FIND_DATAW) -> i32;
            fn FindClose(find: RawHandle) -> i32;
            fn GetLastError() -> u32;
        }

        fn is_valid(handle: RawHandle) -> bool { handle as isize != -1 }
        fn join(high: u32, low: u32) -> u64 { (high as u64) << 32 | low as u64 }

        /// Calls a function that fills a buffer with a string and returns its length, or the
        /// needed size if the buffer is too small.
        fn fill_wide(mut call: impl FnMut(*mut u16, u32) -> u32) -> io::Result<Vec<u16>> {
            let mut buf = vec![0u16; 512];
            loop {
                let n = call(buf.as_mut_ptr(), buf.len() as u32) as usize;
                if n == 0 {
                    return Err(Error::last_os_error());
                }
                if n < buf.len() {
                    buf.truncate(n);
                    return Ok(buf);
                }
                buf.resize(n + 1, 0);
            }
        }
        pub fn full_path(path: &Path) -> io::Result<PathBuf> {
            let path = wide(path.as_os_str())?;
            fill_wide(|buf, size| unsafe { GetFullPathNameW(path.as_ptr(), size, buf, ptr::null_mut()) })
                .map(|full| PathBuf::from(OsString::from_wide(&full)))
        }
        fn wide(s: &OsStr) -> io::Result<Vec<u16>> {
            let mut units: Vec<u16> = s.encode_wide().collect();
            if units.contains(&0) {
                let message = "strings passed to WinAPI cannot contain NULs";
                return Err(Error::__const(ErrorKind::InvalidInput, message));
            }
            units.push(0);
            Ok(units)
        }
        /// The path as a wide C string. Paths too long for the traditional limit get the
        /// `\\?\` form, which has no limit.
        pub fn w_path<P: AsRef<Path> + ?Sized>(path: &P) -> io::Result<Vec<u16>> {
            const TRADITIONAL_MAX: usize = 248;
            let path = path.as_ref();
            let units = wide(path.as_os_str())?;
            let starts_with = |units: &[u16], s: &str| {
                units.len() >= s.len() && s.encode_utf16().zip(units).all(|(a, b)| a == *b)
            };
            if units.len() <= TRADITIONAL_MAX || starts_with(&units, r"\\?\") || starts_with(&units, r"\??\") {
                return Ok(units);
            }
            let full = wide(full_path(path)?.as_os_str())?;
            let (prefix, rest) = if starts_with(&full, r"\\?\") || starts_with(&full, r"\\.\") {
                ("", &full[..])
            } else if starts_with(&full, r"\\") {
                (r"\\?\UNC\", &full[2..])
            } else {
                (r"\\?\", &full[..])
            };
            let mut long: Vec<u16> = prefix.encode_utf16().collect();
            long.extend_from_slice(rest);
            Ok(long)
        }

        /// 100-nanosecond intervals between 1601-01-01 and the Unix epoch.
        const EPOCH_INTERVALS: u64 = 116_444_736_000_000_000;
        fn time(t: FILETIME) -> SystemTime {
            let intervals = join(t.high, t.low);
            let since = |n: u64| Duration::new(n / 10_000_000, (n % 10_000_000) as u32 * 100);
            if intervals >= EPOCH_INTERVALS {
                UNIX_EPOCH + since(intervals - EPOCH_INTERVALS)
            } else {
                UNIX_EPOCH - since(EPOCH_INTERVALS - intervals)
            }
        }
        fn to_filetime(time: SystemTime) -> io::Result<FILETIME> {
            let count = |d: Duration| u64::try_from(d.as_nanos() / 100).ok();
            let intervals = match time.duration_since(UNIX_EPOCH) {
                Ok(d) => count(d).and_then(|n| EPOCH_INTERVALS.checked_add(n)),
                Err(e) => count(e.duration()).and_then(|n| EPOCH_INTERVALS.checked_sub(n)),
            };
            match intervals {
                // Zero and the maximum have special meanings for `SetFileTime`.
                Some(n) if n != 0 && n < i64::MAX as u64 => Ok(FILETIME { low: n as u32, high: (n >> 32) as u32 }),
                _ => Err(Error::__const(ErrorKind::InvalidInput, "time out of range for a file")),
            }
        }

        /// An open file handle.
        pub struct File(OwnedHandle);
        impl File {
            fn handle(&self) -> RawHandle { self.0.as_raw_handle() }
            pub fn sync_all(&self) -> io::Result<()> {
                __win_cvt(unsafe { FlushFileBuffers(self.handle()) })
            }
            pub fn sync_data(&self) -> io::Result<()> { self.sync_all() }
            pub fn set_len(&self, size: u64) -> io::Result<()> {
                const FILE_END_OF_FILE_INFO: i32 = 6;
                let end = i64::try_from(size).map_err(|e| Error::new(ErrorKind::InvalidInput, e))?;
                self.set_info(FILE_END_OF_FILE_INFO, &end)
            }
            fn set_info<T>(&self, class: i32, info: &T) -> io::Result<()> {
                let info: *const T = info;
                __win_cvt(unsafe {
                    SetFileInformationByHandle(self.handle(), class, info.cast(), size_of::<T>() as u32)
                })
            }
            fn info<T>(&self, class: i32, info: &mut T) -> io::Result<()> {
                let info: *mut T = info;
                __win_cvt(unsafe {
                    GetFileInformationByHandleEx(self.handle(), class, info.cast(), size_of::<T>() as u32)
                })
            }
            pub fn metadata(&self) -> io::Result<Metadata> {
                const FILE_ATTRIBUTE_TAG_INFO: i32 = 9;
                let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { crate::mem::zeroed() };
                __win_cvt(unsafe { GetFileInformationByHandle(self.handle(), &mut info) })?;
                let mut tag = [0u32; 2];
                if info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                    self.info(FILE_ATTRIBUTE_TAG_INFO, &mut tag)?;
                }
                Ok(Metadata(FileAttr {
                    attributes: info.dwFileAttributes,
                    created: info.ftCreationTime,
                    accessed: info.ftLastAccessTime,
                    modified: info.ftLastWriteTime,
                    size: join(info.nFileSizeHigh, info.nFileSizeLow),
                    reparse_tag: tag[1],
                    volume: Some(info.dwVolumeSerialNumber),
                    links: Some(info.nNumberOfLinks),
                    index: Some(join(info.nFileIndexHigh, info.nFileIndexLow)),
                }))
            }
            pub fn try_clone(&self) -> io::Result<File> { self.0.try_clone().map(File) }
            pub fn set_permissions(&self, perm: Permissions) -> io::Result<()> {
                const FILE_BASIC_INFO: i32 = 0;
                // Zero times stay unchanged.
                #[repr(C)]
                struct Basic {
                    times: [i64; 4],
                    attributes: u32,
                }
                self.set_info(FILE_BASIC_INFO, &Basic { times: [0; 4], attributes: perm.0.attrs })
            }
            pub fn set_times(&self, times: super::FileTimes) -> io::Result<()> {
                let convert = |t: Option<SystemTime>| t.map(to_filetime).transpose();
                let (created, accessed, modified) =
                    (convert(times.0.created)?, convert(times.0.accessed)?, convert(times.0.modified)?);
                let pointer = |t: &Option<FILETIME>| t.as_ref().map_or(ptr::null(), |t| t as *const FILETIME);
                __win_cvt(unsafe {
                    SetFileTime(self.handle(), pointer(&created), pointer(&accessed), pointer(&modified))
                })
            }

            pub fn lock(&self) -> io::Result<()> { self.lock_file(LOCK_EXCLUSIVE) }
            pub fn lock_shared(&self) -> io::Result<()> { self.lock_file(0) }
            pub fn unlock(&self) -> io::Result<()> {
                __win_cvt(unsafe { UnlockFile(self.handle(), 0, 0, u32::MAX, u32::MAX) })
            }
            pub fn try_lock(&self) -> Result<(), TryLockError> { self.try_lock_file(LOCK_EXCLUSIVE) }
            pub fn try_lock_shared(&self) -> Result<(), TryLockError> { self.try_lock_file(0) }
            fn lock_file(&self, flags: u32) -> io::Result<()> {
                let mut at = OVERLAPPED::at(0);
                let locked =
                    __win_cvt(unsafe { LockFileEx(self.handle(), flags, 0, u32::MAX, u32::MAX, &mut at) });
                self.finish(locked, &at, &mut 0)
            }
            /// Waits for the operation at `at`, which only starts if the handle was opened for
            /// overlapped ones.
            fn finish(&self, started: io::Result<()>, at: *const OVERLAPPED, count: &mut u32) -> io::Result<()> {
                const STATUS_PENDING: usize = 0x103;
                let is_pending = |e: &io::Error| e.raw_os_error() == Some(ERROR_IO_PENDING);
                if at.is_null() || !started.as_ref().is_err_and(is_pending) {
                    return started;
                }
                // The end of any operation on the handle ends the wait, and counts as success.
                while unsafe { ptr::read_volatile(&raw const (*at).Internal) } == STATUS_PENDING {
                    unsafe { GetOverlappedResult(self.handle(), at, count, 1) };
                    crate::thread::yield_now();
                }
                __win_cvt(unsafe { GetOverlappedResult(self.handle(), at, count, 0) })
            }
            fn try_lock_file(&self, flags: u32) -> Result<(), TryLockError> {
                self.lock_file(flags | LOCK_FAIL_IMMEDIATELY).map_err(|e| match e.raw_os_error() {
                    Some(ERROR_LOCK_VIOLATION | ERROR_IO_PENDING) => TryLockError::WouldBlock,
                    _ => TryLockError::Error(e),
                })
            }

            /// Reads at the current position, or at the one given.
            fn read_from(&self, buf: &mut [u8], at: Option<u64>) -> io::Result<usize> {
                let count = buf.len().min(u32::MAX as usize) as u32;
                let mut at = at.map(OVERLAPPED::at);
                let at = at.as_mut().map_or(ptr::null_mut(), |at| at as *mut OVERLAPPED);
                let mut read = 0;
                let started =
                    __win_cvt(unsafe { ReadFile(self.handle(), buf.as_mut_ptr(), count, &mut read, at) });
                match self.finish(started, at, &mut read) {
                    Ok(()) => Ok(read as usize),
                    // The end of a pipe or, with an offset, of the file.
                    Err(e) if matches!(e.raw_os_error(), Some(ERROR_BROKEN_PIPE | ERROR_HANDLE_EOF)) => Ok(0),
                    Err(e) => Err(e),
                }
            }
            fn write_to(&self, buf: &[u8], at: Option<u64>) -> io::Result<usize> {
                let count = buf.len().min(u32::MAX as usize) as u32;
                let mut at = at.map(OVERLAPPED::at);
                let at = at.as_mut().map_or(ptr::null_mut(), |at| at as *mut OVERLAPPED);
                let mut written = 0;
                let started =
                    __win_cvt(unsafe { WriteFile(self.handle(), buf.as_ptr(), count, &mut written, at) });
                self.finish(started, at, &mut written)?;
                Ok(written as usize)
            }
            pub(super) fn __read(&self, buf: &mut [u8]) -> io::Result<usize> { self.read_from(buf, None) }
            pub(super) fn __write(&self, buf: &[u8]) -> io::Result<usize> { self.write_to(buf, None) }
            pub(super) fn __read_vectored(&self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
                self.__read(bufs.iter_mut().find(|b| !b.is_empty()).map_or(&mut [][..], |b| &mut **b))
            }
            pub(super) fn __write_vectored(&self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
                self.__write(bufs.iter().find(|b| !b.is_empty()).map_or(&[][..], |b| &**b))
            }
            pub(super) fn __seek(&self, pos: SeekFrom) -> io::Result<u64> {
                let (method, offset) = match pos {
                    SeekFrom::Start(offset) => (0, offset as i64),
                    SeekFrom::Current(offset) => (1, offset),
                    SeekFrom::End(offset) => (2, offset),
                };
                let mut new = 0;
                __win_cvt(unsafe { SetFilePointerEx(self.handle(), offset, &mut new, method) })?;
                Ok(new as u64)
            }
        }
        const LOCK_FAIL_IMMEDIATELY: u32 = 1;
        const LOCK_EXCLUSIVE: u32 = 2;
        impl FileExt for File {
            fn seek_read(&self, buf: &mut [u8], offset: u64) -> io::Result<usize> {
                self.read_from(buf, Some(offset))
            }
            fn seek_write(&self, buf: &[u8], offset: u64) -> io::Result<usize> {
                self.write_to(buf, Some(offset))
            }
        }
        impl fmt::Debug for File {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let mut d = f.debug_struct("File");
                d.field("handle", &self.handle());
                if let Ok(path) = final_path(self) {
                    d.field("path", &path);
                }
                d.finish()
            }
        }
        impl AsHandle for File {
            fn as_handle(&self) -> BorrowedHandle<'_> { self.0.as_handle() }
        }
        impl AsRawHandle for File {
            fn as_raw_handle(&self) -> RawHandle { self.handle() }
        }
        impl IntoRawHandle for File {
            fn into_raw_handle(self) -> RawHandle { self.0.into_raw_handle() }
        }
        impl FromRawHandle for File {
            unsafe fn from_raw_handle(handle: RawHandle) -> File {
                File(unsafe { OwnedHandle::from_raw_handle(handle) })
            }
        }
        impl From<OwnedHandle> for File {
            fn from(handle: OwnedHandle) -> File { File(handle) }
        }
        impl From<File> for OwnedHandle {
            fn from(file: File) -> OwnedHandle { file.0 }
        }

        #[derive(Clone, Debug)]
        pub struct OpenOptions {
            pub(crate) read: bool,
            pub(crate) write: bool,
            pub(crate) append: bool,
            pub(crate) truncate: bool,
            pub(crate) create: bool,
            pub(crate) create_new: bool,
            custom_flags: u32,
            access_mode: Option<u32>,
            attributes: u32,
            share_mode: u32,
            security_qos_flags: u32,
        }
        impl OpenOptions {
            pub fn new() -> OpenOptions {
                OpenOptions {
                    read: false,
                    write: false,
                    append: false,
                    truncate: false,
                    create: false,
                    create_new: false,
                    custom_flags: 0,
                    access_mode: None,
                    attributes: 0,
                    share_mode: FILE_SHARE_ALL,
                    security_qos_flags: 0,
                }
            }
        }
        impl OpenOptionsExt for super::OpenOptions {
            fn access_mode(&mut self, access: u32) -> &mut super::OpenOptions {
                self.0.access_mode = Some(access);
                self
            }
            fn share_mode(&mut self, share: u32) -> &mut super::OpenOptions {
                self.0.share_mode = share;
                self
            }
            fn custom_flags(&mut self, flags: u32) -> &mut super::OpenOptions {
                self.0.custom_flags = flags;
                self
            }
            fn attributes(&mut self, attributes: u32) -> &mut super::OpenOptions {
                self.0.attributes = attributes;
                self
            }
            fn security_qos_flags(&mut self, flags: u32) -> &mut super::OpenOptions {
                const SECURITY_SQOS_PRESENT: u32 = 0x0010_0000;
                self.0.security_qos_flags = flags | SECURITY_SQOS_PRESENT;
                self
            }
        }
        pub fn open(path: &Path, options: &super::OpenOptions) -> io::Result<File> {
            let o = &options.0;
            if o.access_mode.is_none() {
                options.check()?;
            }
            let path = w_path(path)?;
            let read = if o.read { GENERIC_READ } else { 0 };
            let write = match (o.append, o.write) {
                (true, _) => APPEND_ONLY,
                (false, true) => GENERIC_WRITE,
                (false, false) => 0,
            };
            // `CREATE_ALWAYS` fails for hidden files, so an existing file is truncated below.
            let creation = match (o.create_new, o.create, o.truncate) {
                (true, _, _) => CREATE_NEW,
                (false, true, _) => OPEN_ALWAYS,
                (false, false, true) => TRUNCATE_EXISTING,
                (false, false, false) => OPEN_EXISTING,
            };
            let new = if o.create_new { FILE_FLAG_OPEN_REPARSE_POINT } else { 0 };
            let flags = o.custom_flags | o.attributes | o.security_qos_flags | new;
            let handle = unsafe {
                CreateFileW(
                    path.as_ptr(),
                    o.access_mode.unwrap_or(read | write),
                    o.share_mode,
                    ptr::null(),
                    creation,
                    flags,
                    ptr::null_mut(),
                )
            };
            if !is_valid(handle) {
                return Err(Error::last_os_error());
            }
            let existed = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
            let file = unsafe { File::from_raw_handle(handle) };
            if o.create && o.truncate && !o.create_new && existed {
                file.set_len(0)?;
            }
            Ok(file)
        }
        /// Opens a file or directory for the query or change of its attributes.
        fn open_entry(path: &Path, access: u32, follow: bool) -> io::Result<File> {
            let reparse = if follow { 0 } else { FILE_FLAG_OPEN_REPARSE_POINT };
            let mut options = super::OpenOptions::new();
            options.access_mode(access).custom_flags(FILE_FLAG_BACKUP_SEMANTICS | reparse).open(path)
        }

        #[derive(Clone, PartialEq, Eq, Debug)]
        pub struct FilePermissions {
            attrs: u32,
        }
        impl FilePermissions {
            pub fn readonly(&self) -> bool { self.attrs & FILE_ATTRIBUTE_READONLY != 0 }
            pub fn set_readonly(&mut self, readonly: bool) {
                if readonly {
                    self.attrs |= FILE_ATTRIBUTE_READONLY;
                } else {
                    self.attrs &= !FILE_ATTRIBUTE_READONLY;
                }
            }
        }

        #[derive(Copy, Clone, PartialEq, Eq, Hash)]
        pub struct FileType {
            is_directory: bool,
            is_symlink: bool,
        }
        impl FileType {
            fn new(attributes: u32, reparse_tag: u32) -> FileType {
                let reparse = attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0;
                FileType {
                    is_directory: attributes & FILE_ATTRIBUTE_DIRECTORY != 0,
                    is_symlink: reparse && reparse_tag & NAME_SURROGATE != 0,
                }
            }
            pub fn is_dir(&self) -> bool { !self.is_symlink && self.is_directory }
            pub fn is_file(&self) -> bool { !self.is_symlink && !self.is_directory }
            pub fn is_symlink(&self) -> bool { self.is_symlink }
        }
        impl FileTypeExt for super::FileType {
            fn is_symlink_dir(&self) -> bool { self.0.is_symlink && self.0.is_directory }
            fn is_symlink_file(&self) -> bool { self.0.is_symlink && !self.0.is_directory }
        }

        #[derive(Copy, Clone, Debug, Default)]
        pub struct FileTimes {
            pub(crate) accessed: Option<SystemTime>,
            pub(crate) modified: Option<SystemTime>,
            created: Option<SystemTime>,
        }
        impl FileTimesExt for super::FileTimes {
            fn set_created(mut self, t: SystemTime) -> super::FileTimes {
                self.0.created = Some(t);
                self
            }
        }

        #[derive(Clone)]
        pub struct FileAttr {
            attributes: u32,
            created: FILETIME,
            accessed: FILETIME,
            modified: FILETIME,
            size: u64,
            reparse_tag: u32,
            volume: Option<u32>,
            links: Option<u32>,
            index: Option<u64>,
        }
        impl FileAttr {
            fn found(data: &WIN32_FIND_DATAW) -> FileAttr {
                FileAttr {
                    attributes: data.dwFileAttributes,
                    created: data.ftCreationTime,
                    accessed: data.ftLastAccessTime,
                    modified: data.ftLastWriteTime,
                    size: join(data.nFileSizeHigh, data.nFileSizeLow),
                    reparse_tag: data.dwReserved0,
                    volume: None,
                    links: None,
                    index: None,
                }
            }
            pub fn file_type(&self) -> FileType { FileType::new(self.attributes, self.reparse_tag) }
            pub fn size(&self) -> u64 { self.size }
            pub fn permissions(&self) -> FilePermissions { FilePermissions { attrs: self.attributes } }
            pub fn modified(&self) -> SystemTime { time(self.modified) }
            pub fn accessed(&self) -> SystemTime { time(self.accessed) }
            pub fn created(&self) -> io::Result<SystemTime> { Ok(time(self.created)) }
        }
        impl MetadataExt for Metadata {
            fn file_attributes(&self) -> u32 { self.0.attributes }
            fn creation_time(&self) -> u64 { join(self.0.created.high, self.0.created.low) }
            fn last_access_time(&self) -> u64 { join(self.0.accessed.high, self.0.accessed.low) }
            fn last_write_time(&self) -> u64 { join(self.0.modified.high, self.0.modified.low) }
            fn file_size(&self) -> u64 { self.0.size }
            fn volume_serial_number(&self) -> Option<u32> { self.0.volume }
            fn number_of_links(&self) -> Option<u32> { self.0.links }
            fn file_index(&self) -> Option<u64> { self.0.index }
        }

        /// A running directory search.
        struct Search(RawHandle);
        unsafe impl Send for Search {}
        unsafe impl Sync for Search {}
        impl Drop for Search {
            fn drop(&mut self) { unsafe { FindClose(self.0) }; }
        }
        pub struct ReadDir {
            search: Option<Search>,
            root: Arc<PathBuf>,
            /// The entry that opening the search has already found.
            first: Option<WIN32_FIND_DATAW>,
        }
        impl fmt::Debug for ReadDir {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_tuple("ReadDir").field(&*self.root).finish()
            }
        }
        impl Iterator for ReadDir {
            type Item = io::Result<DirEntry>;
            fn next(&mut self) -> Option<io::Result<DirEntry>> {
                loop {
                    let search = self.search.as_ref()?;
                    let data = match self.first.take() {
                        Some(data) => data,
                        None => {
                            let mut data = unsafe { crate::mem::zeroed() };
                            match __win_cvt(unsafe { FindNextFileW(search.0, &mut data) }) {
                                Ok(()) => data,
                                Err(e) => {
                                    self.search = None;
                                    return (e.raw_os_error() != Some(ERROR_NO_MORE_FILES)).then_some(Err(e));
                                }
                            }
                        }
                    };
                    if !matches!(data.cFileName, [0x2e, 0, ..] | [0x2e, 0x2e, 0, ..]) {
                        return Some(Ok(DirEntry { root: self.root.clone(), data }));
                    }
                }
            }
        }
        pub fn read_dir<P: AsRef<Path>>(path: P) -> io::Result<ReadDir> {
            // An empty path would list the root of the current drive.
            let root = path.as_ref().to_path_buf();
            if root.as_os_str().is_empty() {
                return Err(Error::from_raw_os_error(3));
            }
            let pattern = w_path(&root.join("*"))?;
            let mut data = unsafe { crate::mem::zeroed() };
            let handle = unsafe { FindFirstFileW(pattern.as_ptr(), &mut data) };
            let (search, first) = if is_valid(handle) {
                (Some(Search(handle)), Some(data))
            } else {
                let error = Error::last_os_error();
                // The root of an empty volume has no entries at all.
                if error.raw_os_error() != Some(ERROR_FILE_NOT_FOUND) {
                    return Err(error);
                }
                (None, None)
            };
            Ok(ReadDir { search, root: Arc::new(root), first })
        }

        pub struct DirEntry {
            root: Arc<PathBuf>,
            data: WIN32_FIND_DATAW,
        }
        impl DirEntry {
            pub fn path(&self) -> PathBuf { self.root.join(self.file_name()) }
            pub fn file_name(&self) -> OsString {
                let name = &self.data.cFileName;
                OsString::from_wide(&name[..name.iter().position(|&u| u == 0).unwrap_or(name.len())])
            }
            pub fn metadata(&self) -> io::Result<Metadata> { Ok(Metadata(FileAttr::found(&self.data))) }
            pub fn file_type(&self) -> io::Result<super::FileType> {
                Ok(super::FileType(FileType::new(self.data.dwFileAttributes, self.data.dwReserved0)))
            }
        }

        #[derive(Debug)]
        pub struct DirBuilder;
        impl DirBuilder {
            pub fn new() -> DirBuilder { DirBuilder }
            pub fn mkdir(&self, path: &Path) -> io::Result<()> {
                let path = w_path(path)?;
                __win_cvt(unsafe { CreateDirectoryW(path.as_ptr(), ptr::null()) })
            }
        }

        const ERROR_ACCESS_DENIED: i32 = 5;
        const ERROR_SHARING_VIOLATION: i32 = 32;
        /// A socket, or something else that only some functions can open.
        const ERROR_CANT_ACCESS_FILE: i32 = 1920;
        /// Whether there is a file, which can be one that the system does not open.
        pub fn find(path: &Path) -> io::Result<()> {
            match open_entry(path, 0, true) {
                Ok(_) => Ok(()),
                Err(e) => match e.raw_os_error() {
                    Some(ERROR_SHARING_VIOLATION | ERROR_CANT_ACCESS_FILE) => Ok(()),
                    _ => Err(e),
                },
            }
        }
        pub fn metadata<P: AsRef<Path>>(path: P) -> io::Result<Metadata> {
            find_metadata(path.as_ref(), true)
        }
        pub fn symlink_metadata<P: AsRef<Path>>(path: P) -> io::Result<Metadata> {
            find_metadata(path.as_ref(), false)
        }
        /// Of a file that the system does not open, its entry in the directory has the attributes.
        fn find_metadata(path: &Path, follow: bool) -> io::Result<Metadata> {
            let refused = match open_entry(path, 0, follow) {
                Ok(file) => return file.metadata(),
                Err(e) => e,
            };
            let found = match refused.raw_os_error() {
                Some(ERROR_ACCESS_DENIED | ERROR_SHARING_VIOLATION) => listed(path),
                Some(ERROR_CANT_ACCESS_FILE) if follow => find_metadata(path, false),
                _ => return Err(refused),
            };
            match found {
                // It says nothing about the target of a link.
                Ok(m) if !(follow && m.file_type().is_symlink()) => Ok(m),
                _ => Err(refused),
            }
        }
        fn listed(path: &Path) -> io::Result<Metadata> {
            let path = w_path(path)?;
            let mut data = unsafe { crate::mem::zeroed() };
            let handle = unsafe { FindFirstFileW(path.as_ptr(), &mut data) };
            if !is_valid(handle) {
                return Err(Error::last_os_error());
            }
            drop(Search(handle));
            Ok(Metadata(FileAttr::found(&data)))
        }
        /// Also a file that must not be written, which the system refuses in the first way.
        pub fn remove_file<P: AsRef<Path>>(path: P) -> io::Result<()> {
            // FILE_DISPOSITION_FLAG_DELETE, _POSIX_SEMANTICS, and _IGNORE_READONLY_ATTRIBUTE.
            const FLAGS: u32 = 1 | 2 | 0x10;
            const FILE_DISPOSITION_INFO_EX: i32 = 21;
            let name = w_path(&path)?;
            let first = __win_cvt(unsafe { DeleteFileW(name.as_ptr()) });
            or_by_handle(first, path.as_ref(), 0, |file| {
                file.set_info(FILE_DISPOSITION_INFO_EX, &FLAGS)
            })
        }
        /// Where the system denies the access to `path`, tries `f` with a handle that allows the
        /// deletion. The first error counts if that fails, too. Without the flag
        /// `FILE_FLAG_BACKUP_SEMANTICS`, there is none of a directory.
        fn or_by_handle(
            first: io::Result<()>,
            path: &Path,
            flags: u32,
            f: impl FnOnce(&File) -> io::Result<()>,
        ) -> io::Result<()> {
            const DELETE: u32 = 0x1_0000;
            const ERROR_DIR_NOT_EMPTY: i32 = 145;
            let is = |e: &Error, code| e.raw_os_error() == Some(code);
            let Err(denied) = first else { return Ok(()) };
            if !is(&denied, ERROR_ACCESS_DENIED) {
                return Err(denied);
            }
            let mut options = super::OpenOptions::new();
            options.access_mode(DELETE).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | flags);
            match options.open(path).and_then(|file| f(&file)) {
                Err(e) if !is(&e, ERROR_DIR_NOT_EMPTY) => Err(denied),
                second => second,
            }
        }
        pub fn remove_dir<P: AsRef<Path>>(path: P) -> io::Result<()> {
            let path = w_path(&path)?;
            __win_cvt(unsafe { RemoveDirectoryW(path.as_ptr()) })
        }
        pub fn remove_dir_all<P: AsRef<Path>>(path: P) -> io::Result<()> {
            fn remove_tree(path: &Path) -> io::Result<()> {
                for entry in read_dir(path)? {
                    let entry = entry?;
                    let kind = entry.file_type()?;
                    allow_missing(if kind.is_dir() {
                        remove_tree(&entry.path())
                    } else if kind.is_symlink_dir() {
                        remove_dir(entry.path())
                    } else {
                        remove_file(entry.path())
                    })?;
                }
                allow_missing(remove_dir(path))
            }
            let kind = symlink_metadata(&path)?.file_type();
            if kind.is_symlink_dir() {
                remove_dir(path)
            } else if kind.is_dir() {
                remove_tree(path.as_ref())
            } else {
                const ERROR_DIRECTORY: i32 = 267;
                Err(Error::from_raw_os_error(ERROR_DIRECTORY))
            }
        }
        /// A file at `to` can be open. Its handles have to allow the deletion, as those of this
        /// library do, and keep the old file.
        pub fn rename<P: AsRef<Path>, Q: AsRef<Path>>(from: P, to: Q) -> io::Result<()> {
            const MOVEFILE_REPLACE_EXISTING: u32 = 1;
            // FILE_RENAME_FLAG_REPLACE_IF_EXISTS and FILE_RENAME_FLAG_POSIX_SEMANTICS.
            const FLAGS: u64 = 1 | 2;
            const FILE_RENAME_INFO_EX: i32 = 22;
            let (old, to) = (w_path(&from)?, w_path(&to)?);
            let flags = MOVEFILE_REPLACE_EXISTING;
            let first = __win_cvt(unsafe { MoveFileExW(old.as_ptr(), to.as_ptr(), flags) });
            or_by_handle(first, from.as_ref(), FILE_FLAG_BACKUP_SEMANTICS, |file| {
                // FILE_RENAME_INFO: the flags, the directory of a relative name, the size of the
                // name without its zero, and the name.
                const NAME: usize = 20;
                let size = size_of_val(&to[..]);
                let mut info = crate::vec![0u64; (NAME + size).div_ceil(8)];
                (info[0], info[2]) = (FLAGS, (size - 2) as u64);
                let info: *mut u8 = info.as_mut_ptr().cast();
                unsafe { ptr::copy_nonoverlapping(to.as_ptr().cast(), info.add(NAME), size) };
                __win_cvt(unsafe {
                    let size = (NAME + size) as u32;
                    SetFileInformationByHandle(file.handle(), FILE_RENAME_INFO_EX, info.cast(), size)
                })
            })
        }
        pub fn hard_link<P: AsRef<Path>, Q: AsRef<Path>>(original: P, link: Q) -> io::Result<()> {
            let (original, link) = (w_path(&original)?, w_path(&link)?);
            __win_cvt(unsafe { CreateHardLinkW(link.as_ptr(), original.as_ptr(), ptr::null()) })
        }
        pub fn soft_link(original: &Path, link: &Path) -> io::Result<()> { symlink(original, link, false) }
        pub fn symlink(original: &Path, link: &Path, directory: bool) -> io::Result<()> {
            const ALLOW_UNPRIVILEGED_CREATE: u32 = 2;
            let (original, link) = (wide(original.as_os_str())?, w_path(link)?);
            let flags = directory as u32 | ALLOW_UNPRIVILEGED_CREATE;
            __win_cvt(unsafe { CreateSymbolicLinkW(link.as_ptr(), original.as_ptr(), flags) } as i32)
        }
        pub fn set_permissions<P: AsRef<Path>>(path: P, perm: Permissions) -> io::Result<()> {
            let path = w_path(&path)?;
            __win_cvt(unsafe { SetFileAttributesW(path.as_ptr(), perm.0.attrs) })
        }
        pub fn set_times<P: AsRef<Path>>(path: P, times: super::FileTimes) -> io::Result<()> {
            open_entry(path.as_ref(), FILE_WRITE_ATTRIBUTES, true)?.set_times(times)
        }
        pub fn set_times_nofollow<P: AsRef<Path>>(path: P, times: super::FileTimes) -> io::Result<()> {
            open_entry(path.as_ref(), FILE_WRITE_ATTRIBUTES, false)?.set_times(times)
        }
        fn final_path(file: &File) -> io::Result<PathBuf> {
            fill_wide(|buf, size| unsafe { GetFinalPathNameByHandleW(file.handle(), buf, size, 0) })
                .map(|path| PathBuf::from(OsString::from_wide(&path)))
        }
        pub fn canonicalize<P: AsRef<Path>>(path: P) -> io::Result<PathBuf> {
            final_path(&open_entry(path.as_ref(), 0, true)?)
        }
        pub fn read_link<P: AsRef<Path>>(path: P) -> io::Result<PathBuf> {
            const FSCTL_GET_REPARSE_POINT: u32 = 0x0009_00a8;
            const MAXIMUM_REPARSE_DATA_BUFFER_SIZE: usize = 16 * 1024;
            let file = open_entry(path.as_ref(), 0, false)?;
            let mut buf = vec![0u16; MAXIMUM_REPARSE_DATA_BUFFER_SIZE / 2];
            let mut count = 0;
            __win_cvt(unsafe {
                DeviceIoControl(
                    file.handle(),
                    FSCTL_GET_REPARSE_POINT,
                    ptr::null(),
                    0,
                    buf.as_mut_ptr().cast(),
                    MAXIMUM_REPARSE_DATA_BUFFER_SIZE as u32,
                    &mut count,
                    ptr::null_mut(),
                )
            })?;
            // The header has the tag and the data length; then come the byte offset and length of
            // the target name. A symbolic link has a 32-bit flag word before the names.
            let (names, relative) = match buf[0] as u32 | (buf[1] as u32) << 16 {
                IO_REPARSE_TAG_SYMLINK => (10, buf[8] & 1 != 0),
                IO_REPARSE_TAG_MOUNT_POINT => (8, false),
                _ => {
                    let message = "Unsupported reparse point type";
                    return Err(Error::__const(ErrorKind::Uncategorized, message));
                }
            };
            let (start, length) = (names + buf[4] as usize / 2, buf[5] as usize / 2);
            let target = &mut buf[start..start + length];
            // Absolute targets are paths of the kernel, `\??\`, which Win32 writes as `\\?\`.
            if !relative && matches!(target, [0x5c, 0x3f, 0x3f, 0x5c, ..]) {
                target[1] = 0x5c;
                return ordinary_path(target);
            }
            Ok(PathBuf::from(OsString::from_wide(target)))
        }
        /// The path that begins with `\\?\` without that, if it means the same.
        fn ordinary_path(path: &[u16]) -> io::Result<PathBuf> {
            const MAX_PATH: usize = 260;
            const VERBATIM: usize = 4;
            let own = PathBuf::from(OsString::from_wide(path));
            let short = match &path[VERBATIM..] {
                [_, 0x3a, 0x5c, ..] => path[VERBATIM..].to_vec(),
                // `UNC\server` is `\\server`.
                [0x55, 0x4e, 0x43, 0x5c, rest @ ..] => [&[0x5c, 0x5c], rest].concat(),
                _ => return Ok(own),
            };
            let short = PathBuf::from(OsString::from_wide(&short));
            let is_same = path.len() < MAX_PATH && full_path(&short)?.as_os_str() == short.as_os_str();
            Ok(if is_same { short } else { own })
        }
        pub fn copy<P: AsRef<Path>, Q: AsRef<Path>>(from: P, to: Q) -> io::Result<u64> {
            let (from, to) = (w_path(&from)?, w_path(&to)?);
            __win_cvt(unsafe {
                CopyFileExW(from.as_ptr(), to.as_ptr(), ptr::null(), ptr::null_mut(), ptr::null_mut(), 0)
            })?;
            let target = OsString::from_wide(&to[..to.len() - 1]);
            Ok(metadata(target)?.len())
        }
    }
}

