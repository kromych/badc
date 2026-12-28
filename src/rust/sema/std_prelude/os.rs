pub mod os {
    pub mod raw {
        pub use crate::ffi::{
            c_char, c_double, c_float, c_int, c_long, c_longlong, c_schar, c_short, c_uchar, c_uint,
            c_ulong, c_ulonglong, c_ushort, c_void,
        };
    }

    #[cfg(has_descriptors)]
    pub mod fd {
        unsafe extern "C" {
            fn close(fd: i32) -> i32;
            #[cfg(unix)]
            fn fcntl(fd: i32, command: i32, ...) -> i32;
        }

        pub type RawFd = i32;

        #[derive(Copy, Clone)]
        #[repr(transparent)]
        #[rustc_layout_scalar_valid_range_end(0xFFFF_FFFE)]
        pub struct BorrowedFd<'fd> {
            fd: RawFd,
            _marker: crate::marker::PhantomData<&'fd ()>,
        }

        impl<'fd> BorrowedFd<'fd> {
            pub const unsafe fn borrow_raw(fd: RawFd) -> BorrowedFd<'fd> {
                BorrowedFd {
                    fd,
                    _marker: crate::marker::PhantomData,
                }
            }
            pub const fn __raw(&self) -> RawFd {
                self.fd
            }
            #[cfg(not(unix))]
            pub fn try_clone_to_owned(&self) -> crate::io::Result<OwnedFd> {
                Err(crate::io::Error::__UNSUPPORTED)
            }
            #[cfg(unix)]
            pub fn try_clone_to_owned(&self) -> crate::io::Result<OwnedFd> {
                const F_DUPFD_CLOEXEC: i32 = if cfg!(target_os = "linux") { 1030 } else { 67 };
                // The first three numbers are for the standard streams.
                let n = unsafe { fcntl(self.fd, F_DUPFD_CLOEXEC, 3) };
                if n < 0 {
                    crate::result::Result::Err(crate::io::Error::last_os_error())
                } else {
                    crate::result::Result::Ok(OwnedFd { fd: n })
                }
            }
        }

        impl<'fd> crate::fmt::Debug for BorrowedFd<'fd> {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                f.debug_struct("BorrowedFd").field("fd", &self.fd).finish()
            }
        }

        #[repr(transparent)]
        #[rustc_layout_scalar_valid_range_end(0xFFFF_FFFE)]
        pub struct OwnedFd {
            fd: RawFd,
        }

        impl OwnedFd {
            pub fn try_clone(&self) -> crate::io::Result<OwnedFd> {
                self.as_fd().try_clone_to_owned()
            }
        }

        impl crate::fmt::Debug for OwnedFd {
            fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                f.debug_struct("OwnedFd").field("fd", &self.fd).finish()
            }
        }

        impl crate::ops::Drop for OwnedFd {
            fn drop(&mut self) {
                if self.fd >= 0 {
                    unsafe { let _ = close(self.fd); }
                }
            }
        }

        pub trait AsRawFd {
            fn as_raw_fd(&self) -> RawFd;
        }
        pub trait IntoRawFd {
            fn into_raw_fd(self) -> RawFd;
        }
        pub trait FromRawFd {
            unsafe fn from_raw_fd(fd: RawFd) -> Self;
        }
        pub trait AsFd {
            fn as_fd(&self) -> BorrowedFd<'_>;
        }

        impl AsRawFd for RawFd {
            fn as_raw_fd(&self) -> RawFd { *self }
        }
        impl IntoRawFd for RawFd {
            fn into_raw_fd(self) -> RawFd { self }
        }
        impl FromRawFd for RawFd {
            unsafe fn from_raw_fd(fd: RawFd) -> RawFd { fd }
        }
        impl<'fd> AsRawFd for BorrowedFd<'fd> {
            fn as_raw_fd(&self) -> RawFd { self.fd }
        }
        impl<'fd> AsFd for BorrowedFd<'fd> {
            fn as_fd(&self) -> BorrowedFd<'_> { *self }
        }
        impl AsRawFd for OwnedFd {
            fn as_raw_fd(&self) -> RawFd { self.fd }
        }
        impl IntoRawFd for OwnedFd {
            fn into_raw_fd(self) -> RawFd {
                let fd = self.fd;
                crate::mem::forget(self);
                fd
            }
        }
        impl FromRawFd for OwnedFd {
            unsafe fn from_raw_fd(fd: RawFd) -> OwnedFd { OwnedFd { fd } }
        }
        impl AsFd for OwnedFd {
            fn as_fd(&self) -> BorrowedFd<'_> {
                unsafe { BorrowedFd::borrow_raw(self.fd) }
            }
        }
        impl<T: AsFd> AsFd for &T {
            fn as_fd(&self) -> BorrowedFd<'_> { (**self).as_fd() }
        }
        impl<T: AsFd> AsFd for &mut T {
            fn as_fd(&self) -> BorrowedFd<'_> { (**self).as_fd() }
        }
        impl<T: AsFd> AsFd for crate::boxed::Box<T> {
            fn as_fd(&self) -> BorrowedFd<'_> { (**self).as_fd() }
        }
        impl<T: AsRawFd> AsRawFd for &T {
            fn as_raw_fd(&self) -> RawFd { (**self).as_raw_fd() }
        }
        impl<T: AsRawFd> AsRawFd for &mut T {
            fn as_raw_fd(&self) -> RawFd { (**self).as_raw_fd() }
        }
    }

    /// The bytes of the strings of systems that do not say what these mean.
    #[cfg(has_descriptors)]
    pub mod __bytes {
        pub trait OsStrExt {
            fn from_bytes(slice: &[u8]) -> &Self;
            fn as_bytes(&self) -> &[u8];
        }
        impl OsStrExt for crate::ffi::OsStr {
            fn from_bytes(slice: &[u8]) -> &crate::ffi::OsStr {
                unsafe {
                    let s = crate::str::from_utf8_unchecked(slice);
                    crate::ffi::OsStr::new(s)
                }
            }
            fn as_bytes(&self) -> &[u8] {
                self.as_encoded_bytes()
            }
        }
        pub trait OsStringExt {
            fn from_vec(vec: crate::vec::Vec<u8>) -> Self;
            fn into_vec(self) -> crate::vec::Vec<u8>;
        }
        impl OsStringExt for crate::ffi::OsString {
            fn from_vec(vec: crate::vec::Vec<u8>) -> crate::ffi::OsString {
                crate::ffi::OsString {
                    inner: unsafe { crate::string::String::from_utf8_unchecked(vec) },
                }
            }
            fn into_vec(self) -> crate::vec::Vec<u8> {
                self.inner.into_bytes()
            }
        }
    }

    #[cfg(target_os = "wasi")]
    pub mod wasi {
        pub mod io {
            pub use crate::os::fd::*;
        }
        pub use super::__bytes as ffi;
        pub mod prelude {
            pub use crate::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, IntoRawFd, OwnedFd, RawFd};
            pub use crate::os::wasi::ffi::{OsStrExt, OsStringExt};
        }
    }

    #[cfg(unix)]
    pub mod unix {
        pub mod io {
            pub use crate::os::fd::*;
        }
        #[allow(non_camel_case_types)]
        pub mod raw {
            pub type uid_t = u32;
            pub type gid_t = u32;
            pub type pid_t = i32;
            #[cfg(target_os = "macos")]
            use crate::os::darwin::raw as platform;
            #[cfg(target_os = "linux")]
            use crate::os::linux::raw as platform;
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            pub use platform::{
                blkcnt_t, blksize_t, dev_t, ino_t, mode_t, nlink_t, off_t, pthread_t, time_t,
            };
        }

        pub mod fs {
            use crate::ffi::{c_char, c_int};
            use crate::fs;
            use crate::io::{self, __cvt, Error, ErrorKind};
            use crate::os::fd::{AsFd, AsRawFd};
            use crate::path::Path;

            unsafe extern "C" {
                #[link_name = "chown"]
                fn c_chown(path: *const c_char, owner: u32, group: u32) -> c_int;
                #[link_name = "fchown"]
                fn c_fchown(fd: c_int, owner: u32, group: u32) -> c_int;
                #[link_name = "lchown"]
                fn c_lchown(path: *const c_char, owner: u32, group: u32) -> c_int;
                #[link_name = "chroot"]
                fn c_chroot(path: *const c_char) -> c_int;
            }

            pub trait FileExt {
                fn read_at(&self, buf: &mut [u8], offset: u64) -> io::Result<usize>;
                fn write_at(&self, buf: &[u8], offset: u64) -> io::Result<usize>;
                fn read_exact_at(&self, mut buf: &mut [u8], mut offset: u64) -> io::Result<()> {
                    while !buf.is_empty() {
                        match self.read_at(buf, offset) {
                            Ok(0) => return Err(Error::READ_EXACT_EOF),
                            Ok(n) => {
                                buf = &mut buf[n..];
                                offset += n as u64;
                            }
                            Err(e) if e.kind() == ErrorKind::Interrupted => {}
                            Err(e) => return Err(e),
                        }
                    }
                    Ok(())
                }
                fn write_all_at(&self, mut buf: &[u8], mut offset: u64) -> io::Result<()> {
                    while !buf.is_empty() {
                        match self.write_at(buf, offset) {
                            Ok(0) => return Err(Error::WRITE_ALL_EOF),
                            Ok(n) => {
                                buf = &buf[n..];
                                offset += n as u64;
                            }
                            Err(e) if e.kind() == ErrorKind::Interrupted => {}
                            Err(e) => return Err(e),
                        }
                    }
                    Ok(())
                }
            }
            pub trait PermissionsExt {
                fn mode(&self) -> u32;
                fn set_mode(&mut self, mode: u32);
                fn from_mode(mode: u32) -> Self;
            }
            pub trait OpenOptionsExt {
                fn mode(&mut self, mode: u32) -> &mut Self;
                fn custom_flags(&mut self, flags: i32) -> &mut Self;
            }
            pub trait MetadataExt {
                fn dev(&self) -> u64;
                fn ino(&self) -> u64;
                fn mode(&self) -> u32;
                fn nlink(&self) -> u64;
                fn uid(&self) -> u32;
                fn gid(&self) -> u32;
                fn rdev(&self) -> u64;
                fn size(&self) -> u64;
                fn atime(&self) -> i64;
                fn atime_nsec(&self) -> i64;
                fn mtime(&self) -> i64;
                fn mtime_nsec(&self) -> i64;
                fn ctime(&self) -> i64;
                fn ctime_nsec(&self) -> i64;
                fn blksize(&self) -> u64;
                fn blocks(&self) -> u64;
            }
            pub trait FileTypeExt {
                fn is_block_device(&self) -> bool;
                fn is_char_device(&self) -> bool;
                fn is_fifo(&self) -> bool;
                fn is_socket(&self) -> bool;
            }
            pub trait DirEntryExt {
                fn ino(&self) -> u64;
            }
            pub trait DirBuilderExt {
                fn mode(&mut self, mode: u32) -> &mut Self;
            }

            pub fn symlink<P: AsRef<Path>, Q: AsRef<Path>>(original: P, link: Q) -> io::Result<()> {
                fs::soft_link(original, link)
            }
            /// An id that is not given stays unchanged.
            fn id(id: Option<u32>) -> u32 { id.unwrap_or(u32::MAX) }
            pub fn chown<P: AsRef<Path>>(dir: P, uid: Option<u32>, gid: Option<u32>) -> io::Result<()> {
                let dir = fs::__c_path(&dir)?;
                __cvt(unsafe { c_chown(dir.as_ptr(), id(uid), id(gid)) }).map(drop)
            }
            pub fn lchown<P: AsRef<Path>>(dir: P, uid: Option<u32>, gid: Option<u32>) -> io::Result<()> {
                let dir = fs::__c_path(&dir)?;
                __cvt(unsafe { c_lchown(dir.as_ptr(), id(uid), id(gid)) }).map(drop)
            }
            pub fn fchown<F: AsFd>(fd: F, uid: Option<u32>, gid: Option<u32>) -> io::Result<()> {
                __cvt(unsafe { c_fchown(fd.as_fd().as_raw_fd(), id(uid), id(gid)) }).map(drop)
            }
            pub fn chroot<P: AsRef<Path>>(dir: P) -> io::Result<()> {
                let dir = fs::__c_path(&dir)?;
                __cvt(unsafe { c_chroot(dir.as_ptr()) }).map(drop)
            }
        }

        pub mod process {
            use crate::ffi::OsStr;
            use crate::io;
            use crate::path::Path;
            use crate::process::Command;

            pub use crate::__process_unix::parent_id;

            pub trait CommandExt {
                fn uid(&mut self, id: u32) -> &mut Command;
                fn gid(&mut self, id: u32) -> &mut Command;
                #[unstable(feature = "setgroups")]
                fn groups(&mut self, groups: &[u32]) -> &mut Command;
                unsafe fn pre_exec<F>(&mut self, f: F) -> &mut Command
                where
                    F: FnMut() -> io::Result<()> + Send + Sync + 'static;
                #[deprecated(note = "should be unsafe, use `pre_exec` instead")]
                #[rustc_deprecated_safe_2024]
                unsafe fn before_exec<F>(&mut self, f: F) -> &mut Command
                where
                    F: FnMut() -> io::Result<()> + Send + Sync + 'static,
                {
                    unsafe { self.pre_exec(f) }
                }
                fn exec(&mut self) -> io::Error;
                fn arg0<S: AsRef<OsStr>>(&mut self, arg: S) -> &mut Command;
                fn process_group(&mut self, pgroup: i32) -> &mut Command;
                #[unstable(feature = "process_chroot")]
                fn chroot<P: AsRef<Path>>(&mut self, dir: P) -> &mut Command;
                #[unstable(feature = "process_setsid")]
                fn setsid(&mut self, setsid: bool) -> &mut Command;
            }
            pub trait ExitStatusExt {
                fn from_raw(raw: i32) -> Self;
                fn signal(&self) -> Option<i32>;
                fn core_dumped(&self) -> bool;
                fn stopped_signal(&self) -> Option<i32>;
                fn continued(&self) -> bool;
                fn into_raw(self) -> i32;
            }
            #[unstable(feature = "unix_send_signal")]
            pub trait ChildExt {
                #[unstable(feature = "unix_send_signal")]
                fn send_signal(&self, signal: i32) -> io::Result<()>;
            }
        }

        pub use super::__bytes as ffi;

        pub use crate::__unix_net as net;

        pub mod thread {
            pub type RawPthread = crate::thread::__native::Id;
            pub trait JoinHandleExt {
                fn as_pthread_t(&self) -> RawPthread;
                fn into_pthread_t(self) -> RawPthread;
            }
            impl<T> JoinHandleExt for crate::thread::JoinHandle<T> {
                fn as_pthread_t(&self) -> RawPthread {
                    self.__id()
                }
                fn into_pthread_t(self) -> RawPthread {
                    self.__into_id()
                }
            }
        }

        pub mod prelude {
            pub use crate::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, IntoRawFd, OwnedFd, RawFd};
            pub use crate::os::unix::ffi::{OsStrExt, OsStringExt};
            pub use crate::os::unix::fs::{
                DirEntryExt, FileExt, FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt,
            };
            pub use crate::os::unix::process::{CommandExt, ExitStatusExt};
            pub use crate::os::unix::thread::JoinHandleExt;
        }
    }

    #[cfg(target_os = "macos")]
    pub mod macos {
        pub mod fs {
            pub use crate::os::darwin::fs::{FileTimesExt, MetadataExt};
        }
        pub use crate::os::darwin::raw;
    }
    #[cfg(target_os = "macos")]
    pub mod darwin {
        #[allow(non_camel_case_types)]
        pub mod raw {
            use crate::ffi::c_long;
            pub type blkcnt_t = u64;
            pub type blksize_t = u64;
            pub type dev_t = u64;
            pub type ino_t = u64;
            pub type mode_t = u32;
            pub type nlink_t = u64;
            pub type off_t = u64;
            pub type time_t = i64;
            pub type pthread_t = usize;
            #[repr(C)]
            #[derive(Clone)]
            pub struct stat {
                pub st_dev: i32,
                pub st_mode: u16,
                pub st_nlink: u16,
                pub st_ino: u64,
                pub st_uid: u32,
                pub st_gid: u32,
                pub st_rdev: i32,
                pub st_atime: c_long,
                pub st_atime_nsec: c_long,
                pub st_mtime: c_long,
                pub st_mtime_nsec: c_long,
                pub st_ctime: c_long,
                pub st_ctime_nsec: c_long,
                pub st_birthtime: c_long,
                pub st_birthtime_nsec: c_long,
                pub st_size: i64,
                pub st_blocks: i64,
                pub st_blksize: i32,
                pub st_flags: u32,
                pub st_gen: u32,
                pub st_lspare: i32,
                pub st_qspare: [i64; 2],
            }
        }
        pub mod fs {
            /// The fields of `struct stat`, which `os::unix::fs::MetadataExt` also has.
            pub trait MetadataExt: crate::os::unix::fs::MetadataExt {
                #[deprecated(since = "1.8.0", note = "other methods of this trait are now preferred")]
                fn as_raw_stat(&self) -> &crate::os::darwin::raw::stat;
                fn st_lspare(&self) -> u32;
                fn st_qspare(&self) -> [u64; 2];
                fn st_dev(&self) -> u64 { self.dev() }
                fn st_ino(&self) -> u64 { self.ino() }
                fn st_mode(&self) -> u32 { self.mode() }
                fn st_nlink(&self) -> u64 { self.nlink() }
                fn st_uid(&self) -> u32 { self.uid() }
                fn st_gid(&self) -> u32 { self.gid() }
                fn st_rdev(&self) -> u64 { self.rdev() }
                fn st_size(&self) -> u64 { self.size() }
                fn st_atime(&self) -> i64 { self.atime() }
                fn st_atime_nsec(&self) -> i64 { self.atime_nsec() }
                fn st_mtime(&self) -> i64 { self.mtime() }
                fn st_mtime_nsec(&self) -> i64 { self.mtime_nsec() }
                fn st_ctime(&self) -> i64 { self.ctime() }
                fn st_ctime_nsec(&self) -> i64 { self.ctime_nsec() }
                fn st_blksize(&self) -> u64 { self.blksize() }
                fn st_blocks(&self) -> u64 { self.blocks() }
                fn st_birthtime(&self) -> i64;
                fn st_birthtime_nsec(&self) -> i64;
                fn st_flags(&self) -> u32;
                fn st_gen(&self) -> u32;
            }
            pub trait FileTimesExt {
                fn set_created(self, t: crate::time::SystemTime) -> Self;
            }
        }
    }
    #[cfg(target_os = "linux")]
    pub mod linux {
        #[allow(non_camel_case_types)]
        pub mod raw {
            pub type dev_t = u64;
            pub type mode_t = u32;
            pub type pthread_t = crate::ffi::c_ulong;
            pub use self::arch::{blkcnt_t, blksize_t, ino_t, nlink_t, off_t, stat, time_t};
            #[cfg(target_arch = "x86_64")]
            mod arch {
                use crate::ffi::{c_int, c_long};
                pub type blkcnt_t = u64;
                pub type blksize_t = u64;
                pub type ino_t = u64;
                pub type nlink_t = u64;
                pub type off_t = u64;
                pub type time_t = i64;
                #[repr(C)]
                #[derive(Clone)]
                pub struct stat {
                    pub st_dev: u64,
                    pub st_ino: u64,
                    pub st_nlink: u64,
                    pub st_mode: u32,
                    pub st_uid: u32,
                    pub st_gid: u32,
                    pub __pad0: c_int,
                    pub st_rdev: u64,
                    pub st_size: i64,
                    pub st_blksize: i64,
                    pub st_blocks: i64,
                    pub st_atime: i64,
                    pub st_atime_nsec: c_long,
                    pub st_mtime: i64,
                    pub st_mtime_nsec: c_long,
                    pub st_ctime: i64,
                    pub st_ctime_nsec: c_long,
                    pub __unused: [c_long; 3],
                }
            }
            #[cfg(target_arch = "aarch64")]
            mod arch {
                use crate::ffi::{c_int, c_long};
                pub type blkcnt_t = i64;
                pub type blksize_t = i32;
                pub type ino_t = u64;
                pub type nlink_t = u32;
                pub type off_t = i64;
                pub type time_t = c_long;
                #[repr(C)]
                #[derive(Clone)]
                pub struct stat {
                    pub st_dev: u64,
                    pub st_ino: u64,
                    pub st_mode: u32,
                    pub st_nlink: u32,
                    pub st_uid: u32,
                    pub st_gid: u32,
                    pub st_rdev: u64,
                    pub __pad1: u64,
                    pub st_size: i64,
                    pub st_blksize: i32,
                    pub __pad2: c_int,
                    pub st_blocks: i64,
                    pub st_atime: time_t,
                    pub st_atime_nsec: c_long,
                    pub st_mtime: time_t,
                    pub st_mtime_nsec: c_long,
                    pub st_ctime: time_t,
                    pub st_ctime_nsec: c_long,
                    pub __unused: [c_int; 2],
                }
            }
        }
        pub mod fs {
            /// The fields of `struct stat`, which `os::unix::fs::MetadataExt` also has.
            pub trait MetadataExt: crate::os::unix::fs::MetadataExt {
                #[deprecated(since = "1.8.0", note = "other methods of this trait are now preferred")]
                fn as_raw_stat(&self) -> &crate::os::linux::raw::stat;
                fn st_dev(&self) -> u64 { self.dev() }
                fn st_ino(&self) -> u64 { self.ino() }
                fn st_mode(&self) -> u32 { self.mode() }
                fn st_nlink(&self) -> u64 { self.nlink() }
                fn st_uid(&self) -> u32 { self.uid() }
                fn st_gid(&self) -> u32 { self.gid() }
                fn st_rdev(&self) -> u64 { self.rdev() }
                fn st_size(&self) -> u64 { self.size() }
                fn st_atime(&self) -> i64 { self.atime() }
                fn st_atime_nsec(&self) -> i64 { self.atime_nsec() }
                fn st_mtime(&self) -> i64 { self.mtime() }
                fn st_mtime_nsec(&self) -> i64 { self.mtime_nsec() }
                fn st_ctime(&self) -> i64 { self.ctime() }
                fn st_ctime_nsec(&self) -> i64 { self.ctime_nsec() }
                fn st_blksize(&self) -> u64 { self.blksize() }
                fn st_blocks(&self) -> u64 { self.blocks() }
            }
        }
        pub mod net {
            pub trait SocketAddrExt {
                fn from_abstract_name<N: crate::convert::AsRef<[u8]>>(
                    name: N,
                ) -> crate::io::Result<crate::os::unix::net::SocketAddr>;
                fn as_abstract_name(&self) -> crate::option::Option<&[u8]>;
            }
            pub trait TcpStreamExt {
                fn set_quickack(&self, quickack: bool) -> crate::io::Result<()>;
                fn quickack(&self) -> crate::io::Result<bool>;
                #[unstable(feature = "tcp_deferaccept")]
                fn set_deferaccept(&self, accept: crate::time::Duration) -> crate::io::Result<()>;
                #[unstable(feature = "tcp_deferaccept")]
                fn deferaccept(&self) -> crate::io::Result<crate::time::Duration>;
            }
        }
    }
    #[cfg(target_os = "android")]
    pub mod android {
        pub mod net {
            pub use crate::os::linux::net::SocketAddrExt;
        }
    }

    #[cfg(windows)]
    pub mod windows {
        pub mod raw {
            pub use crate::ffi::c_void;
            pub type HANDLE = *mut crate::ffi::c_void;
            pub type SOCKET = usize;
        }

        pub mod ffi {
            #[derive(Clone, Debug)]
            pub struct EncodeWide<'a> {
                units: crate::vec::Vec<u16>,
                idx: usize,
                end: usize,
                _marker: crate::marker::PhantomData<&'a ()>,
            }
            impl<'a> crate::iter::Iterator for EncodeWide<'a> {
                type Item = u16;
                fn next(&mut self) -> crate::option::Option<u16> {
                    if self.idx < self.end {
                        let v = self.units[self.idx];
                        self.idx += 1;
                        crate::option::Option::Some(v)
                    } else {
                        crate::option::Option::None
                    }
                }
                fn size_hint(&self) -> (usize, crate::option::Option<usize>) {
                    let rem = self.end - self.idx;
                    (rem, crate::option::Option::Some(rem))
                }
            }
            impl<'a> crate::iter::DoubleEndedIterator for EncodeWide<'a> {
                fn next_back(&mut self) -> crate::option::Option<u16> {
                    if self.idx < self.end {
                        self.end -= 1;
                        crate::option::Option::Some(self.units[self.end])
                    } else {
                        crate::option::Option::None
                    }
                }
            }
            impl<'a> crate::iter::ExactSizeIterator for EncodeWide<'a> {
                fn len(&self) -> usize {
                    self.end - self.idx
                }
            }
            impl<'a> crate::iter::FusedIterator for EncodeWide<'a> {}

            pub trait OsStrExt {
                fn encode_wide(&self) -> EncodeWide<'_>;
            }
            impl OsStrExt for crate::ffi::OsStr {
                fn encode_wide(&self) -> EncodeWide<'_> {
                    let mut units = crate::vec::Vec::new();
                    let s = self.to_string_lossy();
                    let mut buf = [0u16; 2];
                    for ch in s.as_ref().chars() {
                        let enc = ch.encode_utf16(&mut buf);
                        let mut i = 0usize;
                        while i < enc.len() {
                            units.push(enc[i]);
                            i += 1;
                        }
                    }
                    let end = units.len();
                    EncodeWide {
                        units,
                        idx: 0,
                        end,
                        _marker: crate::marker::PhantomData,
                    }
                }
            }

            pub trait OsStringExt {
                fn from_wide(wide: &[u16]) -> Self;
            }
            impl OsStringExt for crate::ffi::OsString {
                fn from_wide(wide: &[u16]) -> crate::ffi::OsString {
                    let mut out = crate::string::String::new();
                    let mut i = 0usize;
                    while i < wide.len() {
                        let u = wide[i] as u32;
                        i += 1;
                        let cp = if u >= 0xD800 && u <= 0xDBFF {
                            if i < wide.len() {
                                let lo = wide[i] as u32;
                                if lo >= 0xDC00 && lo <= 0xDFFF {
                                    i += 1;
                                    0x10000 + (((u - 0xD800) << 10) | (lo - 0xDC00))
                                } else {
                                    0xFFFD
                                }
                            } else {
                                0xFFFD
                            }
                        } else if u >= 0xDC00 && u <= 0xDFFF {
                            0xFFFD
                        } else {
                            u
                        };
                        match crate::char::from_u32(cp) {
                            crate::option::Option::Some(ch) => out.push(ch),
                            crate::option::Option::None => out.push('\u{FFFD}'),
                        }
                    }
                    crate::ffi::OsString { inner: out }
                }
            }
        }

        pub mod io {
            pub type RawHandle = *mut crate::ffi::c_void;
            pub type RawSocket = usize;

            #[link(name = "kernel32")]
            unsafe extern "system" {
                #[link_name = "CloseHandle"]
                fn __win_close_handle(h: RawHandle) -> i32;
                #[link_name = "GetCurrentProcess"]
                fn __win_get_current_process() -> RawHandle;
                #[link_name = "DuplicateHandle"]
                fn __win_duplicate_handle(
                    src_proc: RawHandle,
                    src_h: RawHandle,
                    dst_proc: RawHandle,
                    dst_h: *mut RawHandle,
                    access: u32,
                    inherit: i32,
                    options: u32,
                ) -> i32;
                #[link_name = "GetStdHandle"]
                fn __win_get_std_handle(n: u32) -> RawHandle;
            }
            #[link(name = "ws2_32")]
            unsafe extern "system" {
                #[link_name = "closesocket"]
                fn __win_closesocket(s: RawSocket) -> i32;
                #[link_name = "WSADuplicateSocketW"]
                fn __win_duplicate_socket(s: RawSocket, process: u32, info: *mut u32) -> i32;
                #[link_name = "WSASocketW"]
                fn __win_socket(family: i32, kind: i32, protocol: i32, info: *mut u32, group: u32, flags: u32) -> RawSocket;
                #[link_name = "WSAGetLastError"]
                fn __win_socket_error() -> i32;
            }
            #[link(name = "kernel32")]
            unsafe extern "system" {
                #[link_name = "GetCurrentProcessId"]
                fn __win_process_id() -> u32;
            }

            pub trait AsRawHandle {
                fn as_raw_handle(&self) -> RawHandle;
            }
            pub trait IntoRawHandle {
                fn into_raw_handle(self) -> RawHandle;
            }
            pub trait FromRawHandle {
                unsafe fn from_raw_handle(handle: RawHandle) -> Self;
            }
            pub trait AsRawSocket {
                fn as_raw_socket(&self) -> RawSocket;
            }
            pub trait IntoRawSocket {
                fn into_raw_socket(self) -> RawSocket;
            }
            pub trait FromRawSocket {
                unsafe fn from_raw_socket(sock: RawSocket) -> Self;
            }

            #[derive(Copy, Clone, Debug)]
            #[repr(transparent)]
            pub struct BorrowedHandle<'handle> {
                handle: RawHandle,
                _marker: crate::marker::PhantomData<&'handle ()>,
            }
            impl<'handle> BorrowedHandle<'handle> {
                pub const unsafe fn borrow_raw(handle: RawHandle) -> BorrowedHandle<'handle> {
                    BorrowedHandle {
                        handle,
                        _marker: crate::marker::PhantomData,
                    }
                }
                pub fn try_clone_to_owned(&self) -> crate::io::Result<OwnedHandle> {
                    {
                        let mut out: RawHandle = 0 as RawHandle;
                        let cur = unsafe { __win_get_current_process() };
                        let ok = unsafe {
                            __win_duplicate_handle(cur, self.handle, cur, &mut out, 0, 0, 2)
                        };
                        if ok != 0 {
                            crate::result::Result::Ok(OwnedHandle { handle: out })
                        } else {
                            crate::result::Result::Err(crate::io::Error::last_os_error())
                        }
                    }
                }
            }

            #[derive(Debug)]
            #[repr(transparent)]
            pub struct OwnedHandle {
                handle: RawHandle,
            }
            impl OwnedHandle {
                pub fn try_clone(&self) -> crate::io::Result<OwnedHandle> {
                    self.as_handle().try_clone_to_owned()
                }
            }
            impl crate::ops::Drop for OwnedHandle {
                fn drop(&mut self) {
                    {
                        let p = self.handle as isize;
                        if p != 0 && p != -1 {
                            unsafe {
                                let _ = __win_close_handle(self.handle);
                            }
                        }
                    }
                }
            }

            #[derive(Copy, Clone, Debug)]
            #[repr(transparent)]
            pub struct BorrowedSocket<'socket> {
                socket: RawSocket,
                _marker: crate::marker::PhantomData<&'socket ()>,
            }
            impl<'socket> BorrowedSocket<'socket> {
                pub const unsafe fn borrow_raw(socket: RawSocket) -> BorrowedSocket<'socket> {
                    BorrowedSocket {
                        socket,
                        _marker: crate::marker::PhantomData,
                    }
                }
                pub fn try_clone_to_owned(&self) -> crate::io::Result<OwnedSocket> {
                    const OVERLAPPED: u32 = 1;
                    const NO_HANDLE_INHERIT: u32 = 0x80;
                    // `WSAPROTOCOL_INFOW`, with the family, the kind, and the protocol.
                    let mut info = [0u32; 157];
                    let fail = || crate::io::Error::from_raw_os_error(unsafe { __win_socket_error() });
                    let process = unsafe { __win_process_id() };
                    if unsafe { __win_duplicate_socket(self.socket, process, info.as_mut_ptr()) } != 0 {
                        return crate::result::Result::Err(fail());
                    }
                    let [family, kind, protocol] = [info[19] as i32, info[22] as i32, info[23] as i32];
                    let flags = OVERLAPPED | NO_HANDLE_INHERIT;
                    match unsafe { __win_socket(family, kind, protocol, info.as_mut_ptr(), 0, flags) } {
                        RawSocket::MAX => crate::result::Result::Err(fail()),
                        socket => crate::result::Result::Ok(OwnedSocket { socket }),
                    }
                }
            }

            #[derive(Debug)]
            #[repr(transparent)]
            pub struct OwnedSocket {
                socket: RawSocket,
            }
            impl OwnedSocket {
                pub fn try_clone(&self) -> crate::io::Result<OwnedSocket> {
                    self.as_socket().try_clone_to_owned()
                }
            }
            impl crate::ops::Drop for OwnedSocket {
                fn drop(&mut self) {
                    {
                        if self.socket != !0usize {
                            unsafe {
                                let _ = __win_closesocket(self.socket);
                            }
                        }
                    }
                }
            }

            #[derive(Debug, Copy, Clone, PartialEq, Eq)]
            pub struct InvalidHandleError;
            impl crate::fmt::Display for InvalidHandleError {
                fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                    f.write_str("invalid handle")
                }
            }
            impl crate::error::Error for InvalidHandleError {}

            #[derive(Debug, Copy, Clone, PartialEq, Eq)]
            pub struct NullHandleError;
            impl crate::fmt::Display for NullHandleError {
                fn fmt(&self, f: &mut crate::fmt::Formatter) -> crate::fmt::Result {
                    f.write_str("null handle")
                }
            }
            impl crate::error::Error for NullHandleError {}

            #[derive(Debug)]
            #[repr(transparent)]
            pub struct HandleOrInvalid {
                handle: RawHandle,
            }
            impl FromRawHandle for HandleOrInvalid {
                unsafe fn from_raw_handle(handle: RawHandle) -> HandleOrInvalid {
                    HandleOrInvalid { handle }
                }
            }
            impl crate::convert::TryFrom<HandleOrInvalid> for OwnedHandle {
                type Error = InvalidHandleError;
                fn try_from(h: HandleOrInvalid) -> crate::result::Result<OwnedHandle, InvalidHandleError> {
                    let raw = h.handle;
                    crate::mem::forget(h);
                    if (raw as isize) == -1 {
                        crate::result::Result::Err(InvalidHandleError)
                    } else {
                        crate::result::Result::Ok(OwnedHandle { handle: raw })
                    }
                }
            }
            impl crate::convert::From<OwnedHandle> for HandleOrInvalid {
                fn from(h: OwnedHandle) -> HandleOrInvalid {
                    HandleOrInvalid { handle: h.into_raw_handle() }
                }
            }

            #[derive(Debug)]
            #[repr(transparent)]
            pub struct HandleOrNull {
                handle: RawHandle,
            }
            impl FromRawHandle for HandleOrNull {
                unsafe fn from_raw_handle(handle: RawHandle) -> HandleOrNull {
                    HandleOrNull { handle }
                }
            }
            impl crate::convert::TryFrom<HandleOrNull> for OwnedHandle {
                type Error = NullHandleError;
                fn try_from(h: HandleOrNull) -> crate::result::Result<OwnedHandle, NullHandleError> {
                    let raw = h.handle;
                    crate::mem::forget(h);
                    if (raw as usize) == 0 {
                        crate::result::Result::Err(NullHandleError)
                    } else {
                        crate::result::Result::Ok(OwnedHandle { handle: raw })
                    }
                }
            }
            impl crate::convert::From<OwnedHandle> for HandleOrNull {
                fn from(h: OwnedHandle) -> HandleOrNull {
                    HandleOrNull { handle: h.into_raw_handle() }
                }
            }

            pub trait AsHandle {
                fn as_handle(&self) -> BorrowedHandle<'_>;
            }
            pub trait AsSocket {
                fn as_socket(&self) -> BorrowedSocket<'_>;
            }

            impl<'handle> AsRawHandle for BorrowedHandle<'handle> {
                fn as_raw_handle(&self) -> RawHandle { self.handle }
            }
            impl<'handle> AsHandle for BorrowedHandle<'handle> {
                fn as_handle(&self) -> BorrowedHandle<'_> { *self }
            }
            impl AsRawHandle for OwnedHandle {
                fn as_raw_handle(&self) -> RawHandle { self.handle }
            }
            impl IntoRawHandle for OwnedHandle {
                fn into_raw_handle(self) -> RawHandle {
                    let h = self.handle;
                    crate::mem::forget(self);
                    h
                }
            }
            impl FromRawHandle for OwnedHandle {
                unsafe fn from_raw_handle(handle: RawHandle) -> OwnedHandle {
                    OwnedHandle { handle }
                }
            }
            impl AsHandle for OwnedHandle {
                fn as_handle(&self) -> BorrowedHandle<'_> {
                    unsafe { BorrowedHandle::borrow_raw(self.handle) }
                }
            }

            impl<'socket> AsRawSocket for BorrowedSocket<'socket> {
                fn as_raw_socket(&self) -> RawSocket { self.socket }
            }
            impl<'socket> AsSocket for BorrowedSocket<'socket> {
                fn as_socket(&self) -> BorrowedSocket<'_> { *self }
            }
            impl AsRawSocket for OwnedSocket {
                fn as_raw_socket(&self) -> RawSocket { self.socket }
            }
            impl IntoRawSocket for OwnedSocket {
                fn into_raw_socket(self) -> RawSocket {
                    let s = self.socket;
                    crate::mem::forget(self);
                    s
                }
            }
            impl FromRawSocket for OwnedSocket {
                unsafe fn from_raw_socket(sock: RawSocket) -> OwnedSocket {
                    OwnedSocket { socket: sock }
                }
            }
            impl AsSocket for OwnedSocket {
                fn as_socket(&self) -> BorrowedSocket<'_> {
                    unsafe { BorrowedSocket::borrow_raw(self.socket) }
                }
            }

            impl<T: AsHandle> AsHandle for &T {
                fn as_handle(&self) -> BorrowedHandle<'_> { (**self).as_handle() }
            }
            impl<T: AsHandle> AsHandle for &mut T {
                fn as_handle(&self) -> BorrowedHandle<'_> { (**self).as_handle() }
            }
            impl<T: AsHandle> AsHandle for crate::boxed::Box<T> {
                fn as_handle(&self) -> BorrowedHandle<'_> { (**self).as_handle() }
            }
            impl<T: AsRawHandle> AsRawHandle for &T {
                fn as_raw_handle(&self) -> RawHandle { (**self).as_raw_handle() }
            }
            impl<T: AsRawHandle> AsRawHandle for &mut T {
                fn as_raw_handle(&self) -> RawHandle { (**self).as_raw_handle() }
            }
            impl<T: AsSocket> AsSocket for &T {
                fn as_socket(&self) -> BorrowedSocket<'_> { (**self).as_socket() }
            }
            impl<T: AsSocket> AsSocket for &mut T {
                fn as_socket(&self) -> BorrowedSocket<'_> { (**self).as_socket() }
            }
            impl<T: AsSocket> AsSocket for crate::boxed::Box<T> {
                fn as_socket(&self) -> BorrowedSocket<'_> { (**self).as_socket() }
            }
            impl<T: AsRawSocket> AsRawSocket for &T {
                fn as_raw_socket(&self) -> RawSocket { (**self).as_raw_socket() }
            }
            impl<T: AsRawSocket> AsRawSocket for &mut T {
                fn as_raw_socket(&self) -> RawSocket { (**self).as_raw_socket() }
            }

        }

        pub mod fs {
            use crate::fs::__symlink;
            use crate::io;
            use crate::path::Path;

            pub trait FileExt {
                fn seek_read(&self, buf: &mut [u8], offset: u64) -> io::Result<usize>;
                fn seek_write(&self, buf: &[u8], offset: u64) -> io::Result<usize>;
            }
            pub trait OpenOptionsExt {
                fn access_mode(&mut self, access: u32) -> &mut Self;
                fn share_mode(&mut self, share: u32) -> &mut Self;
                fn custom_flags(&mut self, flags: u32) -> &mut Self;
                fn attributes(&mut self, attributes: u32) -> &mut Self;
                fn security_qos_flags(&mut self, flags: u32) -> &mut Self;
            }
            pub trait MetadataExt {
                fn file_attributes(&self) -> u32;
                fn creation_time(&self) -> u64;
                fn last_access_time(&self) -> u64;
                fn last_write_time(&self) -> u64;
                fn file_size(&self) -> u64;
                #[unstable(feature = "windows_by_handle")]
                fn volume_serial_number(&self) -> Option<u32>;
                #[unstable(feature = "windows_by_handle")]
                fn number_of_links(&self) -> Option<u32>;
                #[unstable(feature = "windows_by_handle")]
                fn file_index(&self) -> Option<u64>;
            }
            pub trait FileTypeExt {
                fn is_symlink_dir(&self) -> bool;
                fn is_symlink_file(&self) -> bool;
            }
            pub trait FileTimesExt {
                fn set_created(self, t: crate::time::SystemTime) -> Self;
            }

            pub fn symlink_file<P: AsRef<Path>, Q: AsRef<Path>>(original: P, link: Q) -> io::Result<()> {
                __symlink(original.as_ref(), link.as_ref(), false)
            }
            pub fn symlink_dir<P: AsRef<Path>, Q: AsRef<Path>>(original: P, link: Q) -> io::Result<()> {
                __symlink(original.as_ref(), link.as_ref(), true)
            }
        }

        pub mod process {
            use crate::ffi::OsStr;
            use crate::os::windows::io::BorrowedHandle;
            use crate::process::Command;

            pub trait CommandExt {
                fn creation_flags(&mut self, flags: u32) -> &mut Command;
                fn show_window(&mut self, cmd_show: u16) -> &mut Command;
                #[unstable(feature = "windows_process_extensions_force_quotes")]
                fn force_quotes(&mut self, enabled: bool) -> &mut Command;
                fn raw_arg<S: AsRef<OsStr>>(&mut self, text_to_append_as_is: S) -> &mut Command;
                #[unstable(feature = "windows_process_extensions_async_pipes")]
                fn async_pipes(&mut self, always_async: bool) -> &mut Command;
                #[unstable(feature = "windows_process_extensions_inherit_handles")]
                fn inherit_handles(&mut self, inherit_handles: bool) -> &mut Command;
            }
            pub trait ChildExt {
                fn main_thread_handle(&self) -> BorrowedHandle<'_>;
            }
            pub trait ExitStatusExt {
                fn from_raw(raw: u32) -> Self;
            }
            pub trait ExitCodeExt {
                #[unstable(feature = "windows_process_exit_code_from")]
                fn from_raw(raw: u32) -> Self;
            }
        }

        pub mod prelude {
            pub use crate::os::windows::ffi::{OsStrExt, OsStringExt};
            pub use crate::os::windows::fs::{FileExt, MetadataExt, OpenOptionsExt};
            pub use crate::os::windows::io::{
                AsHandle, AsRawHandle, AsRawSocket, AsSocket, BorrowedHandle, BorrowedSocket,
                FromRawHandle, FromRawSocket, IntoRawHandle, IntoRawSocket, OwnedHandle,
                OwnedSocket, RawHandle, RawSocket,
            };
        }
    }
}

