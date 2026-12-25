/// The sockets of `os::unix::net`.
#[cfg(all(badc_next, unix))]
pub mod __unix_net {
    use crate::ffi::{OsStr, c_int};
    use crate::fmt;
    use crate::io::{self, Error, ErrorKind, IoSlice, IoSliceMut, Read, Write};
    use crate::iter::FusedIterator;
    use crate::net::{Shutdown, Socket, Storage, __c as c, __sockets, __streams, __timeouts};
    use crate::os::unix::ffi::OsStrExt;
    use crate::path::Path;
    use crate::time::Duration;

    /// The place of the path in an address, and the bytes that it can have.
    const PATH: usize = 2;
    const PATH_SIZE: usize = if cfg!(target_os = "macos") { 104 } else { 108 };

    #[derive(Clone)]
    pub struct SocketAddr {
        addr: Storage,
        len: u32,
    }

    enum Kind<'a> {
        Unnamed,
        Pathname(&'a Path),
        Abstract(&'a [u8]),
    }

    fn invalid(message: &'static str) -> Error {
        Error::__const(ErrorKind::InvalidInput, message)
    }

    impl SocketAddr {
        fn of_path(path: &Path) -> io::Result<SocketAddr> {
            let path = path.as_os_str().as_bytes();
            if path.contains(&0) {
                return Err(invalid("paths must not contain interior null bytes"));
            }
            if path.len() >= PATH_SIZE {
                return Err(invalid("path must be shorter than SUN_LEN"));
            }
            // The zero byte at the end of a path counts.
            let end = if path.is_empty() { 0 } else { path.len() + 1 };
            Ok(SocketAddr::of_bytes(path, end))
        }

        fn of_bytes(bytes: &[u8], len: usize) -> SocketAddr {
            let mut addr = Storage::new();
            addr.set_family(c::AF_UNIX);
            addr.bytes_mut()[PATH..PATH + bytes.len()].copy_from_slice(bytes);
            SocketAddr { addr, len: (PATH + len) as u32 }
        }

        /// The address that the system gave.
        fn given((addr, len): (Storage, u32)) -> io::Result<SocketAddr> {
            if len == 0 {
                // That of a datagram from a socket without a name.
                return Ok(SocketAddr { addr, len: PATH as u32 });
            }
            if addr.family() != c::AF_UNIX {
                return Err(invalid("file descriptor did not correspond to a Unix socket"));
            }
            Ok(SocketAddr { addr, len })
        }

        fn kind(&self) -> Kind<'_> {
            let len = self.len as usize - PATH;
            let path = &self.addr.bytes()[PATH..PATH + PATH_SIZE];
            // Only on Linux a name can begin with a zero byte.
            if len == 0 || path[0] == 0 && !cfg!(target_os = "linux") {
                Kind::Unnamed
            } else if path[0] == 0 {
                Kind::Abstract(&path[1..len])
            } else {
                Kind::Pathname(Path::new(OsStr::from_bytes(&path[..len - 1])))
            }
        }

        pub fn from_pathname<P: AsRef<Path>>(path: P) -> io::Result<SocketAddr> {
            SocketAddr::of_path(path.as_ref())
        }
        pub fn is_unnamed(&self) -> bool {
            matches!(self.kind(), Kind::Unnamed)
        }
        pub fn as_pathname(&self) -> Option<&Path> {
            match self.kind() {
                Kind::Pathname(path) => Some(path),
                _ => None,
            }
        }
    }

    #[cfg(target_os = "linux")]
    impl crate::os::linux::net::SocketAddrExt for SocketAddr {
        fn from_abstract_name<N: AsRef<[u8]>>(name: N) -> io::Result<SocketAddr> {
            let name = name.as_ref();
            if name.len() + 1 > PATH_SIZE {
                return Err(invalid("abstract socket name must be shorter than SUN_LEN"));
            }
            let mut bytes = vec![0];
            bytes.extend_from_slice(name);
            Ok(SocketAddr::of_bytes(&bytes, bytes.len()))
        }
        fn as_abstract_name(&self) -> Option<&[u8]> {
            match self.kind() {
                Kind::Abstract(name) => Some(name),
                _ => None,
            }
        }
    }

    impl fmt::Debug for SocketAddr {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self.kind() {
                Kind::Unnamed => write!(f, "(unnamed)"),
                Kind::Abstract(name) => write!(f, "\"{}\" (abstract)", name.escape_ascii()),
                Kind::Pathname(path) => write!(f, "{path:?} (pathname)"),
            }
        }
    }

    pub struct UnixStream(Socket);
    pub struct UnixListener(Socket);
    pub struct UnixDatagram(Socket);

    __sockets! { UnixStream UnixListener UnixDatagram }
    __timeouts! { UnixStream UnixDatagram }
    __streams! { UnixStream }

    macro_rules! named {
        ($($name:ident)*) => { $(
            impl $name {
                pub fn local_addr(&self) -> io::Result<SocketAddr> {
                    SocketAddr::given(self.0.name(false)?)
                }
            }
            impl fmt::Debug for $name {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    self.show(stringify!($name), f)
                }
            }
        )* };
    }
    named! { UnixStream UnixListener UnixDatagram }

    macro_rules! connected {
        ($($name:ident)*) => { $(
            impl $name {
                fn show(&self, name: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    show(&self.0, name, true, f)
                }
                pub fn peer_addr(&self) -> io::Result<SocketAddr> {
                    SocketAddr::given(self.0.name(true)?)
                }
                pub fn shutdown(&self, how: Shutdown) -> io::Result<()> {
                    self.0.shutdown(how)
                }
                #[unstable(feature = "unix_socket_peek")]
                pub fn peek(&self, buf: &mut [u8]) -> io::Result<usize> {
                    self.0.receive(buf, c::MSG_PEEK)
                }
            }
        )* };
    }
    connected! { UnixStream UnixDatagram }

    fn show(socket: &Socket, name: &str, has_peer: bool, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut shown = f.debug_struct(name);
        shown.field("fd", &format_args!("FileDesc({:?})", socket.0));
        for (name, of_peer) in [("local", false), ("peer", true)] {
            if (has_peer || !of_peer)
                && let Ok(addr) = socket.name(of_peer).and_then(SocketAddr::given)
            {
                shown.field(name, &addr);
            }
        }
        shown.finish()
    }

    impl UnixStream {
        pub fn connect<P: AsRef<Path>>(path: P) -> io::Result<UnixStream> {
            let socket = Socket::new(c::AF_UNIX, c::SOCK_STREAM)?;
            let to = SocketAddr::of_path(path.as_ref())?;
            socket.connect(&to.addr, to.len)?;
            Ok(UnixStream(socket))
        }
        pub fn connect_addr(socket_addr: &SocketAddr) -> io::Result<UnixStream> {
            let socket = Socket::new(c::AF_UNIX, c::SOCK_STREAM)?;
            socket.connect(&socket_addr.addr, socket_addr.len)?;
            Ok(UnixStream(socket))
        }
        pub fn pair() -> io::Result<(UnixStream, UnixStream)> {
            let (a, b) = Socket::pair(c::SOCK_STREAM)?;
            Ok((UnixStream(a), UnixStream(b)))
        }
    }

    impl UnixListener {
        fn show(&self, name: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            show(&self.0, name, false, f)
        }
        pub fn bind<P: AsRef<Path>>(path: P) -> io::Result<UnixListener> {
            UnixListener::bind_addr(&SocketAddr::of_path(path.as_ref())?)
        }
        pub fn bind_addr(socket_addr: &SocketAddr) -> io::Result<UnixListener> {
            // On Linux the system takes the largest number that it allows.
            const BACKLOG: c_int = if cfg!(target_os = "linux") { -1 } else { 128 };
            let socket = Socket::new(c::AF_UNIX, c::SOCK_STREAM)?;
            socket.bind(&socket_addr.addr, socket_addr.len)?;
            socket.listen(BACKLOG)?;
            Ok(UnixListener(socket))
        }
        pub fn accept(&self) -> io::Result<(UnixStream, SocketAddr)> {
            let (mut addr, mut len) = (Storage::new(), Storage::SIZE as u32);
            let socket = self.0.accept(&mut addr, &mut len)?;
            Ok((UnixStream(socket), SocketAddr::given((addr, len))?))
        }
        pub fn incoming(&self) -> Incoming<'_> {
            Incoming { listener: self }
        }
    }

    impl<'a> IntoIterator for &'a UnixListener {
        type Item = io::Result<UnixStream>;
        type IntoIter = Incoming<'a>;
        fn into_iter(self) -> Incoming<'a> {
            self.incoming()
        }
    }

    #[derive(Debug)]
    pub struct Incoming<'a> {
        listener: &'a UnixListener,
    }
    impl Iterator for Incoming<'_> {
        type Item = io::Result<UnixStream>;
        fn next(&mut self) -> Option<io::Result<UnixStream>> {
            Some(self.listener.accept().map(|(stream, _)| stream))
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            (usize::MAX, None)
        }
    }

    impl UnixDatagram {
        pub fn bind<P: AsRef<Path>>(path: P) -> io::Result<UnixDatagram> {
            UnixDatagram::bind_addr(&SocketAddr::of_path(path.as_ref())?)
        }
        pub fn bind_addr(socket_addr: &SocketAddr) -> io::Result<UnixDatagram> {
            let socket = UnixDatagram::unbound()?;
            socket.0.bind(&socket_addr.addr, socket_addr.len)?;
            Ok(socket)
        }
        pub fn unbound() -> io::Result<UnixDatagram> {
            Socket::new(c::AF_UNIX, c::SOCK_DGRAM).map(UnixDatagram)
        }
        pub fn pair() -> io::Result<(UnixDatagram, UnixDatagram)> {
            let (a, b) = Socket::pair(c::SOCK_DGRAM)?;
            Ok((UnixDatagram(a), UnixDatagram(b)))
        }
        pub fn connect<P: AsRef<Path>>(&self, path: P) -> io::Result<()> {
            self.connect_addr(&SocketAddr::of_path(path.as_ref())?)
        }
        pub fn connect_addr(&self, socket_addr: &SocketAddr) -> io::Result<()> {
            self.0.connect(&socket_addr.addr, socket_addr.len)
        }
        pub fn recv(&self, buf: &mut [u8]) -> io::Result<usize> {
            self.0.receive(buf, 0)
        }
        pub fn recv_from(&self, buf: &mut [u8]) -> io::Result<(usize, SocketAddr)> {
            self.receive_from(buf, 0)
        }
        #[unstable(feature = "unix_socket_peek")]
        pub fn peek_from(&self, buf: &mut [u8]) -> io::Result<(usize, SocketAddr)> {
            self.receive_from(buf, c::MSG_PEEK)
        }
        fn receive_from(&self, buf: &mut [u8], flags: c_int) -> io::Result<(usize, SocketAddr)> {
            let (mut addr, mut len) = (Storage::new(), Storage::SIZE as u32);
            let count = self.0.receive_from(buf, flags, &mut addr, &mut len)?;
            Ok((count, SocketAddr::given((addr, len))?))
        }
        pub fn send(&self, buf: &[u8]) -> io::Result<usize> {
            self.0.send(buf, None)
        }
        pub fn send_to<P: AsRef<Path>>(&self, buf: &[u8], path: P) -> io::Result<usize> {
            self.send_to_addr(buf, &SocketAddr::of_path(path.as_ref())?)
        }
        pub fn send_to_addr(&self, buf: &[u8], socket_addr: &SocketAddr) -> io::Result<usize> {
            self.0.send(buf, Some((&socket_addr.addr, socket_addr.len)))
        }
    }
}
