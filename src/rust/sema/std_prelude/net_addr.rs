/// Network addresses, their text forms, and what a call can take as an address.
#[cfg(badc_next)]
pub mod __net_addr {
    use crate::cmp::Ordering;
    use crate::fmt::{self, Write};
    use crate::hash::{Hash, Hasher};
    use crate::io::{self, Error, ErrorKind};
    use crate::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, Not};
    use crate::str::FromStr;
    use crate::{iter, option, slice, vec};

    /// Text of at most `N` bytes.
    struct Text<const N: usize> {
        bytes: [u8; N],
        len: usize,
    }

    impl<const N: usize> Write for Text<N> {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            let end = self.len + s.len();
            let Some(place) = self.bytes.get_mut(self.len..end) else {
                return Err(fmt::Error);
            };
            place.copy_from_slice(s.as_bytes());
            self.len = end;
            Ok(())
        }
    }

    /// Writes `text`, which has at most `N` bytes, with the width and the precision of `f`.
    fn show<const N: usize>(f: &mut fmt::Formatter<'_>, text: fmt::Arguments<'_>) -> fmt::Result {
        if f.width().is_none() && f.precision().is_none() {
            return f.write_fmt(text);
        }
        let mut whole = Text::<N> { bytes: [0; N], len: 0 };
        whole.write_fmt(text)?;
        // SAFETY: only strings were written.
        f.pad(unsafe { crate::str::from_utf8_unchecked(&whole.bytes[..whole.len]) })
    }

    #[derive(Copy, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub enum IpAddr {
        V4(Ipv4Addr),
        V6(Ipv6Addr),
    }

    #[derive(Copy, Clone, PartialEq, Eq)]
    pub struct Ipv4Addr {
        octets: [u8; 4],
    }

    #[derive(Copy, Clone, PartialEq, Eq)]
    pub struct Ipv6Addr {
        octets: [u8; 16],
    }

    macro_rules! operators {
        ($Ip:ident $($Op:ident $op:ident $Assign:ident $assign:ident $sign:tt;)*) => {
            const impl Not for $Ip {
                type Output = $Ip;
                fn not(self) -> $Ip {
                    $Ip::from_bits(!self.to_bits())
                }
            }
            const impl Not for &$Ip {
                type Output = $Ip;
                fn not(self) -> $Ip {
                    !*self
                }
            }
            $(
                const impl $Op for $Ip {
                    type Output = $Ip;
                    fn $op(self, other: $Ip) -> $Ip {
                        $Ip::from_bits(self.to_bits() $sign other.to_bits())
                    }
                }
                const impl $Op<&$Ip> for $Ip {
                    type Output = $Ip;
                    fn $op(self, other: &$Ip) -> $Ip {
                        self $sign *other
                    }
                }
                const impl $Op<$Ip> for &$Ip {
                    type Output = $Ip;
                    fn $op(self, other: $Ip) -> $Ip {
                        *self $sign other
                    }
                }
                const impl $Op<&$Ip> for &$Ip {
                    type Output = $Ip;
                    fn $op(self, other: &$Ip) -> $Ip {
                        *self $sign *other
                    }
                }
                const impl $Assign for $Ip {
                    fn $assign(&mut self, other: $Ip) {
                        *self = *self $sign other;
                    }
                }
                const impl $Assign<&$Ip> for $Ip {
                    fn $assign(&mut self, other: &$Ip) {
                        *self = *self $sign *other;
                    }
                }
            )*
        };
    }

    macro_rules! addresses {
        ($($Ip:ident $V:ident $Other:ident $order:ident $bits:ident $n:literal;)*) => { $(
            impl $Ip {
                pub const BITS: u32 = $n * 8;
                pub const fn to_bits(self) -> $bits {
                    $bits::from_be_bytes(self.octets)
                }
                pub const fn from_bits(bits: $bits) -> $Ip {
                    $Ip { octets: bits.to_be_bytes() }
                }
                pub const fn octets(&self) -> [u8; $n] {
                    self.octets
                }
                pub const fn from_octets(octets: [u8; $n]) -> $Ip {
                    $Ip { octets }
                }
                pub const fn as_octets(&self) -> &[u8; $n] {
                    &self.octets
                }
                pub const fn is_unspecified(&self) -> bool {
                    self.to_bits() == 0
                }
            }
            impl Hash for $Ip {
                fn hash<H: Hasher>(&self, state: &mut H) {
                    $bits::from_ne_bytes(self.octets).hash(state);
                }
            }
            const impl Ord for $Ip {
                fn cmp(&self, other: &$Ip) -> Ordering {
                    self.to_bits().cmp(&other.to_bits())
                }
            }
            const impl PartialOrd for $Ip {
                fn partial_cmp(&self, other: &$Ip) -> Option<Ordering> {
                    Some(self.cmp(other))
                }
            }
            impl PartialEq<$Ip> for IpAddr {
                fn eq(&self, other: &$Ip) -> bool {
                    matches!(self, IpAddr::$V(ip) if ip == other)
                }
            }
            impl PartialEq<IpAddr> for $Ip {
                fn eq(&self, other: &IpAddr) -> bool {
                    other == self
                }
            }
            impl PartialOrd<$Ip> for IpAddr {
                fn partial_cmp(&self, other: &$Ip) -> Option<Ordering> {
                    match self {
                        IpAddr::$V(ip) => ip.partial_cmp(other),
                        IpAddr::$Other(_) => Some(Ordering::$order),
                    }
                }
            }
            impl PartialOrd<IpAddr> for $Ip {
                fn partial_cmp(&self, other: &IpAddr) -> Option<Ordering> {
                    other.partial_cmp(self).map(Ordering::reverse)
                }
            }
            const impl From<$Ip> for IpAddr {
                fn from(ip: $Ip) -> IpAddr {
                    IpAddr::$V(ip)
                }
            }
            const impl From<$Ip> for $bits {
                fn from(ip: $Ip) -> $bits {
                    ip.to_bits()
                }
            }
            const impl From<$bits> for $Ip {
                fn from(bits: $bits) -> $Ip {
                    $Ip::from_bits(bits)
                }
            }
            const impl From<[u8; $n]> for $Ip {
                fn from(octets: [u8; $n]) -> $Ip {
                    $Ip { octets }
                }
            }
            const impl From<[u8; $n]> for IpAddr {
                fn from(octets: [u8; $n]) -> IpAddr {
                    IpAddr::$V($Ip { octets })
                }
            }
            operators! { $Ip
                BitAnd bitand BitAndAssign bitand_assign &;
                BitOr bitor BitOrAssign bitor_assign |;
            }
        )* };
    }
    addresses! {
        Ipv4Addr V4 V6 Greater u32 4;
        Ipv6Addr V6 V4 Less u128 16;
    }

    macro_rules! of_either {
        ($($(#[$attr:meta])* $name:ident)*) => { $(
            $(#[$attr])*
            pub const fn $name(&self) -> bool {
                match self {
                    IpAddr::V4(ip) => ip.$name(),
                    IpAddr::V6(ip) => ip.$name(),
                }
            }
        )* };
    }

    impl IpAddr {
        of_either! {
            is_unspecified
            is_loopback
            is_multicast
            #[unstable(feature = "ip")] is_global
            #[unstable(feature = "ip")] is_documentation
            #[unstable(feature = "ip")] is_benchmarking
        }
        #[unstable(feature = "unspecified_from")]
        pub const fn unspecified_from(this: IpAddr) -> IpAddr {
            match this {
                IpAddr::V4(_) => IpAddr::V4(Ipv4Addr::UNSPECIFIED),
                IpAddr::V6(_) => IpAddr::V6(Ipv6Addr::UNSPECIFIED),
            }
        }
        pub const fn is_ipv4(&self) -> bool {
            matches!(self, IpAddr::V4(_))
        }
        pub const fn is_ipv6(&self) -> bool {
            matches!(self, IpAddr::V6(_))
        }
        pub const fn to_canonical(&self) -> IpAddr {
            match self {
                IpAddr::V4(_) => *self,
                IpAddr::V6(ip) => ip.to_canonical(),
            }
        }
        #[unstable(feature = "ip_as_octets")]
        pub const fn as_octets(&self) -> &[u8] {
            match self {
                IpAddr::V4(ip) => &ip.octets,
                IpAddr::V6(ip) => &ip.octets,
            }
        }
    }

    impl Ipv4Addr {
        pub const LOCALHOST: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 1);
        #[doc(alias = "INADDR_ANY")]
        pub const UNSPECIFIED: Ipv4Addr = Ipv4Addr::new(0, 0, 0, 0);
        pub const BROADCAST: Ipv4Addr = Ipv4Addr::new(255, 255, 255, 255);

        pub const fn new(a: u8, b: u8, c: u8, d: u8) -> Ipv4Addr {
            Ipv4Addr { octets: [a, b, c, d] }
        }
        pub const fn is_loopback(&self) -> bool {
            self.octets[0] == 127
        }
        pub const fn is_private(&self) -> bool {
            matches!(self.octets, [10, ..] | [172, 16..=31, ..] | [192, 168, ..])
        }
        pub const fn is_link_local(&self) -> bool {
            matches!(self.octets, [169, 254, ..])
        }
        pub const fn is_multicast(&self) -> bool {
            matches!(self.octets, [224..=239, ..])
        }
        pub const fn is_broadcast(&self) -> bool {
            self.to_bits() == u32::MAX
        }
        pub const fn is_documentation(&self) -> bool {
            matches!(self.octets, [192, 0, 2, _] | [198, 51, 100, _] | [203, 0, 113, _])
        }
        #[unstable(feature = "ip")]
        pub const fn is_shared(&self) -> bool {
            matches!(self.octets, [100, 64..=127, ..])
        }
        #[unstable(feature = "ip")]
        pub const fn is_benchmarking(&self) -> bool {
            matches!(self.octets, [198, 18 | 19, ..])
        }
        #[unstable(feature = "ip")]
        pub const fn is_reserved(&self) -> bool {
            self.octets[0] >= 240 && !self.is_broadcast()
        }
        #[unstable(feature = "ip")]
        pub const fn is_global(&self) -> bool {
            // Of 192.0.0.0/24 only the two addresses for service discovery are global.
            let is_assigned = match self.octets {
                [192, 0, 0, last] => last != 9 && last != 10,
                [0, ..] => true,
                _ => false,
            };
            !(is_assigned
                || self.is_private()
                || self.is_shared()
                || self.is_loopback()
                || self.is_link_local()
                || self.is_documentation()
                || self.is_benchmarking()
                || self.is_reserved()
                || self.is_broadcast())
        }
        pub const fn to_ipv6_compatible(&self) -> Ipv6Addr {
            Ipv6Addr::from_bits(self.to_bits() as u128)
        }
        pub const fn to_ipv6_mapped(&self) -> Ipv6Addr {
            Ipv6Addr::from_bits(0xffff << 32 | self.to_bits() as u128)
        }
    }

    impl Ipv6Addr {
        pub const LOCALHOST: Ipv6Addr = Ipv6Addr::from_bits(1);
        pub const UNSPECIFIED: Ipv6Addr = Ipv6Addr::from_bits(0);

        pub const fn new(a: u16, b: u16, c: u16, d: u16, e: u16, f: u16, g: u16, h: u16) -> Ipv6Addr {
            Ipv6Addr::from_segments([a, b, c, d, e, f, g, h])
        }
        pub const fn segments(&self) -> [u16; 8] {
            let bits = self.to_bits();
            let mut segments = [0; 8];
            let mut i = 0;
            while i < 8 {
                segments[i] = (bits >> (112 - 16 * i)) as u16;
                i += 1;
            }
            segments
        }
        pub const fn from_segments(segments: [u16; 8]) -> Ipv6Addr {
            let mut bits = 0;
            let mut i = 0;
            while i < 8 {
                bits = bits << 16 | segments[i] as u128;
                i += 1;
            }
            Ipv6Addr::from_bits(bits)
        }
        pub const fn is_loopback(&self) -> bool {
            self.to_bits() == 1
        }
        pub const fn is_unique_local(&self) -> bool {
            self.octets[0] & 0xfe == 0xfc
        }
        pub const fn is_unicast_link_local(&self) -> bool {
            self.segments()[0] & 0xffc0 == 0xfe80
        }
        pub const fn is_multicast(&self) -> bool {
            self.octets[0] == 0xff
        }
        #[unstable(feature = "ip")]
        pub const fn is_unicast(&self) -> bool {
            !self.is_multicast()
        }
        #[unstable(feature = "ip")]
        pub const fn is_documentation(&self) -> bool {
            matches!(self.segments(), [0x2001, 0xdb8, ..] | [0x3fff, 0..=0x0fff, ..])
        }
        #[unstable(feature = "ip")]
        pub const fn is_benchmarking(&self) -> bool {
            matches!(self.segments(), [0x2001, 2, 0, ..])
        }
        #[unstable(feature = "ip")]
        pub const fn is_global(&self) -> bool {
            let is_assigned = match self.segments() {
                [0, 0, 0, 0, 0, 0xffff, ..]
                | [0x64, 0xff9b, 1, ..]
                | [0x100, 0, 0, 0, ..]
                | [0x2002, ..]
                | [0x5f00, ..] => true,
                // The addresses of protocols, with those among them that are global.
                [0x2001, 1, 0, 0, 0, 0, 0, 1 | 2]
                | [0x2001, 3, ..]
                | [0x2001, 4, 0x112, ..]
                | [0x2001, 0x20..=0x3f, ..] => false,
                [0x2001, 0..=0x1ff, ..] => true,
                _ => false,
            };
            !(is_assigned
                || self.is_unspecified()
                || self.is_loopback()
                || self.is_documentation()
                || self.is_unique_local()
                || self.is_unicast_link_local())
        }
        #[unstable(feature = "ip")]
        pub const fn is_unicast_global(&self) -> bool {
            self.is_unicast()
                && !self.is_loopback()
                && !self.is_unicast_link_local()
                && !self.is_unique_local()
                && !self.is_unspecified()
                && !self.is_documentation()
                && !self.is_benchmarking()
        }
        #[unstable(feature = "ip")]
        pub const fn multicast_scope(&self) -> Option<Ipv6MulticastScope> {
            use Ipv6MulticastScope::*;
            const SCOPES: [Ipv6MulticastScope; 16] = [
                Reserved0,
                InterfaceLocal,
                LinkLocal,
                RealmLocal,
                AdminLocal,
                SiteLocal,
                Unassigned6,
                Unassigned7,
                OrganizationLocal,
                Unassigned9,
                UnassignedA,
                UnassignedB,
                UnassignedC,
                UnassignedD,
                Global,
                ReservedF,
            ];
            match self.is_multicast() {
                true => Some(SCOPES[(self.octets[1] & 15) as usize]),
                false => None,
            }
        }
        #[unstable(feature = "ip")]
        pub const fn is_ipv4_mapped(&self) -> bool {
            self.to_bits() >> 32 == 0xffff
        }
        pub const fn to_ipv4_mapped(&self) -> Option<Ipv4Addr> {
            match self.is_ipv4_mapped() {
                true => Some(Ipv4Addr::from_bits(self.to_bits() as u32)),
                false => None,
            }
        }
        pub const fn to_ipv4(&self) -> Option<Ipv4Addr> {
            match self.to_bits() >> 32 {
                0 | 0xffff => Some(Ipv4Addr::from_bits(self.to_bits() as u32)),
                _ => None,
            }
        }
        pub const fn to_canonical(&self) -> IpAddr {
            match self.to_ipv4_mapped() {
                Some(ip) => IpAddr::V4(ip),
                None => IpAddr::V6(*self),
            }
        }
    }

    const impl From<[u16; 8]> for Ipv6Addr {
        fn from(segments: [u16; 8]) -> Ipv6Addr {
            Ipv6Addr::from_segments(segments)
        }
    }
    const impl From<[u16; 8]> for IpAddr {
        fn from(segments: [u16; 8]) -> IpAddr {
            IpAddr::V6(Ipv6Addr::from_segments(segments))
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
    #[non_exhaustive]
    pub enum Ipv6MulticastScope {
        Reserved0,
        InterfaceLocal,
        LinkLocal,
        RealmLocal,
        AdminLocal,
        SiteLocal,
        Unassigned6,
        Unassigned7,
        OrganizationLocal,
        Unassigned9,
        UnassignedA,
        UnassignedB,
        UnassignedC,
        UnassignedD,
        Global,
        ReservedF,
    }

    impl fmt::Display for Ipv4Addr {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let [a, b, c, d] = self.octets;
            show::<15>(f, format_args!("{a}.{b}.{c}.{d}"))
        }
    }

    /// Groups of an IPv6 address with colons between them.
    struct Groups<'a>(&'a [u16]);

    impl fmt::Display for Groups<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            for (i, group) in self.0.iter().enumerate() {
                if i > 0 {
                    f.write_char(':')?;
                }
                write!(f, "{group:x}")?;
            }
            Ok(())
        }
    }

    impl fmt::Display for Ipv6Addr {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            const LONGEST: usize = 39;
            if let Some(ip) = self.to_ipv4_mapped() {
                return show::<LONGEST>(f, format_args!("::ffff:{ip}"));
            }
            let all = self.segments();
            // The first of the longest runs of zeros.
            let (mut start, mut len, mut i) = (0, 0, 0);
            while i < all.len() {
                let run = all[i..].iter().take_while(|s| **s == 0).count();
                if run > len {
                    (start, len) = (i, run);
                }
                i += run.max(1);
            }
            if len < 2 {
                return show::<LONGEST>(f, format_args!("{}", Groups(&all)));
            }
            let (head, tail) = (Groups(&all[..start]), Groups(&all[start + len..]));
            show::<LONGEST>(f, format_args!("{head}::{tail}"))
        }
    }

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum SocketAddr {
        V4(SocketAddrV4),
        V6(SocketAddrV6),
    }

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct SocketAddrV4 {
        ip: Ipv4Addr,
        port: u16,
    }

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct SocketAddrV6 {
        ip: Ipv6Addr,
        port: u16,
        flowinfo: u32,
        scope_id: u32,
    }

    impl SocketAddr {
        pub const fn new(ip: IpAddr, port: u16) -> SocketAddr {
            match ip {
                IpAddr::V4(ip) => SocketAddr::V4(SocketAddrV4::new(ip, port)),
                IpAddr::V6(ip) => SocketAddr::V6(SocketAddrV6::new(ip, port, 0, 0)),
            }
        }
        pub const fn ip(&self) -> IpAddr {
            match self {
                SocketAddr::V4(a) => IpAddr::V4(a.ip),
                SocketAddr::V6(a) => IpAddr::V6(a.ip),
            }
        }
        pub const fn set_ip(&mut self, ip: IpAddr) {
            *self = SocketAddr::new(ip, self.port());
        }
        pub const fn port(&self) -> u16 {
            match self {
                SocketAddr::V4(a) => a.port,
                SocketAddr::V6(a) => a.port,
            }
        }
        pub const fn set_port(&mut self, port: u16) {
            match self {
                SocketAddr::V4(a) => a.port = port,
                SocketAddr::V6(a) => a.port = port,
            }
        }
        pub const fn is_ipv4(&self) -> bool {
            matches!(self, SocketAddr::V4(_))
        }
        pub const fn is_ipv6(&self) -> bool {
            matches!(self, SocketAddr::V6(_))
        }
    }

    macro_rules! parts {
        ($($Addr:ident $Ip:ident)*) => { $(
            impl $Addr {
                pub const fn ip(&self) -> &$Ip {
                    &self.ip
                }
                pub const fn set_ip(&mut self, ip: $Ip) {
                    self.ip = ip;
                }
                pub const fn port(&self) -> u16 {
                    self.port
                }
                pub const fn set_port(&mut self, port: u16) {
                    self.port = port;
                }
            }
        )* };
    }
    parts! { SocketAddrV4 Ipv4Addr SocketAddrV6 Ipv6Addr }

    impl SocketAddrV4 {
        pub const fn new(ip: Ipv4Addr, port: u16) -> SocketAddrV4 {
            SocketAddrV4 { ip, port }
        }
    }

    impl SocketAddrV6 {
        pub const fn new(ip: Ipv6Addr, port: u16, flowinfo: u32, scope_id: u32) -> SocketAddrV6 {
            SocketAddrV6 { ip, port, flowinfo, scope_id }
        }
        pub const fn flowinfo(&self) -> u32 {
            self.flowinfo
        }
        pub const fn set_flowinfo(&mut self, flowinfo: u32) {
            self.flowinfo = flowinfo;
        }
        pub const fn scope_id(&self) -> u32 {
            self.scope_id
        }
        pub const fn set_scope_id(&mut self, scope_id: u32) {
            self.scope_id = scope_id;
        }
    }

    const impl From<SocketAddrV4> for SocketAddr {
        fn from(addr: SocketAddrV4) -> SocketAddr {
            SocketAddr::V4(addr)
        }
    }
    const impl From<SocketAddrV6> for SocketAddr {
        fn from(addr: SocketAddrV6) -> SocketAddr {
            SocketAddr::V6(addr)
        }
    }
    impl<I: Into<IpAddr>> From<(I, u16)> for SocketAddr {
        fn from((ip, port): (I, u16)) -> SocketAddr {
            SocketAddr::new(ip.into(), port)
        }
    }

    impl fmt::Display for SocketAddrV4 {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            show::<21>(f, format_args!("{}:{}", self.ip, self.port))
        }
    }
    impl fmt::Display for SocketAddrV6 {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            const LONGEST: usize = 58;
            let SocketAddrV6 { ip, port, scope_id, .. } = self;
            match scope_id {
                0 => show::<LONGEST>(f, format_args!("[{ip}]:{port}")),
                _ => show::<LONGEST>(f, format_args!("[{ip}%{scope_id}]:{port}")),
            }
        }
    }

    macro_rules! shown {
        ($($Either:ident)*; $($Addr:ident)*) => {
            $(
                impl fmt::Display for $Either {
                    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                        match self {
                            $Either::V4(a) => a.fmt(f),
                            $Either::V6(a) => a.fmt(f),
                        }
                    }
                }
            )*
            $(
                impl fmt::Debug for $Addr {
                    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                        fmt::Display::fmt(self, f)
                    }
                }
            )*
        };
    }
    shown! { IpAddr SocketAddr; IpAddr Ipv4Addr Ipv6Addr SocketAddr SocketAddrV4 SocketAddrV6 }

    /// Reads addresses. A reader that finds nothing leaves the position as it is.
    struct Parser<'a> {
        rest: &'a [u8],
    }

    impl<'a> Parser<'a> {
        fn whole<T>(
            text: &'a [u8],
            kind: AddrKind,
            read: impl FnOnce(&mut Self) -> Option<T>,
        ) -> Result<T, AddrParseError> {
            let mut parser = Parser { rest: text };
            let found = read(&mut parser);
            found.filter(|_| parser.rest.is_empty()).ok_or(AddrParseError(kind))
        }

        fn attempt<T>(&mut self, read: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
            let start = self.rest;
            let found = read(self);
            if found.is_none() {
                self.rest = start;
            }
            found
        }

        fn byte(&mut self, expected: u8) -> Option<()> {
            self.rest = self.rest.strip_prefix(&[expected])?;
            Some(())
        }

        /// The part number `index`, which a separator precedes unless it is the first.
        fn part<T>(
            &mut self,
            separator: u8,
            index: usize,
            read: impl FnOnce(&mut Self) -> Option<T>,
        ) -> Option<T> {
            self.attempt(|p| {
                if index > 0 {
                    p.byte(separator)?;
                }
                read(p)
            })
        }

        /// A number of at most `digits` digits, without zeros in front unless `padded`.
        fn number(&mut self, radix: u32, digits: usize, max: u32, padded: bool) -> Option<u32> {
            let digit = |b: &u8| char::from(*b).to_digit(radix);
            let count = self.rest.iter().take_while(|b| digit(b).is_some()).count();
            let (number, rest) = self.rest.split_at(count);
            if count == 0 || count > digits || !padded && count > 1 && number[0] == b'0' {
                return None;
            }
            let mut n = 0u32;
            for b in number {
                n = n.checked_mul(radix)?.checked_add(digit(b)?)?;
            }
            self.rest = rest;
            (n <= max).then_some(n)
        }

        fn ipv4(&mut self) -> Option<Ipv4Addr> {
            self.attempt(|p| {
                let mut octets = [0; 4];
                for (i, octet) in octets.iter_mut().enumerate() {
                    *octet = p.part(b'.', i, |p| p.number(10, 3, 255, false))? as u8;
                }
                Some(Ipv4Addr { octets })
            })
        }

        /// Reads groups up to the first that is missing. Returns their number, and whether an
        /// IPv4 address is the last two.
        fn groups(&mut self, groups: &mut [u16]) -> (usize, bool) {
            for i in 0..groups.len() {
                if i + 1 < groups.len()
                    && let Some(ip) = self.part(b':', i, Self::ipv4)
                {
                    let bits = ip.to_bits();
                    groups[i] = (bits >> 16) as u16;
                    groups[i + 1] = bits as u16;
                    return (i + 2, true);
                }
                match self.part(b':', i, |p| p.number(16, 4, 0xffff, true)) {
                    Some(group) => groups[i] = group as u16,
                    None => return (i, false),
                }
            }
            (groups.len(), false)
        }

        fn ipv6(&mut self) -> Option<Ipv6Addr> {
            self.attempt(|p| {
                let mut all = [0; 8];
                let (head, has_ipv4) = p.groups(&mut all);
                if head == 8 {
                    return Some(all.into());
                }
                // An IPv4 address is only at the end.
                if has_ipv4 {
                    return None;
                }
                p.byte(b':')?;
                p.byte(b':')?;
                // `::` stands for at least one group.
                let mut tail = [0; 7];
                let (count, _) = p.groups(&mut tail[..7 - head]);
                all[8 - count..].copy_from_slice(&tail[..count]);
                Some(all.into())
            })
        }

        fn ip(&mut self) -> Option<IpAddr> {
            let ipv4 = self.ipv4().map(IpAddr::V4);
            ipv4.or_else(|| self.ipv6().map(IpAddr::V6))
        }

        fn port(&mut self) -> Option<u16> {
            self.byte(b':')?;
            Some(self.number(10, usize::MAX, 0xffff, true)? as u16)
        }

        fn socket_v4(&mut self) -> Option<SocketAddrV4> {
            self.attempt(|p| Some(SocketAddrV4::new(p.ipv4()?, p.port()?)))
        }

        fn socket_v6(&mut self) -> Option<SocketAddrV6> {
            self.attempt(|p| {
                p.byte(b'[')?;
                let ip = p.ipv6()?;
                let scope = p.attempt(|p| {
                    p.byte(b'%')?;
                    p.number(10, usize::MAX, u32::MAX, true)
                });
                p.byte(b']')?;
                Some(SocketAddrV6::new(ip, p.port()?, 0, scope.unwrap_or(0)))
            })
        }

        fn socket(&mut self) -> Option<SocketAddr> {
            let v4 = self.socket_v4().map(SocketAddr::V4);
            v4.or_else(|| self.socket_v6().map(SocketAddr::V6))
        }
    }

    macro_rules! parsed {
        ($($Addr:ident $Kind:ident $read:ident $what:literal;)*) => {
            #[derive(Debug, Clone, PartialEq, Eq)]
            enum AddrKind {
                $($Kind),*
            }

            impl fmt::Display for AddrParseError {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.write_str(match self.0 {
                        $(AddrKind::$Kind => concat!("invalid ", $what, " syntax"),)*
                    })
                }
            }

            $(
                impl $Addr {
                    #[unstable(feature = "addr_parse_ascii")]
                    pub fn parse_ascii(text: &[u8]) -> Result<$Addr, AddrParseError> {
                        Parser::whole(text, AddrKind::$Kind, Parser::$read)
                    }
                }
                impl FromStr for $Addr {
                    type Err = AddrParseError;
                    fn from_str(text: &str) -> Result<$Addr, AddrParseError> {
                        $Addr::parse_ascii(text.as_bytes())
                    }
                }
            )*
        };
    }
    parsed! {
        IpAddr Ip ip "IP address";
        Ipv4Addr Ipv4 ipv4 "IPv4 address";
        Ipv6Addr Ipv6 ipv6 "IPv6 address";
        SocketAddr Socket socket "socket address";
        SocketAddrV4 SocketV4 socket_v4 "IPv4 socket address";
        SocketAddrV6 SocketV6 socket_v6 "IPv6 socket address";
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct AddrParseError(AddrKind);

    impl crate::error::Error for AddrParseError {}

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
            super::net::__lookup(host, port).map(Vec::into_iter)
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
            super::net::__lookup(host, port).map(Vec::into_iter)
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
