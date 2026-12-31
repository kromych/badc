/// What a call can take as an address.
#[cfg(any(unix, windows))]
mod __net_resolve {
    use crate::__net_addr::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6};
    use crate::io::{self, Error, ErrorKind};
    use crate::{iter, option, slice, vec};

    pub trait ToSocketAddrs {
        type Iter: Iterator<Item = SocketAddr>;
        fn to_socket_addrs(&self) -> io::Result<Self::Iter>;
    }

    macro_rules! one_address {
        ($($t:ty,)*) => { $(
            impl ToSocketAddrs for $t {
                type Iter = option::IntoIter<SocketAddr>;
                fn to_socket_addrs(&self) -> io::Result<option::IntoIter<SocketAddr>> {
                    Ok(Some(SocketAddr::from(*self)).into_iter())
                }
            }
        )* };
    }
    one_address! {
        SocketAddr, SocketAddrV4, SocketAddrV6, (IpAddr, u16), (Ipv4Addr, u16), (Ipv6Addr, u16),
    }

    impl ToSocketAddrs for (&str, u16) {
        type Iter = vec::IntoIter<SocketAddr>;
        fn to_socket_addrs(&self) -> io::Result<vec::IntoIter<SocketAddr>> {
            let (host, port) = *self;
            if let Ok(ip) = host.parse::<IpAddr>() {
                return Ok(vec![SocketAddr::new(ip, port)].into_iter());
            }
            crate::net::__lookup(host, port).map(Vec::into_iter)
        }
    }
    impl ToSocketAddrs for (String, u16) {
        type Iter = vec::IntoIter<SocketAddr>;
        fn to_socket_addrs(&self) -> io::Result<vec::IntoIter<SocketAddr>> {
            (&*self.0, self.1).to_socket_addrs()
        }
    }
    impl ToSocketAddrs for str {
        type Iter = vec::IntoIter<SocketAddr>;
        fn to_socket_addrs(&self) -> io::Result<vec::IntoIter<SocketAddr>> {
            if let Ok(addr) = self.parse() {
                return Ok(vec![addr].into_iter());
            }
            let invalid = |message| Error::__const(ErrorKind::InvalidInput, message);
            let parts = self.rsplit_once(':');
            let (host, port) = parts.ok_or(invalid("invalid socket address"))?;
            let port = port.parse::<u16>().map_err(|_| invalid("invalid port value"))?;
            crate::net::__lookup(host, port).map(Vec::into_iter)
        }
    }
    impl ToSocketAddrs for String {
        type Iter = vec::IntoIter<SocketAddr>;
        fn to_socket_addrs(&self) -> io::Result<vec::IntoIter<SocketAddr>> {
            (**self).to_socket_addrs()
        }
    }
    impl<'a> ToSocketAddrs for &'a [SocketAddr] {
        type Iter = iter::Cloned<slice::Iter<'a, SocketAddr>>;
        fn to_socket_addrs(&self) -> io::Result<Self::Iter> {
            Ok(self.iter().cloned())
        }
    }
    impl<T: ToSocketAddrs + ?Sized> ToSocketAddrs for &T {
        type Iter = T::Iter;
        fn to_socket_addrs(&self) -> io::Result<T::Iter> {
            (**self).to_socket_addrs()
        }
    }
}
