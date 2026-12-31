#[cfg(any(unix, windows))]
pub mod net {
    pub use crate::__net_addr::{
        AddrParseError, IpAddr, Ipv4Addr, Ipv6Addr, Ipv6MulticastScope, SocketAddr, SocketAddrV4,
        SocketAddrV6,
    };
    pub use crate::__net_resolve::ToSocketAddrs;
    use crate::ffi::{CStr, CString, c_char, c_int, c_void};
    use crate::fmt;
    use crate::io::{self, Error, ErrorKind, IoSlice, IoSliceMut, Read, Write};
    use crate::iter::FusedIterator;
    use crate::mem::{self, MaybeUninit};
    use crate::ptr;
    use crate::time::{Duration, Instant};
    pub(crate) use sys::c as __c;
    use sys::{Handle, Len, c};

    const ZERO_TIMEOUT: Error =
        Error::__const(ErrorKind::InvalidInput, "cannot set a 0 duration timeout");
    const TIMED_OUT: Error = Error::__const(ErrorKind::TimedOut, "connection timed out");

    #[cfg(unix)]
    mod sys {
        use super::*;
        use crate::os::fd::{AsRawFd, FromRawFd, OwnedFd};

        pub type Handle = OwnedFd;
        pub type Raw = c_int;
        pub type Len = u32;
        /// The number of bytes that one call sends or receives.
        pub type Size = usize;
        type Count = isize;

        pub mod c {
            pub const AF_UNIX: i32 = 1;
            pub const AF_INET: i32 = 2;
            pub const SOCK_STREAM: i32 = 1;
            pub const SOCK_DGRAM: i32 = 2;
            pub const IPPROTO_IP: i32 = 0;
            pub const IPPROTO_TCP: i32 = 6;
            pub const IPPROTO_IPV6: i32 = 41;
            pub const TCP_NODELAY: i32 = 1;
            pub const MSG_PEEK: i32 = 2;
            pub const SHUTDOWN: [i32; 3] = [0, 1, 2];

            #[cfg(not(target_os = "linux"))]
            pub use self::bsd::*;
            #[cfg(not(target_os = "linux"))]
            mod bsd {
                pub const AF_INET6: i32 = 30;
                pub const SOL_SOCKET: i32 = 0xffff;
                pub const SO_REUSEADDR: i32 = 4;
                pub const SO_KEEPALIVE: i32 = 8;
                pub const SO_BROADCAST: i32 = 0x20;
                // In seconds; `SO_LINGER` counts ticks.
                pub const SO_LINGER: i32 = 0x1080;
                pub const SO_SNDTIMEO: i32 = 0x1005;
                pub const SO_RCVTIMEO: i32 = 0x1006;
                pub const SO_ERROR: i32 = 0x1007;
                pub const SO_NOSIGPIPE: i32 = 0x1022;
                pub const IP_TTL: i32 = 4;
                pub const IP_MULTICAST_TTL: i32 = 10;
                pub const IP_MULTICAST_LOOP: i32 = 11;
                pub const IP_ADD_MEMBERSHIP: i32 = 12;
                pub const IP_DROP_MEMBERSHIP: i32 = 13;
                pub const IPV6_MULTICAST_LOOP: i32 = 11;
                pub const IPV6_ADD_MEMBERSHIP: i32 = 12;
                pub const IPV6_DROP_MEMBERSHIP: i32 = 13;
                pub const IPV6_V6ONLY: i32 = 27;
                pub const MSG_NOSIGNAL: i32 = 0;
                pub const FIONBIO: u64 = 0x8004_667e;
                pub const EMSGSIZE: i32 = 40;
                pub const EISCONN: i32 = 56;
                pub const EINPROGRESS: i32 = 36;
                pub const EAI_SYSTEM: i32 = 11;
                pub type Microseconds = i32;
            }

            #[cfg(target_os = "linux")]
            pub use self::linux::*;
            #[cfg(target_os = "linux")]
            mod linux {
                pub const AF_INET6: i32 = 10;
                pub const SOCK_CLOEXEC: i32 = 0x8_0000;
                pub const SOL_SOCKET: i32 = 1;
                pub const SO_REUSEADDR: i32 = 2;
                pub const SO_ERROR: i32 = 4;
                pub const SO_BROADCAST: i32 = 6;
                pub const SO_KEEPALIVE: i32 = 9;
                pub const SO_LINGER: i32 = 13;
                pub const SO_RCVTIMEO: i32 = 20;
                pub const SO_SNDTIMEO: i32 = 21;
                pub const IP_TTL: i32 = 2;
                pub const IP_MULTICAST_TTL: i32 = 33;
                pub const IP_MULTICAST_LOOP: i32 = 34;
                pub const IP_ADD_MEMBERSHIP: i32 = 35;
                pub const IP_DROP_MEMBERSHIP: i32 = 36;
                pub const IPV6_MULTICAST_LOOP: i32 = 19;
                pub const IPV6_ADD_MEMBERSHIP: i32 = 20;
                pub const IPV6_DROP_MEMBERSHIP: i32 = 21;
                pub const IPV6_V6ONLY: i32 = 26;
                pub const TCP_DEFER_ACCEPT: i32 = 9;
                pub const TCP_QUICKACK: i32 = 12;
                pub const MSG_NOSIGNAL: i32 = 0x4000;
                pub const FIONBIO: u64 = 0x5421;
                pub const EMSGSIZE: i32 = 90;
                pub const EISCONN: i32 = 106;
                pub const EINPROGRESS: i32 = 115;
                pub const EAI_SYSTEM: i32 = -11;
                pub type Microseconds = i64;
            }
        }

        #[repr(C)]
        #[derive(Copy, Clone)]
        struct Timeval {
            seconds: i64,
            microseconds: c::Microseconds,
        }

        pub type Seconds = c_int;

        #[repr(C)]
        #[derive(Copy, Clone)]
        pub struct Linger {
            pub is_on: Seconds,
            pub seconds: Seconds,
        }

        #[repr(C)]
        struct PollFd {
            fd: c_int,
            events: i16,
            revents: i16,
        }

        unsafe extern "C" {
            fn socket(family: c_int, kind: c_int, protocol: c_int) -> c_int;
            fn socketpair(family: c_int, kind: c_int, protocol: c_int, pair: *mut c_int) -> c_int;
            pub fn bind(fd: Raw, addr: *const c_void, len: Len) -> c_int;
            pub fn listen(fd: Raw, backlog: c_int) -> c_int;
            pub fn connect(fd: Raw, addr: *const c_void, len: Len) -> c_int;
            pub fn getsockname(fd: Raw, addr: *mut c_void, len: *mut Len) -> c_int;
            pub fn getpeername(fd: Raw, addr: *mut c_void, len: *mut Len) -> c_int;
            pub fn getsockopt(fd: Raw, level: c_int, name: c_int, value: *mut c_void, len: *mut Len) -> c_int;
            pub fn setsockopt(fd: Raw, level: c_int, name: c_int, value: *const c_void, len: Len) -> c_int;
            pub fn shutdown(fd: Raw, how: c_int) -> c_int;
            pub fn recv(fd: Raw, to: *mut c_void, size: Size, flags: c_int) -> Count;
            pub fn send(fd: Raw, from: *const c_void, size: Size, flags: c_int) -> Count;
            pub fn recvfrom(fd: Raw, to: *mut c_void, size: Size, flags: c_int, addr: *mut c_void, len: *mut Len) -> Count;
            pub fn sendto(fd: Raw, from: *const c_void, size: Size, flags: c_int, addr: *const c_void, len: Len) -> Count;
            #[cfg(target_os = "linux")]
            fn accept4(fd: Raw, addr: *mut c_void, len: *mut Len, flags: c_int) -> c_int;
            #[cfg(not(target_os = "linux"))]
            fn accept(fd: Raw, addr: *mut c_void, len: *mut Len) -> c_int;
            fn readv(fd: Raw, bufs: *const c_void, count: c_int) -> isize;
            fn writev(fd: Raw, bufs: *const c_void, count: c_int) -> isize;
            fn ioctl(fd: Raw, request: u64, ...) -> c_int;
            fn fcntl(fd: Raw, command: c_int, ...) -> c_int;
            fn poll(fds: *mut PollFd, count: crate::ffi::c_ulong, timeout: c_int) -> c_int;
            fn gai_strerror(code: c_int) -> *const c_char;
        }

        pub fn start() {}

        pub fn last_error() -> Error {
            Error::last_os_error()
        }

        /// Messages longer than `Size` cannot be sent.
        #[cfg(target_os = "macos")]
        pub const MAX_SIZE: usize = c_int::MAX as usize;
        #[cfg(not(target_os = "macos"))]
        pub const MAX_SIZE: usize = usize::MAX;

        pub fn resolver_error(code: c_int) -> Error {
            if code == c::EAI_SYSTEM {
                return last_error();
            }
            let detail = unsafe { CStr::from_ptr(gai_strerror(code)) }.to_string_lossy();
            let message = format!("failed to lookup address information: {detail}");
            Error::new(ErrorKind::Uncategorized, message)
        }

        /// The new descriptor `fd`, or why there is none.
        fn own(fd: c_int) -> io::Result<Socket> {
            check(fd as isize)?;
            Ok(Socket(unsafe { OwnedFd::from_raw_fd(fd) }))
        }

        impl Socket {
            pub fn new(family: c_int, kind: c_int) -> io::Result<Socket> {
                #[cfg(target_os = "linux")]
                return own(unsafe { socket(family, kind | c::SOCK_CLOEXEC, 0) });
                #[cfg(not(target_os = "linux"))]
                {
                    let socket = own(unsafe { socket(family, kind, 0) })?;
                    socket.close_on_exec()?;
                    socket.set(c::SOL_SOCKET, c::SO_NOSIGPIPE, 1)?;
                    Ok(socket)
                }
            }

            pub fn pair(kind: c_int) -> io::Result<(Socket, Socket)> {
                #[cfg(target_os = "linux")]
                let kind = kind | c::SOCK_CLOEXEC;
                let mut fds = [0; 2];
                check(unsafe { socketpair(c::AF_UNIX, kind, 0, fds.as_mut_ptr()) } as isize)?;
                let (a, b) = (own(fds[0])?, own(fds[1])?);
                #[cfg(not(target_os = "linux"))]
                {
                    a.close_on_exec()?;
                    b.close_on_exec()?;
                }
                Ok((a, b))
            }

            #[cfg(not(target_os = "linux"))]
            fn close_on_exec(&self) -> io::Result<()> {
                const F_SETFD: c_int = 2;
                const FD_CLOEXEC: c_int = 1;
                check(unsafe { fcntl(self.raw(), F_SETFD, FD_CLOEXEC) } as isize).map(drop)
            }

            pub fn raw(&self) -> Raw {
                self.0.as_raw_fd()
            }

            pub fn connect(&self, addr: &Storage, len: Len) -> io::Result<()> {
                let connect = || check(unsafe { connect(self.raw(), addr.as_ptr(), len) } as isize);
                match retry(connect) {
                    // An interrupted attempt goes on.
                    Err(e) if e.raw_os_error() == Some(c::EISCONN) => Ok(()),
                    result => result.map(drop),
                }
            }

            pub fn connect_timeout(&self, addr: &Storage, len: Len, limit: Duration) -> io::Result<()> {
                const POLLOUT: i16 = 4;
                const POLLERR: i16 = 8;
                const POLLHUP: i16 = 16;
                self.set_nonblocking(true)?;
                let started = check(unsafe { connect(self.raw(), addr.as_ptr(), len) } as isize);
                self.set_nonblocking(false)?;
                match started {
                    Err(e) if e.raw_os_error() == Some(c::EINPROGRESS) => {}
                    result => return result.map(drop),
                }
                if limit.is_zero() {
                    return Err(ZERO_TIMEOUT);
                }
                let mut fd = PollFd { fd: self.raw(), events: POLLOUT, revents: 0 };
                let start = Instant::now();
                loop {
                    let left = limit.saturating_sub(start.elapsed());
                    if left.is_zero() {
                        return Err(TIMED_OUT);
                    }
                    let left = left.as_millis().clamp(1, c_int::MAX as u128) as c_int;
                    match check(unsafe { poll(&mut fd, 1, left) } as isize) {
                        Err(e) if e.kind() == ErrorKind::Interrupted => {}
                        Err(e) => return Err(e),
                        Ok(0) => {}
                        Ok(_) if fd.revents & (POLLHUP | POLLERR) != 0 => {
                            let message = "no error set after POLLHUP";
                            let unknown = Error::__const(ErrorKind::Uncategorized, message);
                            return Err(self.take_error()?.unwrap_or(unknown));
                        }
                        Ok(_) => return Ok(()),
                    }
                }
            }

            pub fn accept(&self, addr: &mut Storage, len: &mut Len) -> io::Result<Socket> {
                #[cfg(target_os = "linux")]
                return retry(|| {
                    own(unsafe { accept4(self.raw(), addr.as_mut_ptr(), len, c::SOCK_CLOEXEC) })
                });
                #[cfg(not(target_os = "linux"))]
                {
                    let socket = retry(|| own(unsafe { accept(self.raw(), addr.as_mut_ptr(), len) }))?;
                    socket.close_on_exec()?;
                    Ok(socket)
                }
            }

            pub fn receive(&self, to: &mut [u8], flags: c_int) -> io::Result<usize> {
                let to = (to.as_mut_ptr().cast(), to.len());
                check(unsafe { recv(self.raw(), to.0, to.1, flags) })
            }

            pub fn receive_from(
                &self,
                to: &mut [u8],
                flags: c_int,
                addr: &mut Storage,
                len: &mut Len,
            ) -> io::Result<usize> {
                let to = (to.as_mut_ptr().cast(), to.len());
                check(unsafe { recvfrom(self.raw(), to.0, to.1, flags, addr.as_mut_ptr(), len) })
            }

            pub fn read_vectored(&self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
                let count = bufs.len().min(1024) as c_int;
                check(unsafe { readv(self.raw(), bufs.as_ptr().cast(), count) })
            }

            pub fn write_vectored(&self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
                let count = bufs.len().min(1024) as c_int;
                check(unsafe { writev(self.raw(), bufs.as_ptr().cast(), count) })
            }

            pub fn set_nonblocking(&self, nonblocking: bool) -> io::Result<()> {
                let mut on = c_int::from(nonblocking);
                check(unsafe { ioctl(self.raw(), c::FIONBIO, &raw mut on) } as isize).map(drop)
            }

            pub fn set_timeout(&self, limit: Option<Duration>, name: c_int) -> io::Result<()> {
                let mut timeout = Timeval { seconds: 0, microseconds: 0 };
                if let Some(limit) = limit {
                    if limit.is_zero() {
                        return Err(ZERO_TIMEOUT);
                    }
                    timeout.seconds = i64::try_from(limit.as_secs()).unwrap_or(i64::MAX);
                    timeout.microseconds = limit.subsec_micros() as c::Microseconds;
                    // Zero stands for no limit.
                    if limit < Duration::from_micros(1) {
                        timeout.microseconds = 1;
                    }
                }
                self.set(c::SOL_SOCKET, name, timeout)
            }

            pub fn timeout(&self, name: c_int) -> io::Result<Option<Duration>> {
                let timeout: Timeval = self.get(c::SOL_SOCKET, name)?;
                let Timeval { seconds, microseconds } = timeout;
                let limit = Duration::new(seconds as u64, microseconds as u32 * 1000);
                Ok((!limit.is_zero()).then_some(limit))
            }
        }
    }

    #[cfg(windows)]
    mod sys {
        use super::*;
        use crate::os::windows::io::{AsRawSocket, FromRawSocket, OwnedSocket, RawSocket};
        use crate::sync::Once;

        pub type Handle = OwnedSocket;
        pub type Raw = RawSocket;
        pub type Len = c_int;
        pub type Size = c_int;
        type Count = c_int;

        pub const MAX_SIZE: usize = c_int::MAX as usize;

        pub mod c {
            pub const AF_INET: i32 = 2;
            pub const AF_INET6: i32 = 23;
            pub const SOCK_STREAM: i32 = 1;
            pub const SOCK_DGRAM: i32 = 2;
            pub const SOL_SOCKET: i32 = 0xffff;
            pub const SO_KEEPALIVE: i32 = 8;
            pub const SO_BROADCAST: i32 = 0x20;
            pub const SO_LINGER: i32 = 0x80;
            pub const SO_SNDTIMEO: i32 = 0x1005;
            pub const SO_RCVTIMEO: i32 = 0x1006;
            pub const SO_ERROR: i32 = 0x1007;
            pub const IPPROTO_IP: i32 = 0;
            pub const IPPROTO_TCP: i32 = 6;
            pub const IPPROTO_IPV6: i32 = 41;
            pub const IP_TTL: i32 = 4;
            pub const IP_MULTICAST_TTL: i32 = 10;
            pub const IP_MULTICAST_LOOP: i32 = 11;
            pub const IP_ADD_MEMBERSHIP: i32 = 12;
            pub const IP_DROP_MEMBERSHIP: i32 = 13;
            pub const IPV6_MULTICAST_LOOP: i32 = 11;
            pub const IPV6_ADD_MEMBERSHIP: i32 = 12;
            pub const IPV6_DROP_MEMBERSHIP: i32 = 13;
            pub const IPV6_V6ONLY: i32 = 27;
            pub const TCP_NODELAY: i32 = 1;
            pub const MSG_PEEK: i32 = 2;
            pub const MSG_NOSIGNAL: i32 = 0;
            pub const EMSGSIZE: i32 = 10040;
            pub const SHUTDOWN: [i32; 3] = [0, 1, 2];
        }

        const INVALID_SOCKET: Raw = Raw::MAX;
        const WSAEINVAL: c_int = 10022;
        const WSAEPROTOTYPE: c_int = 10041;
        const WSAESHUTDOWN: c_int = 10058;

        pub type Seconds = u16;

        #[repr(C)]
        #[derive(Copy, Clone)]
        pub struct Linger {
            pub is_on: Seconds,
            pub seconds: Seconds,
        }

        #[repr(C)]
        #[derive(Copy, Clone)]
        struct FdSet {
            count: u32,
            sockets: [Raw; 64],
        }

        #[repr(C)]
        struct Timeval {
            seconds: i32,
            microseconds: i32,
        }

        #[link(name = "ws2_32")]
        unsafe extern "system" {
            fn WSAStartup(version: u16, data: *mut c_void) -> c_int;
            fn WSAGetLastError() -> c_int;
            fn WSASocketW(family: c_int, kind: c_int, protocol: c_int, info: *const c_void, group: u32, flags: u32) -> Raw;
            fn WSARecv(s: Raw, bufs: *mut c_void, count: u32, received: *mut u32, flags: *mut u32, overlapped: *mut c_void, done: *const c_void) -> c_int;
            fn WSASend(s: Raw, bufs: *const c_void, count: u32, sent: *mut u32, flags: u32, overlapped: *mut c_void, done: *const c_void) -> c_int;
            pub fn bind(s: Raw, addr: *const c_void, len: Len) -> c_int;
            pub fn listen(s: Raw, backlog: c_int) -> c_int;
            pub fn connect(s: Raw, addr: *const c_void, len: Len) -> c_int;
            pub fn getsockname(s: Raw, addr: *mut c_void, len: *mut Len) -> c_int;
            pub fn getpeername(s: Raw, addr: *mut c_void, len: *mut Len) -> c_int;
            pub fn getsockopt(s: Raw, level: c_int, name: c_int, value: *mut c_void, len: *mut Len) -> c_int;
            pub fn setsockopt(s: Raw, level: c_int, name: c_int, value: *const c_void, len: Len) -> c_int;
            pub fn shutdown(s: Raw, how: c_int) -> c_int;
            pub fn send(s: Raw, from: *const c_void, size: Size, flags: c_int) -> Count;
            pub fn sendto(s: Raw, from: *const c_void, size: Size, flags: c_int, addr: *const c_void, len: Len) -> Count;
            fn recv(s: Raw, to: *mut c_void, size: Size, flags: c_int) -> Count;
            fn recvfrom(s: Raw, to: *mut c_void, size: Size, flags: c_int, addr: *mut c_void, len: *mut Len) -> Count;
            fn accept(s: Raw, addr: *mut c_void, len: *mut Len) -> Raw;
            fn ioctlsocket(s: Raw, command: i32, argument: *mut u32) -> c_int;
            fn select(count: c_int, read: *mut FdSet, write: *mut FdSet, error: *mut FdSet, timeout: *const Timeval) -> c_int;
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn SetHandleInformation(handle: *mut c_void, mask: u32, flags: u32) -> c_int;
        }

        pub fn start() {
            static STARTED: Once = Once::new();
            STARTED.call_once(|| {
                let mut data = MaybeUninit::<[u64; 64]>::uninit();
                let code = unsafe { WSAStartup(0x202, data.as_mut_ptr().cast()) };
                assert_eq!(code, 0);
            });
        }

        pub fn last_error() -> Error {
            Error::from_raw_os_error(unsafe { WSAGetLastError() })
        }

        pub fn resolver_error(_: c_int) -> Error {
            last_error()
        }

        fn own(socket: Raw) -> io::Result<Socket> {
            match socket {
                INVALID_SOCKET => Err(last_error()),
                _ => Ok(Socket(unsafe { OwnedSocket::from_raw_socket(socket) })),
            }
        }

        /// The result of a call that reads; the end of the data is not an error.
        fn received(count: isize) -> io::Result<usize> {
            match check(count) {
                Err(e) if e.raw_os_error() == Some(WSAESHUTDOWN) => Ok(0),
                result => result,
            }
        }

        impl Socket {
            pub fn new(family: c_int, kind: c_int) -> io::Result<Socket> {
                const OVERLAPPED: u32 = 1;
                const NO_HANDLE_INHERIT: u32 = 0x80;
                let make = |flags| own(unsafe { WSASocketW(family, kind, 0, ptr::null(), 0, flags) });
                match make(OVERLAPPED | NO_HANDLE_INHERIT) {
                    // Systems before Windows 7 SP1 do not know the flag.
                    Err(e) if matches!(e.raw_os_error(), Some(WSAEPROTOTYPE | WSAEINVAL)) => {}
                    result => return result,
                }
                const HANDLE_FLAG_INHERIT: u32 = 1;
                let socket = make(OVERLAPPED)?;
                let handle = socket.raw() as *mut c_void;
                match unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) } {
                    0 => Err(Error::last_os_error()),
                    _ => Ok(socket),
                }
            }

            pub fn raw(&self) -> Raw {
                self.0.as_raw_socket()
            }

            pub fn connect(&self, addr: &Storage, len: Len) -> io::Result<()> {
                check(unsafe { connect(self.raw(), addr.as_ptr(), len) } as isize).map(drop)
            }

            pub fn connect_timeout(&self, addr: &Storage, len: Len, limit: Duration) -> io::Result<()> {
                self.set_nonblocking(true)?;
                let started = self.connect(addr, len);
                self.set_nonblocking(false)?;
                match started {
                    Err(e) if e.kind() == ErrorKind::WouldBlock => {}
                    result => return result,
                }
                if limit.is_zero() {
                    return Err(ZERO_TIMEOUT);
                }
                let mut timeout = Timeval {
                    seconds: i32::try_from(limit.as_secs()).unwrap_or(i32::MAX),
                    microseconds: limit.subsec_micros() as i32,
                };
                if limit < Duration::from_micros(1) {
                    timeout.microseconds = 1;
                }
                let mut set = FdSet { count: 1, sockets: [0; 64] };
                set.sockets[0] = self.raw();
                let (mut writable, mut failed) = (set, set);
                let count = unsafe {
                    select(1, ptr::null_mut(), &mut writable, &mut failed, &timeout)
                };
                if check(count as isize)? == 0 {
                    return Err(TIMED_OUT);
                }
                match self.take_error()?.filter(|_| writable.count != 1) {
                    Some(e) => Err(e),
                    None => Ok(()),
                }
            }

            pub fn accept(&self, addr: &mut Storage, len: &mut Len) -> io::Result<Socket> {
                own(unsafe { accept(self.raw(), addr.as_mut_ptr(), len) })
            }

            pub fn receive(&self, to: &mut [u8], flags: c_int) -> io::Result<usize> {
                let to = (to.as_mut_ptr().cast(), to.len().min(MAX_SIZE) as Size);
                received(unsafe { recv(self.raw(), to.0, to.1, flags) } as isize)
            }

            pub fn receive_from(
                &self,
                to: &mut [u8],
                flags: c_int,
                addr: &mut Storage,
                len: &mut Len,
            ) -> io::Result<usize> {
                let to = (to.as_mut_ptr().cast(), to.len().min(MAX_SIZE) as Size);
                let count =
                    unsafe { recvfrom(self.raw(), to.0, to.1, flags, addr.as_mut_ptr(), len) };
                received(count as isize)
            }

            pub fn read_vectored(&self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
                let (mut count, mut flags) = (0, 0);
                let (s, list) = (self.raw(), bufs.as_mut_ptr().cast());
                let (count_of, none) = (bufs.len() as u32, ptr::null_mut());
                let failed = unsafe {
                    WSARecv(s, list, count_of, &mut count, &mut flags, none, ptr::null())
                };
                received(failed as isize).map(|_| count as usize)
            }

            pub fn write_vectored(&self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
                let mut count = 0;
                let (s, list) = (self.raw(), bufs.as_ptr().cast());
                let (count_of, none) = (bufs.len() as u32, ptr::null_mut());
                let failed =
                    unsafe { WSASend(s, list, count_of, &mut count, 0, none, ptr::null()) };
                check(failed as isize).map(|_| count as usize)
            }

            pub fn set_nonblocking(&self, nonblocking: bool) -> io::Result<()> {
                const FIONBIO: i32 = 0x8004_667e_u32 as i32;
                let mut on = u32::from(nonblocking);
                check(unsafe { ioctlsocket(self.raw(), FIONBIO, &mut on) } as isize).map(drop)
            }

            pub fn set_timeout(&self, limit: Option<Duration>, name: c_int) -> io::Result<()> {
                let milliseconds = match limit {
                    Some(limit) if limit.is_zero() => return Err(ZERO_TIMEOUT),
                    // Parts of a millisecond count as one.
                    Some(limit) => {
                        let count = limit.as_nanos().div_ceil(1_000_000);
                        u32::try_from(count).unwrap_or(u32::MAX)
                    }
                    None => 0,
                };
                self.set(c::SOL_SOCKET, name, milliseconds)
            }

            pub fn timeout(&self, name: c_int) -> io::Result<Option<Duration>> {
                let milliseconds: u32 = self.get(c::SOL_SOCKET, name)?;
                let limit = Duration::from_millis(milliseconds.into());
                Ok((!limit.is_zero()).then_some(limit))
            }
        }
    }

    /// The result of a call that returns a negative number if it fails.
    fn check(count: isize) -> io::Result<usize> {
        match count < 0 {
            true => Err(sys::last_error()),
            false => Ok(count as usize),
        }
    }

    fn retry<T>(mut call: impl FnMut() -> io::Result<T>) -> io::Result<T> {
        loop {
            match call() {
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                result => return result,
            }
        }
    }

    /// Any address as the system has it.
    #[repr(C, align(8))]
    #[derive(Copy, Clone)]
    pub(crate) struct Storage([u8; Storage::SIZE]);

    impl Storage {
        pub const SIZE: usize = 128;

        pub const fn new() -> Storage {
            Storage([0; Storage::SIZE])
        }
        pub fn as_ptr(&self) -> *const c_void {
            self.0.as_ptr().cast()
        }
        pub fn as_mut_ptr(&mut self) -> *mut c_void {
            self.0.as_mut_ptr().cast()
        }
        pub fn bytes(&self) -> &[u8] {
            &self.0
        }
        pub fn bytes_mut(&mut self) -> &mut [u8] {
            &mut self.0
        }

        /// The family is after a byte for the length on BSD systems, and has two bytes elsewhere.
        pub fn family(&self) -> c_int {
            #[cfg(target_os = "macos")]
            return self.0[1].into();
            #[cfg(not(target_os = "macos"))]
            return u16::from_ne_bytes([self.0[0], self.0[1]]).into();
        }
        pub fn set_family(&mut self, family: c_int) {
            #[cfg(target_os = "macos")]
            {
                self.0[1] = family as u8;
            }
            #[cfg(not(target_os = "macos"))]
            self.0[..2].copy_from_slice(&(family as u16).to_ne_bytes());
        }

        fn of(addr: &SocketAddr) -> (Storage, Len) {
            let mut storage = Storage::new();
            storage.0[2..4].copy_from_slice(&addr.port().to_be_bytes());
            let len = match addr {
                SocketAddr::V4(a) => {
                    storage.set_family(c::AF_INET);
                    storage.0[4..8].copy_from_slice(&a.ip().octets());
                    16
                }
                SocketAddr::V6(a) => {
                    storage.set_family(c::AF_INET6);
                    storage.0[4..8].copy_from_slice(&a.flowinfo().to_ne_bytes());
                    storage.0[8..24].copy_from_slice(&a.ip().octets());
                    storage.0[24..28].copy_from_slice(&a.scope_id().to_ne_bytes());
                    28
                }
            };
            (storage, len)
        }

        fn part<const N: usize>(&self, at: usize) -> [u8; N] {
            let mut part = [0; N];
            part.copy_from_slice(&self.0[at..at + N]);
            part
        }

        fn address(&self) -> io::Result<SocketAddr> {
            let port = u16::from_be_bytes(self.part(2));
            match self.family() {
                c::AF_INET => {
                    let ip = Ipv4Addr::from(self.part::<4>(4));
                    Ok(SocketAddrV4::new(ip, port).into())
                }
                c::AF_INET6 => {
                    let ip = Ipv6Addr::from(self.part::<16>(8));
                    let number = |at| u32::from_ne_bytes(self.part(at));
                    Ok(SocketAddrV6::new(ip, port, number(4), number(24)).into())
                }
                _ => Err(Error::__const(ErrorKind::InvalidInput, "invalid argument")),
            }
        }
    }

    pub(crate) struct Socket(pub(crate) Handle);

    impl Socket {
        pub(crate) fn set<T>(&self, level: c_int, name: c_int, value: T) -> io::Result<()> {
            let (value, len): (*const T, _) = (&value, size_of::<T>() as Len);
            let failed = unsafe { sys::setsockopt(self.raw(), level, name, value.cast(), len) };
            check(failed as isize).map(drop)
        }

        pub(crate) fn get<T: Copy>(&self, level: c_int, name: c_int) -> io::Result<T> {
            let mut value = MaybeUninit::<T>::zeroed();
            let mut len = size_of::<T>() as Len;
            let to = value.as_mut_ptr().cast();
            let failed = unsafe { sys::getsockopt(self.raw(), level, name, to, &mut len) };
            check(failed as isize)?;
            // SAFETY: `T` is a number or a struct of numbers.
            Ok(unsafe { value.assume_init() })
        }

        fn set_flag(&self, level: c_int, name: c_int, on: bool) -> io::Result<()> {
            self.set(level, name, c_int::from(on))
        }

        fn flag(&self, level: c_int, name: c_int) -> io::Result<bool> {
            self.get::<c_int>(level, name).map(|n| n != 0)
        }

        pub(crate) fn bind(&self, addr: &Storage, len: Len) -> io::Result<()> {
            check(unsafe { sys::bind(self.raw(), addr.as_ptr(), len) } as isize).map(drop)
        }

        pub(crate) fn listen(&self, backlog: c_int) -> io::Result<()> {
            check(unsafe { sys::listen(self.raw(), backlog) } as isize).map(drop)
        }

        /// The address of the socket, or of its peer, and its length.
        pub(crate) fn name(&self, of_peer: bool) -> io::Result<(Storage, Len)> {
            let mut addr = Storage::new();
            let mut len = Storage::SIZE as Len;
            let (raw, to) = (self.raw(), addr.as_mut_ptr());
            let failed = match of_peer {
                true => unsafe { sys::getpeername(raw, to, &mut len) },
                false => unsafe { sys::getsockname(raw, to, &mut len) },
            };
            check(failed as isize)?;
            Ok((addr, len))
        }

        fn address(&self, of_peer: bool) -> io::Result<SocketAddr> {
            self.name(of_peer)?.0.address()
        }

        /// Sends some of `from`, as on a stream.
        pub(crate) fn write(&self, from: &[u8]) -> io::Result<usize> {
            let size = from.len().min(sys::MAX_SIZE) as sys::Size;
            let (raw, from) = (self.raw(), from.as_ptr().cast());
            check(unsafe { sys::send(raw, from, size, c::MSG_NOSIGNAL) } as isize)
        }

        /// Sends all of `from` as one message.
        pub(crate) fn send(&self, from: &[u8], to: Option<(&Storage, Len)>) -> io::Result<usize> {
            if from.len() > sys::MAX_SIZE {
                return Err(Error::from_raw_os_error(c::EMSGSIZE));
            }
            let Some((to, len)) = to else {
                return self.write(from);
            };
            let (raw, size) = (self.raw(), from.len() as sys::Size);
            let (from, to) = (from.as_ptr().cast(), to.as_ptr());
            check(unsafe { sys::sendto(raw, from, size, c::MSG_NOSIGNAL, to, len) } as isize)
        }

        pub(crate) fn shutdown(&self, how: Shutdown) -> io::Result<()> {
            let how = c::SHUTDOWN[how as usize];
            check(unsafe { sys::shutdown(self.raw(), how) } as isize).map(drop)
        }

        pub(crate) fn duplicate(&self) -> io::Result<Socket> {
            self.0.try_clone().map(Socket)
        }

        pub(crate) fn take_error(&self) -> io::Result<Option<Error>> {
            let code: c_int = self.get(c::SOL_SOCKET, c::SO_ERROR)?;
            Ok((code != 0).then(|| Error::from_raw_os_error(code)))
        }

        fn show(&self, name: &str, has_peer: bool, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let mut shown = f.debug_struct(name);
            if let Ok(addr) = self.address(false) {
                shown.field("addr", &addr);
            }
            if has_peer && let Ok(peer) = self.address(true) {
                shown.field("peer", &peer);
            }
            let raw = if cfg!(windows) { "socket" } else { "fd" };
            shown.field(raw, &self.raw()).finish()
        }
    }

    /// Calls `f` for the addresses up to the first for which it succeeds.
    fn each_address<T>(
        addr: impl ToSocketAddrs,
        mut f: impl FnMut(&SocketAddr) -> io::Result<T>,
    ) -> io::Result<T> {
        let message = "could not resolve to any addresses";
        let mut last = Error::__const(ErrorKind::InvalidInput, message);
        for addr in addr.to_socket_addrs()? {
            match f(&addr) {
                Ok(found) => return Ok(found),
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    fn family_of(addr: &SocketAddr) -> c_int {
        match addr {
            SocketAddr::V4(_) => c::AF_INET,
            SocketAddr::V6(_) => c::AF_INET6,
        }
    }

    #[repr(C)]
    struct AddrInfo {
        flags: c_int,
        family: c_int,
        kind: c_int,
        protocol: c_int,
        #[cfg(windows)]
        len: usize,
        #[cfg(not(windows))]
        len: Len,
        #[cfg(target_os = "linux")]
        addr: *const Storage,
        canonical_name: *mut c_char,
        #[cfg(not(target_os = "linux"))]
        addr: *const Storage,
        next: *mut AddrInfo,
    }

    #[cfg_attr(windows, link(name = "ws2_32"))]
    unsafe extern "system" {
        fn getaddrinfo(node: *const c_char, service: *const c_char, hints: *const AddrInfo, found: *mut *mut AddrInfo) -> c_int;
        fn freeaddrinfo(list: *mut AddrInfo);
    }

    /// The addresses of the host with this name, each with `port`.
    pub(crate) fn __lookup(host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
        sys::start();
        let has_nul = "file name contained an unexpected NUL byte";
        let host = CString::new(host)
            .map_err(|_| Error::__const(ErrorKind::InvalidInput, has_nul))?;
        // SAFETY: null pointers and zeros stand for no restriction.
        let mut hints: AddrInfo = unsafe { mem::zeroed() };
        hints.kind = c::SOCK_STREAM;
        let mut list = ptr::null_mut();
        let code = unsafe { getaddrinfo(host.as_ptr(), ptr::null(), &hints, &mut list) };
        if code != 0 {
            return Err(sys::resolver_error(code));
        }
        let mut found = Vec::new();
        let mut next = list;
        while let Some(info) = unsafe { next.as_ref() } {
            let mut storage = Storage::new();
            let len = (info.len as usize).min(Storage::SIZE);
            // SAFETY: the address has this length.
            let bytes = unsafe { crate::slice::from_raw_parts(info.addr.cast::<u8>(), len) };
            storage.0[..len].copy_from_slice(bytes);
            if let Ok(mut addr) = storage.address() {
                addr.set_port(port);
                found.push(addr);
            }
            next = info.next;
        }
        unsafe { freeaddrinfo(list) };
        Ok(found)
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub enum Shutdown {
        Read,
        Write,
        Both,
    }

    pub struct TcpStream(Socket);
    pub struct TcpListener(Socket);
    pub struct UdpSocket(Socket);

    /// The methods that all sockets have, and the conversions to and from what they own.
    macro_rules! __sockets {
        ($($name:ident)*) => { $(
            impl $name {
                pub fn try_clone(&self) -> io::Result<$name> {
                    self.0.duplicate().map($name)
                }
                pub fn take_error(&self) -> io::Result<Option<Error>> {
                    self.0.take_error()
                }
                pub fn set_nonblocking(&self, nonblocking: bool) -> io::Result<()> {
                    self.0.set_nonblocking(nonblocking)
                }
            }
            #[cfg(unix)]
            const _: () = {
                use crate::os::fd::*;
                impl AsRawFd for $name {
                    fn as_raw_fd(&self) -> RawFd {
                        self.0.0.as_raw_fd()
                    }
                }
                impl IntoRawFd for $name {
                    fn into_raw_fd(self) -> RawFd {
                        self.0.0.into_raw_fd()
                    }
                }
                impl FromRawFd for $name {
                    unsafe fn from_raw_fd(fd: RawFd) -> $name {
                        $name(Socket(unsafe { OwnedFd::from_raw_fd(fd) }))
                    }
                }
                impl AsFd for $name {
                    fn as_fd(&self) -> BorrowedFd<'_> {
                        self.0.0.as_fd()
                    }
                }
                impl From<OwnedFd> for $name {
                    fn from(fd: OwnedFd) -> $name {
                        $name(Socket(fd))
                    }
                }
                impl From<$name> for OwnedFd {
                    fn from(socket: $name) -> OwnedFd {
                        socket.0.0
                    }
                }
            };
            #[cfg(windows)]
            const _: () = {
                use crate::os::windows::io::*;
                impl AsRawSocket for $name {
                    fn as_raw_socket(&self) -> RawSocket {
                        self.0.0.as_raw_socket()
                    }
                }
                impl IntoRawSocket for $name {
                    fn into_raw_socket(self) -> RawSocket {
                        self.0.0.into_raw_socket()
                    }
                }
                impl FromRawSocket for $name {
                    unsafe fn from_raw_socket(socket: RawSocket) -> $name {
                        $name(Socket(unsafe { OwnedSocket::from_raw_socket(socket) }))
                    }
                }
                impl AsSocket for $name {
                    fn as_socket(&self) -> BorrowedSocket<'_> {
                        self.0.0.as_socket()
                    }
                }
                impl From<OwnedSocket> for $name {
                    fn from(socket: OwnedSocket) -> $name {
                        $name(Socket(socket))
                    }
                }
                impl From<$name> for OwnedSocket {
                    fn from(socket: $name) -> OwnedSocket {
                        socket.0.0
                    }
                }
            };
        )* };
    }
    pub(crate) use __sockets;
    __sockets! { TcpStream TcpListener UdpSocket }

    macro_rules! __timeouts {
        ($($name:ident)*) => { $(
            impl $name {
                pub fn set_read_timeout(&self, dur: Option<Duration>) -> io::Result<()> {
                    self.0.set_timeout(dur, c::SO_RCVTIMEO)
                }
                pub fn set_write_timeout(&self, dur: Option<Duration>) -> io::Result<()> {
                    self.0.set_timeout(dur, c::SO_SNDTIMEO)
                }
                pub fn read_timeout(&self) -> io::Result<Option<Duration>> {
                    self.0.timeout(c::SO_RCVTIMEO)
                }
                pub fn write_timeout(&self) -> io::Result<Option<Duration>> {
                    self.0.timeout(c::SO_SNDTIMEO)
                }
            }
        )* };
    }
    pub(crate) use __timeouts;
    __timeouts! { TcpStream UdpSocket }

    macro_rules! __streams {
        ($($name:ident)*) => { $(
            impl Read for &$name {
                fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                    self.0.receive(buf, 0)
                }
                fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
                    self.0.read_vectored(bufs)
                }
                fn is_read_vectored(&self) -> bool {
                    true
                }
            }
            impl Read for $name {
                fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                    self.0.receive(buf, 0)
                }
                fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
                    self.0.read_vectored(bufs)
                }
                fn is_read_vectored(&self) -> bool {
                    true
                }
            }
            impl Write for &$name {
                fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                    self.0.write(buf)
                }
                fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
                    self.0.write_vectored(bufs)
                }
                fn is_write_vectored(&self) -> bool {
                    true
                }
                fn flush(&mut self) -> io::Result<()> {
                    Ok(())
                }
            }
            impl Write for $name {
                fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                    self.0.write(buf)
                }
                fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
                    self.0.write_vectored(bufs)
                }
                fn is_write_vectored(&self) -> bool {
                    true
                }
                fn flush(&mut self) -> io::Result<()> {
                    Ok(())
                }
            }
        )* };
    }
    pub(crate) use __streams;
    __streams! { TcpStream }

    macro_rules! internet {
        ($($name:ident $has_peer:literal)*) => { $(
            impl $name {
                pub fn local_addr(&self) -> io::Result<SocketAddr> {
                    self.0.address(false)
                }
                pub fn set_ttl(&self, ttl: u32) -> io::Result<()> {
                    self.0.set(c::IPPROTO_IP, c::IP_TTL, ttl)
                }
                pub fn ttl(&self) -> io::Result<u32> {
                    self.0.get(c::IPPROTO_IP, c::IP_TTL)
                }
            }
            impl fmt::Debug for $name {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    self.0.show(stringify!($name), $has_peer, f)
                }
            }
        )* };
    }
    internet! { TcpStream true TcpListener false UdpSocket false }

    impl TcpStream {
        pub fn connect<A: ToSocketAddrs>(addr: A) -> io::Result<TcpStream> {
            sys::start();
            each_address(addr, |addr| {
                let socket = Socket::new(family_of(addr), c::SOCK_STREAM)?;
                let (addr, len) = Storage::of(addr);
                socket.connect(&addr, len)?;
                Ok(TcpStream(socket))
            })
        }
        pub fn connect_timeout(addr: &SocketAddr, timeout: Duration) -> io::Result<TcpStream> {
            sys::start();
            let socket = Socket::new(family_of(addr), c::SOCK_STREAM)?;
            let (addr, len) = Storage::of(addr);
            socket.connect_timeout(&addr, len, timeout)?;
            Ok(TcpStream(socket))
        }
        pub fn peer_addr(&self) -> io::Result<SocketAddr> {
            self.0.address(true)
        }
        pub fn shutdown(&self, how: Shutdown) -> io::Result<()> {
            self.0.shutdown(how)
        }
        pub fn peek(&self, buf: &mut [u8]) -> io::Result<usize> {
            self.0.receive(buf, c::MSG_PEEK)
        }
        pub fn set_nodelay(&self, nodelay: bool) -> io::Result<()> {
            self.0.set_flag(c::IPPROTO_TCP, c::TCP_NODELAY, nodelay)
        }
        pub fn nodelay(&self) -> io::Result<bool> {
            self.0.flag(c::IPPROTO_TCP, c::TCP_NODELAY)
        }
        #[unstable(feature = "tcp_keepalive")]
        pub fn set_keepalive(&self, keepalive: bool) -> io::Result<()> {
            self.0.set_flag(c::SOL_SOCKET, c::SO_KEEPALIVE, keepalive)
        }
        #[unstable(feature = "tcp_keepalive")]
        pub fn keepalive(&self) -> io::Result<bool> {
            self.0.flag(c::SOL_SOCKET, c::SO_KEEPALIVE)
        }
        #[unstable(feature = "tcp_linger")]
        pub fn set_linger(&self, linger: Option<Duration>) -> io::Result<()> {
            let seconds = linger.unwrap_or_default().as_secs();
            let value = sys::Linger {
                is_on: linger.is_some().into(),
                seconds: seconds.try_into().unwrap_or(sys::Seconds::MAX),
            };
            self.0.set(c::SOL_SOCKET, c::SO_LINGER, value)
        }
        #[unstable(feature = "tcp_linger")]
        pub fn linger(&self) -> io::Result<Option<Duration>> {
            let value: sys::Linger = self.0.get(c::SOL_SOCKET, c::SO_LINGER)?;
            Ok((value.is_on != 0).then(|| Duration::from_secs(value.seconds as u64)))
        }
    }

    impl TcpListener {
        pub fn bind<A: ToSocketAddrs>(addr: A) -> io::Result<TcpListener> {
            sys::start();
            each_address(addr, |addr| {
                let socket = Socket::new(family_of(addr), c::SOCK_STREAM)?;
                // On Windows the option lets two sockets share a port.
                #[cfg(unix)]
                socket.set_flag(c::SOL_SOCKET, c::SO_REUSEADDR, true)?;
                let (addr, len) = Storage::of(addr);
                socket.bind(&addr, len)?;
                socket.listen(128)?;
                Ok(TcpListener(socket))
            })
        }
        pub fn accept(&self) -> io::Result<(TcpStream, SocketAddr)> {
            let mut addr = Storage::new();
            let socket = self.0.accept(&mut addr, &mut (Storage::SIZE as Len))?;
            Ok((TcpStream(socket), addr.address()?))
        }
        pub fn incoming(&self) -> Incoming<'_> {
            Incoming { listener: self }
        }
        #[unstable(feature = "tcplistener_into_incoming")]
        pub fn into_incoming(self) -> IntoIncoming {
            IntoIncoming { listener: self }
        }
        #[deprecated(note = "this option can only be set before the socket is bound")]
        pub fn set_only_v6(&self, only_v6: bool) -> io::Result<()> {
            self.0.set_flag(c::IPPROTO_IPV6, c::IPV6_V6ONLY, only_v6)
        }
        #[deprecated(note = "this option can only be set before the socket is bound")]
        pub fn only_v6(&self) -> io::Result<bool> {
            self.0.flag(c::IPPROTO_IPV6, c::IPV6_V6ONLY)
        }
    }

    #[derive(Debug)]
    pub struct Incoming<'a> {
        listener: &'a TcpListener,
    }
    impl Iterator for Incoming<'_> {
        type Item = io::Result<TcpStream>;
        fn next(&mut self) -> Option<io::Result<TcpStream>> {
            Some(self.listener.accept().map(|(stream, _)| stream))
        }
    }
    impl FusedIterator for Incoming<'_> {}

    #[derive(Debug)]
    #[unstable(feature = "tcplistener_into_incoming")]
    pub struct IntoIncoming {
        listener: TcpListener,
    }
    impl Iterator for IntoIncoming {
        type Item = io::Result<TcpStream>;
        fn next(&mut self) -> Option<io::Result<TcpStream>> {
            Some(self.listener.accept().map(|(stream, _)| stream))
        }
    }
    impl FusedIterator for IntoIncoming {}

    macro_rules! flags {
        ($($set:ident $get:ident $level:ident $name:ident;)*) => { $(
            pub fn $set(&self, on: bool) -> io::Result<()> {
                self.0.set_flag(c::$level, c::$name, on)
            }
            pub fn $get(&self) -> io::Result<bool> {
                self.0.flag(c::$level, c::$name)
            }
        )* };
    }

    impl UdpSocket {
        flags! {
            set_broadcast broadcast SOL_SOCKET SO_BROADCAST;
            set_multicast_loop_v4 multicast_loop_v4 IPPROTO_IP IP_MULTICAST_LOOP;
            set_multicast_loop_v6 multicast_loop_v6 IPPROTO_IPV6 IPV6_MULTICAST_LOOP;
        }
        pub fn bind<A: ToSocketAddrs>(addr: A) -> io::Result<UdpSocket> {
            sys::start();
            each_address(addr, |addr| {
                let socket = Socket::new(family_of(addr), c::SOCK_DGRAM)?;
                let (addr, len) = Storage::of(addr);
                socket.bind(&addr, len)?;
                Ok(UdpSocket(socket))
            })
        }
        pub fn connect<A: ToSocketAddrs>(&self, addr: A) -> io::Result<()> {
            each_address(addr, |addr| {
                let (addr, len) = Storage::of(addr);
                self.0.connect(&addr, len)
            })
        }
        pub fn peer_addr(&self) -> io::Result<SocketAddr> {
            self.0.address(true)
        }
        pub fn send(&self, buf: &[u8]) -> io::Result<usize> {
            self.0.send(buf, None)
        }
        pub fn send_to<A: ToSocketAddrs>(&self, buf: &[u8], addr: A) -> io::Result<usize> {
            let message = "no addresses to send data to";
            let none = Error::__const(ErrorKind::InvalidInput, message);
            let (addr, len) = Storage::of(&addr.to_socket_addrs()?.next().ok_or(none)?);
            self.0.send(buf, Some((&addr, len)))
        }
        pub fn recv(&self, buf: &mut [u8]) -> io::Result<usize> {
            self.0.receive(buf, 0)
        }
        pub fn peek(&self, buf: &mut [u8]) -> io::Result<usize> {
            self.0.receive(buf, c::MSG_PEEK)
        }
        pub fn recv_from(&self, buf: &mut [u8]) -> io::Result<(usize, SocketAddr)> {
            self.receive_from(buf, 0)
        }
        pub fn peek_from(&self, buf: &mut [u8]) -> io::Result<(usize, SocketAddr)> {
            self.receive_from(buf, c::MSG_PEEK)
        }
        fn receive_from(&self, buf: &mut [u8], flags: c_int) -> io::Result<(usize, SocketAddr)> {
            let mut addr = Storage::new();
            let len = &mut (Storage::SIZE as Len);
            let count = self.0.receive_from(buf, flags, &mut addr, len)?;
            Ok((count, addr.address()?))
        }
        pub fn set_multicast_ttl_v4(&self, ttl: u32) -> io::Result<()> {
            let ttl = u8::try_from(ttl).map_err(|_| Error::from(ErrorKind::InvalidInput))?;
            self.0.set(c::IPPROTO_IP, c::IP_MULTICAST_TTL, c_int::from(ttl))
        }
        pub fn multicast_ttl_v4(&self) -> io::Result<u32> {
            self.0.get(c::IPPROTO_IP, c::IP_MULTICAST_TTL)
        }
        fn set_member_v4(&self, name: c_int, group: &Ipv4Addr, interface: &Ipv4Addr) -> io::Result<()> {
            let request = [group.octets(), interface.octets()];
            self.0.set(c::IPPROTO_IP, name, request)
        }
        fn set_member_v6(&self, name: c_int, group: &Ipv6Addr, interface: u32) -> io::Result<()> {
            #[repr(C)]
            struct Request {
                group: [u8; 16],
                interface: u32,
            }
            let request = Request { group: group.octets(), interface };
            self.0.set(c::IPPROTO_IPV6, name, request)
        }
        pub fn join_multicast_v4(&self, multiaddr: &Ipv4Addr, interface: &Ipv4Addr) -> io::Result<()> {
            self.set_member_v4(c::IP_ADD_MEMBERSHIP, multiaddr, interface)
        }
        pub fn leave_multicast_v4(&self, multiaddr: &Ipv4Addr, interface: &Ipv4Addr) -> io::Result<()> {
            self.set_member_v4(c::IP_DROP_MEMBERSHIP, multiaddr, interface)
        }
        pub fn join_multicast_v6(&self, multiaddr: &Ipv6Addr, interface: u32) -> io::Result<()> {
            self.set_member_v6(c::IPV6_ADD_MEMBERSHIP, multiaddr, interface)
        }
        pub fn leave_multicast_v6(&self, multiaddr: &Ipv6Addr, interface: u32) -> io::Result<()> {
            self.set_member_v6(c::IPV6_DROP_MEMBERSHIP, multiaddr, interface)
        }
    }

    #[cfg(target_os = "linux")]
    impl crate::os::linux::net::TcpStreamExt for TcpStream {
        fn set_quickack(&self, quickack: bool) -> io::Result<()> {
            self.0.set_flag(c::IPPROTO_TCP, c::TCP_QUICKACK, quickack)
        }
        fn quickack(&self) -> io::Result<bool> {
            self.0.flag(c::IPPROTO_TCP, c::TCP_QUICKACK)
        }
        fn set_deferaccept(&self, accept: Duration) -> io::Result<()> {
            let seconds = c_int::try_from(accept.as_secs()).unwrap_or(c_int::MAX);
            self.0.set(c::IPPROTO_TCP, c::TCP_DEFER_ACCEPT, seconds)
        }
        fn deferaccept(&self) -> io::Result<Duration> {
            let seconds: c_int = self.0.get(c::IPPROTO_TCP, c::TCP_DEFER_ACCEPT)?;
            Ok(Duration::from_secs(seconds as u64))
        }
    }
}
