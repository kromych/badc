// sys/stat.h -- file metadata: `struct stat` + the
// `S_IS<TYPE>(m)` mode-test macros + `S_I<RWX><USR/GRP/OTH>` mode
// bits.
//
// `struct stat` has different layouts on different libcs (BSD vs
// Linux vs Win32), but for c5's purposes we just need a struct
// large enough that `stat(path, &buf)` writes into a buffer
// without overrunning. Programs read individual fields by name;
// the offsets here mirror the macOS / Linux-x86_64 layout (which
// happen to align). Real-world cross-platform code that wants
// pixel-perfect parsing should call libc's `fstatat` and unpack
// manually.
#pragma once

#ifdef _WIN32
#include <corecrt.h>
#endif

// `struct timespec` for the nanosecond timestamp fields below.
#include <time.h>

// `struct stat` is a write-target for libc's `stat`/`lstat`/
// `fstat` family. Field offsets differ wildly across platforms
// and are NOT just sizes -- libc fills bytes at specific
// offsets, so a c5 program reading `buf.st_size` only gets the
// right value if our declaration matches the actual on-platform
// layout byte-for-byte. Each known target also matches the
// platform `sizeof(struct stat)` exactly (144 on macOS and Linux
// x86_64, 128 on Linux aarch64) so `sizeof`, by-value copies and
// arrays interoperate; the generic fallback keeps a margin since
// the real size is unknown there.
//
// macOS Darwin (after _DARWIN_FEATURE_64_BIT_INODE, the default
// since 10.5):
//
//   offset  type        field
//   ------  ----------  ------
//   0       u32         st_dev
//   4       u16         st_mode
//   6       u16         st_nlink
//   8       u64         st_ino
//   16      u32         st_uid
//   20      u32         st_gid
//   24      u32         st_rdev
//   32      timespec    st_atimespec     (16 bytes)
//   48      timespec    st_mtimespec     (16 bytes)
//   64      timespec    st_ctimespec     (16 bytes)
//   80      timespec    st_birthtimespec (16 bytes)
//   96      i64         st_size
//   104     i64         st_blocks
//   112     u32         st_blksize
//   116     u32         st_flags
//   120     u32         st_gen
//   124     i32         st_lspare
//   128     i64[2]      st_qspare        (16 bytes)
//
// 144 bytes total.
//
// Linux's `struct stat` matches the same field names but
// uses smaller types for some IDs and skips birthtime; programs
// that only read `st_mode` / `st_size` / `st_mtime` see the same
// values either way because those fields land at compatible
// offsets. The padding here is wide enough for both layouts.
//
// Win32 msvcrt's `_stat64` is laid out differently again (FILE
// times instead of POSIX times); programs needing it should
// call the `_stat64` family directly.
//
// c5 supports real 16-bit `short` (and `unsigned short`) via
// `Op::Lh` / `Op::Lhu` / `Op::Sh`, so the per-platform stat
// struct now uses `short st_mode; short st_nlink;` directly --
// reading those fields lands on the right libc bytes without any
// dword splitting / mask ceremony.
#if defined(__APPLE__) || defined(__linux__) || defined(__wasi__)
#include <sys/types.h>
#endif
#ifdef __APPLE__
struct stat {
    dev_t           st_dev;            /* offset  0, 4 bytes */
    mode_t          st_mode;           /* offset  4, 2 bytes */
    nlink_t         st_nlink;          /* offset  6, 2 bytes */
    ino_t           st_ino;            /* offset  8, 8 bytes */
    uid_t           st_uid;            /* offset 16, 4 bytes */
    gid_t           st_gid;            /* offset 20, 4 bytes */
    dev_t           st_rdev;           /* offset 24, 4 bytes */
    int             __pad28;           /* offset 28, 4 bytes */
    // The nanosecond timestamp fields, named both as a timespec
    // (st_atimespec, BSD) and as the historical flat tv_sec / tv_nsec
    // pair (st_atime / st_atimensec). The union overlays the two views
    // at the same 16-byte offset.
    union {
        struct timespec st_atimespec; /* offset 32 */
        struct { long st_atime; long st_atimensec; };
    };
    union {
        struct timespec st_mtimespec; /* offset 48 */
        struct { long st_mtime; long st_mtimensec; };
    };
    union {
        struct timespec st_ctimespec; /* offset 64 */
        struct { long st_ctime; long st_ctimensec; };
    };
    union {
        struct timespec st_birthtimespec; /* offset 80 */
        struct { long st_birthtime; long st_birthtimensec; };
    };
    off_t           st_size;           /* offset 96, 8 bytes */
    blkcnt_t        st_blocks;         /* offset 104, 8 bytes */
    blksize_t       st_blksize;        /* offset 112, 4 bytes */
    unsigned int    st_flags;          /* offset 116, 4 bytes */
    unsigned int    st_gen;            /* offset 120, 4 bytes */
    int             st_lspare;         /* offset 124, 4 bytes */
    long long       st_qspare[2];      /* offset 128, 16 bytes */
};
#elif defined(__linux__) && defined(__x86_64__)
// Linux x86_64 layout. See bits/struct_stat.h:
// dev, ino, nlink each 8 bytes; mode/uid/gid 4 bytes; rdev,
// size, blksize, blocks each 8 bytes; three timespec slots;
// trailing __unused[3] longs. 144 bytes total.
struct stat {
    dev_t st_dev;            /* offset   0, 8 bytes */
    ino_t st_ino;            /* offset   8, 8 bytes */
    nlink_t st_nlink;        /* offset  16, 8 bytes */
    mode_t st_mode;          /* offset  24, 4 bytes */
    uid_t st_uid;            /* offset  28, 4 bytes */
    gid_t st_gid;            /* offset  32, 4 bytes */
    int  __pad0;             /* offset  36, 4 bytes */
    dev_t st_rdev;           /* offset  40, 8 bytes */
    off_t st_size;           /* offset  48, 8 bytes */
    blksize_t st_blksize;    /* offset  56, 8 bytes */
    blkcnt_t st_blocks;      /* offset  64, 8 bytes */
    union {
        struct timespec st_atim; /* offset  72 */
        struct { long st_atime; long st_atimensec; };
    };
    union {
        struct timespec st_mtim; /* offset  88 */
        struct { long st_mtime; long st_mtimensec; };
    };
    union {
        struct timespec st_ctim; /* offset 104 */
        struct { long st_ctime; long st_ctimensec; };
    };
    long __unused0;          /* offset 120 */
    long __unused1;          /* offset 128 */
    long __unused2;          /* offset 136, struct ends at 144 */
};
#elif defined(__linux__) && defined(__aarch64__)
// Linux aarch64 layout. mode/nlink/uid/gid all 4 bytes
// after a pair of 8-byte dev/ino. blksize is 4 bytes here. 128
// bytes total.
struct stat {
    dev_t st_dev;            /* offset   0, 8 bytes */
    ino_t st_ino;            /* offset   8, 8 bytes */
    mode_t st_mode;          /* offset  16, 4 bytes */
    nlink_t st_nlink;        /* offset  20, 4 bytes */
    uid_t st_uid;            /* offset  24, 4 bytes */
    gid_t st_gid;            /* offset  28, 4 bytes */
    dev_t st_rdev;           /* offset  32, 8 bytes */
    dev_t __pad1;            /* offset  40, 8 bytes */
    off_t st_size;           /* offset  48, 8 bytes */
    blksize_t st_blksize;    /* offset  56, 4 bytes */
    int  __pad2;             /* offset  60, 4 bytes */
    blkcnt_t st_blocks;      /* offset  64, 8 bytes */
    union {
        struct timespec st_atim; /* offset  72 */
        struct { long st_atime; long st_atimensec; };
    };
    union {
        struct timespec st_mtim; /* offset  88 */
        struct { long st_mtime; long st_mtimensec; };
    };
    union {
        struct timespec st_ctim; /* offset 104 */
        struct { long st_ctime; long st_ctimensec; };
    };
    int  __unused0;          /* offset 120 */
    int  __unused1;          /* offset 124, struct ends at 128 */
};
#elif defined(_WIN32)
#include <stddef.h>
// msvcrt's structures, as mingw-w64's _mingw_stat64.h lays them out: a
// 16-bit inode and mode, a 32-bit size (`i32`) or a 64-bit one, and 64-bit
// times. struct stat is _stat64i32's, the one the 64-bit msvcrt.dll's
// _stat, _fstat and _wstat fill; struct stat64 is _stat64's.
#define _STAT_STRUCT_FIELDS(size_type)                                            \
    unsigned int st_dev;                                                          \
    unsigned short st_ino;                                                        \
    unsigned short st_mode;                                                       \
    short st_nlink;                                                               \
    short st_uid;                                                                 \
    short st_gid;                                                                 \
    unsigned int st_rdev;                                                         \
    size_type st_size;                                                            \
    long long st_atime;                                                           \
    long long st_mtime;                                                           \
    long long st_ctime;
struct _stat64i32 { _STAT_STRUCT_FIELDS(long) };
struct _stat64 { _STAT_STRUCT_FIELDS(long long) };
struct stat { _STAT_STRUCT_FIELDS(long) };
struct stat64 { _STAT_STRUCT_FIELDS(long long) };
#undef _STAT_STRUCT_FIELDS
#elif defined(__wasi__)
struct stat {
    dev_t st_dev;
    ino_t st_ino;
    nlink_t st_nlink;
    mode_t st_mode;
    uid_t st_uid;
    gid_t st_gid;
    dev_t st_rdev;
    off_t st_size;
    blksize_t st_blksize;
    blkcnt_t st_blocks;
    union {
        struct timespec st_atim;
        struct { time_t st_atime; long st_atimensec; };
    };
    union {
        struct timespec st_mtim;
        struct { time_t st_mtime; long st_mtimensec; };
    };
    union {
        struct timespec st_ctim;
        struct { time_t st_ctime; long st_ctimensec; };
    };
};
#else
// Generic / fallback: matches Linux x86_64. 8-byte fields
// throughout for safety.
struct stat {
    long st_dev;
    long st_ino;
    long st_nlink;
    long st_mode;
    long st_uid;
    long st_gid;
    long st_rdev;
    long st_size;
    long st_blksize;
    long st_blocks;
    union {
        struct timespec st_atim;
        struct { long st_atime; long st_atimensec; };
    };
    union {
        struct timespec st_mtim;
        struct { long st_mtime; long st_mtimensec; };
    };
    union {
        struct timespec st_ctim;
        struct { long st_ctime; long st_ctimensec; };
    };
    char __pad[128];
};
#endif

#ifdef __APPLE__
#pragma dylib(libc, "/usr/lib/libSystem.B.dylib")
#pragma binding(libc::stat,  "_stat")
#pragma binding(libc::lstat, "_lstat")
#pragma binding(libc::fstat, "_fstat")
#elif defined(__linux__)
#pragma dylib(libc, "libc.so.6")
#pragma binding(libc::stat,  "stat")
#pragma binding(libc::lstat, "lstat")
#pragma binding(libc::fstat, "fstat")
#elif defined(_WIN32)
#pragma dylib(msvcrt, "msvcrt.dll")
#pragma binding(msvcrt::stat,        "_stat")
#pragma binding(msvcrt::fstat,       "_fstat")
#pragma binding(msvcrt::wstat,       "_wstat")
#pragma binding(msvcrt::stat64,      "_stat64")
#pragma binding(msvcrt::fstat64,     "_fstat64")
#pragma binding(msvcrt::wstat64,     "_wstat64")
#pragma binding(msvcrt::_stat64i32,  "_stat")
#pragma binding(msvcrt::_fstat64i32, "_fstat")
#pragma binding(msvcrt::_wstat64i32, "_wstat")
#pragma binding(msvcrt::_stat64,     "_stat64")
#pragma binding(msvcrt::_fstat64,    "_fstat64")
#pragma binding(msvcrt::_wstat64,    "_wstat64")
// The CRT's names for the two layouts, as mingw-w64 maps them for 64-bit
// time_t: each renames the structure tag and the function together.
#define _stat     _stat64i32
#define _fstat    _fstat64i32
#define _wstat    _wstat64i32
#define _stati64  _stat64
#define _fstati64 _fstat64
#define _wstati64 _wstat64
#define __stat64  _stat64
int _stat64i32(const char *path, struct _stat64i32 *buf);
int _fstat64i32(int fd, struct _stat64i32 *buf);
int _wstat64i32(const wchar_t *path, struct _stat64i32 *buf);
int _stat64(const char *path, struct _stat64 *buf);
int _fstat64(int fd, struct _stat64 *buf);
int _wstat64(const wchar_t *path, struct _stat64 *buf);
int wstat(const wchar_t *path, struct stat *buf);
int stat64(const char *path, struct stat64 *buf);
int fstat64(int fd, struct stat64 *buf);
int wstat64(const wchar_t *path, struct stat64 *buf);
#define _S_IFMT   0xF000
#define _S_IFDIR  0x4000
#define _S_IFCHR  0x2000
#define _S_IFIFO  0x1000
#define _S_IFREG  0x8000
#define _S_IFBLK  0x6000
#define _S_IREAD  0x0100
#define _S_IWRITE 0x0080
#define _S_IEXEC  0x0040
#endif
#if !defined(_WIN32) || _CRT_INTERNAL_NONSTDC_NAMES
int stat(const char *path, struct stat *buf);
int fstat(int fd, struct stat *buf);
#endif
#ifndef _WIN32
int lstat(const char *path, struct stat *buf);
#endif

#ifdef __APPLE__
// The SDK's st_flags bits: the owner's (UF_*) and the superuser's (SF_*),
// which chflags(2) sets.
#if !defined(_POSIX_C_SOURCE) || defined(_DARWIN_C_SOURCE)
#define UF_SETTABLE   0x0000ffff
#define UF_NODUMP     0x00000001
#define UF_IMMUTABLE  0x00000002
#define UF_APPEND     0x00000004
#define UF_OPAQUE     0x00000008
#define UF_COMPRESSED 0x00000020
#define UF_TRACKED    0x00000040
#define UF_DATAVAULT  0x00000080
#define UF_HIDDEN     0x00008000
#define SF_SUPPORTED  0x009f0000
#define SF_SETTABLE   0x3fff0000
#define SF_SYNTHETIC  0xc0000000
#define SF_ARCHIVED   0x00010000
#define SF_IMMUTABLE  0x00020000
#define SF_APPEND     0x00040000
#define SF_RESTRICTED 0x00080000
#define SF_NOUNLINK   0x00100000
#define SF_FIRMLINK   0x00800000
#define SF_DATALESS   0x40000000

#pragma binding(libc::chflags,  "_chflags")
#pragma binding(libc::lchflags, "_lchflags")
#pragma binding(libc::fchflags, "_fchflags")
int chflags(const char *path, unsigned int flags);
int lchflags(const char *path, unsigned int flags);
int fchflags(int fd, unsigned int flags);

// libSystem's large-file names, which the SDK declares only for i386 and x86_64,
// where struct stat can have 32-bit inodes; they fill the struct stat above.
#pragma binding(libc::stat64,  "_stat64")
#pragma binding(libc::lstat64, "_lstat64")
#pragma binding(libc::fstat64, "_fstat64")
int stat64(const char *path, struct stat *buf);
int lstat64(const char *path, struct stat *buf);
int fstat64(int fd, struct stat *buf);
#endif
#endif

// Mode bits
#if !defined(_WIN32) || _CRT_INTERNAL_NONSTDC_NAMES
#define S_IFMT  0170000
#define S_IFREG 0100000
#define S_IFDIR 0040000
#define S_IFCHR 0020000
#endif
#define S_IFBLK 0060000
#define S_IFIFO 0010000
#ifndef _WIN32
#define S_IFLNK 0120000
#define S_IFSOCK 0140000
#endif

#ifdef _WIN32
#define S_ISREG(m)  (((m) & _S_IFMT) == _S_IFREG)
#define S_ISDIR(m)  (((m) & _S_IFMT) == _S_IFDIR)
#define S_ISBLK(m)  (((m) & _S_IFMT) == _S_IFBLK)
#define S_ISCHR(m)  (((m) & _S_IFMT) == _S_IFCHR)
#define S_ISFIFO(m) (((m) & _S_IFMT) == _S_IFIFO)
#else
#define S_ISREG(m)  (((m) & S_IFMT) == S_IFREG)
#define S_ISDIR(m)  (((m) & S_IFMT) == S_IFDIR)
#define S_ISBLK(m)  (((m) & S_IFMT) == S_IFBLK)
#define S_ISCHR(m)  (((m) & S_IFMT) == S_IFCHR)
#define S_ISFIFO(m) (((m) & S_IFMT) == S_IFIFO)
#define S_ISLNK(m)  (((m) & S_IFMT) == S_IFLNK)
#define S_ISSOCK(m) (((m) & S_IFMT) == S_IFSOCK)
#endif

#define S_IRUSR 0400
#define S_IWUSR 0200
#define S_IXUSR 0100
#define S_IRGRP 040
#define S_IWGRP 020
#define S_IXGRP 010
#define S_IROTH 04
#define S_IWOTH 02
#define S_IXOTH 01
#define S_IRWXU 0700
#define S_IRWXG 070
#define S_IRWXO 07
#ifndef _WIN32
#define S_ISUID 04000
#define S_ISGID 02000
#define S_ISVTX 01000
#endif
// The pre-POSIX spellings of the owner bits, still exported by both C
// libraries.
#if !defined(_WIN32) || _CRT_INTERNAL_NONSTDC_NAMES
#define S_IREAD  S_IRUSR
#define S_IWRITE S_IWUSR
#define S_IEXEC  S_IXUSR
#endif

// utimensat(2) special nanosecond values (POSIX.1-2008), the C library's.
#ifdef __APPLE__
#define UTIME_NOW  -1
#define UTIME_OMIT -2
#else
#define UTIME_NOW  ((1L << 30) - 1L)
#define UTIME_OMIT ((1L << 30) - 2L)
#endif

// statfs / statvfs -- filesystem-level metadata. The real layout
// differs across platforms; this opaque buffer is wide enough for
// every common shape so libc can write into it. A program may read
// f_bsize after a statfs to size scratch buffers; the offset of
// f_bsize varies, so we expose typedefs that cover the union of
// known layouts.
// `struct statfs` is the libc filesystem-info shape that
// `statfs(2)` / `fstatfs(2)` write into. The kernel fills it, so the
// member layout must match the host's: programs read f_bsize, f_flags,
// f_fsid, f_fstypename and the like by name. A trailing pad keeps the
// caller's frame safe if the platform struct is larger than the named
// fields (see fixtures/c/libc_struct_buf_size.c).

// Filesystem id: a pair of ints on both macOS and Linux.
typedef struct { int val[2]; } fsid_t;

#ifdef __APPLE__
// Darwin layout (sys/mount.h): f_bsize is a 32-bit unit at offset 0 and
// the block/inode counts are 64-bit, so the all-`long` shape used
// elsewhere would misplace every field past f_iosize.
struct statfs {
    unsigned int       f_bsize;      /* 0   */
    int                f_iosize;     /* 4   */
    unsigned long long f_blocks;     /* 8   */
    unsigned long long f_bfree;      /* 16  */
    unsigned long long f_bavail;     /* 24  */
    unsigned long long f_files;      /* 32  */
    unsigned long long f_ffree;      /* 40  */
    fsid_t             f_fsid;       /* 48  */
    unsigned int       f_owner;      /* 56  */
    unsigned int       f_type;       /* 60  */
    unsigned int       f_flags;      /* 64  */
    unsigned int       f_fssubtype;  /* 68  */
    char               f_fstypename[16];   /* 72   */
    char               f_mntonname[1024];  /* 88   */
    char               f_mntfromname[1024];/* 1112 */
    unsigned int       f_flags_ext;        /* 2136 */
    unsigned int       f_reserved[7];      /* 2140; total 2168 */
};
#elif defined(__linux__)
// glibc Linux layout (LP64: aarch64/x86_64), sizeof 120. The kernel fills
// this, so member order and widths are read by offset; f_fsid carries an
// __val[2] pair (unlike the macOS fsid_t whose member is .val).
struct statfs {
    long          f_type;    /* 0   */
    long          f_bsize;   /* 8   */
    unsigned long f_blocks;  /* 16  */
    unsigned long f_bfree;   /* 24  */
    unsigned long f_bavail;  /* 32  */
    unsigned long f_files;   /* 40  */
    unsigned long f_ffree;   /* 48  */
    struct { int __val[2]; } f_fsid;  /* 56  */
    long          f_namelen; /* 64  */
    long          f_frsize;  /* 72  */
    long          f_flags;   /* 80  */
    long          f_spare[4];/* 88; total 120 */
};
#else
// Windows and other non-POSIX targets have no statfs(2); the name is
// defined only so references resolve.
struct statfs {
    long f_type;
    long f_bsize;
    long f_blocks;
    long f_bfree;
    long f_bavail;
    long f_files;
    long f_ffree;
    long f_flags;
};
#endif

#ifdef __APPLE__
#pragma dylib(libc, "/usr/lib/libSystem.B.dylib")
#pragma binding(libc::statfs,  "_statfs")
#pragma binding(libc::fstatfs, "_fstatfs")
#endif
#ifdef __linux__
#pragma dylib(libc, "libc.so.6")
#pragma binding(libc::statfs,  "statfs")
#pragma binding(libc::fstatfs, "fstatfs")
#endif

#ifndef _WIN32
int statfs(const char *path, struct statfs *buf);
int fstatfs(int fd, struct statfs *buf);
#endif


#if defined(__APPLE__) || defined(__linux__)
#ifdef __APPLE__
#pragma dylib(libc, "/usr/lib/libSystem.B.dylib")
#pragma binding(libc::mknod, "_mknod")
#pragma binding(libc::mknodat, "_mknodat")
#endif
#ifdef __linux__
#pragma dylib(libc, "libc.so.6")
#pragma binding(libc::mknod, "mknod")
#pragma binding(libc::mknodat, "mknodat")
#endif
#include <sys/types.h>
int mknod(const char *path, mode_t mode, dev_t dev);
int mknodat(int fd, const char *path, mode_t mode, dev_t dev);
#endif

// The file-mode and directory-relative functions of <sys/stat.h> (POSIX).
#if defined(__APPLE__) || defined(__linux__) || defined(__wasi__)
#ifdef __APPLE__
#pragma dylib(libc, "/usr/lib/libSystem.B.dylib")
#pragma binding(libc::chmod,     "_chmod")
#pragma binding(libc::fchmod,    "_fchmod")
#pragma binding(libc::fchmodat,  "_fchmodat")
#pragma binding(libc::fstatat,   "_fstatat")
#pragma binding(libc::futimens,  "_futimens")
#pragma binding(libc::mkdir,     "_mkdir")
#pragma binding(libc::mkdirat,   "_mkdirat")
#pragma binding(libc::mkfifo,    "_mkfifo")
#pragma binding(libc::mkfifoat,  "_mkfifoat")
#pragma binding(libc::umask,     "_umask")
#pragma binding(libc::utimensat, "_utimensat")
#endif
#ifdef __linux__
#pragma dylib(libc, "libc.so.6")
#pragma binding(libc::chmod,     "chmod")
#pragma binding(libc::fchmod,    "fchmod")
#pragma binding(libc::fchmodat,  "fchmodat")
#pragma binding(libc::fstatat,   "fstatat")
#pragma binding(libc::futimens,  "futimens")
#pragma binding(libc::mkdir,     "mkdir")
#pragma binding(libc::mkdirat,   "mkdirat")
#pragma binding(libc::mkfifo,    "mkfifo")
#pragma binding(libc::mkfifoat,  "mkfifoat")
#pragma binding(libc::umask,     "umask")
#pragma binding(libc::utimensat, "utimensat")
#endif
int chmod(const char *path, mode_t mode);
int fchmod(int fd, mode_t mode);
int fchmodat(int fd, const char *path, mode_t mode, int flag);
int fstatat(int fd, const char *restrict path, struct stat *restrict buf, int flag);
int futimens(int fd, const struct timespec times[2]);
int mkdir(const char *path, mode_t mode);
int mkdirat(int fd, const char *path, mode_t mode);
int mkfifo(const char *path, mode_t mode);
int mkfifoat(int fd, const char *path, mode_t mode);
mode_t umask(mode_t cmask);
int utimensat(int fd, const char *path, const struct timespec times[2], int flag);
#endif

#if defined(__linux__) && defined(_GNU_SOURCE)
// statx(2), glibc 2.28: the extended attributes of a file, the fields
// requested by the STATX_* mask, in the kernel uapi layout.
#include <linux/types.h>

struct statx_timestamp {
    __s64 tv_sec;
    __u32 tv_nsec;
    __s32 __reserved;
};

struct statx {
    __u32 stx_mask;
    __u32 stx_blksize;
    __u64 stx_attributes;
    __u32 stx_nlink;
    __u32 stx_uid;
    __u32 stx_gid;
    __u16 stx_mode;
    __u16 __spare0[1];
    __u64 stx_ino;
    __u64 stx_size;
    __u64 stx_blocks;
    __u64 stx_attributes_mask;
    struct statx_timestamp stx_atime;
    struct statx_timestamp stx_btime;
    struct statx_timestamp stx_ctime;
    struct statx_timestamp stx_mtime;
    __u32 stx_rdev_major;
    __u32 stx_rdev_minor;
    __u32 stx_dev_major;
    __u32 stx_dev_minor;
    __u64 stx_mnt_id;
    __u32 stx_dio_mem_align;
    __u32 stx_dio_offset_align;
    __u64 stx_subvol;
    __u32 stx_atomic_write_unit_min;
    __u32 stx_atomic_write_unit_max;
    __u32 stx_atomic_write_segments_max;
    __u32 stx_dio_read_offset_align;
    __u32 stx_atomic_write_unit_max_opt;
    __u32 __spare2[1];
    __u64 __spare3[8];
};

#define STATX_TYPE           0x00000001U
#define STATX_MODE           0x00000002U
#define STATX_NLINK          0x00000004U
#define STATX_UID            0x00000008U
#define STATX_GID            0x00000010U
#define STATX_ATIME          0x00000020U
#define STATX_MTIME          0x00000040U
#define STATX_CTIME          0x00000080U
#define STATX_INO            0x00000100U
#define STATX_SIZE           0x00000200U
#define STATX_BLOCKS         0x00000400U
#define STATX_BASIC_STATS    0x000007ffU
#define STATX_BTIME          0x00000800U
#define STATX_MNT_ID         0x00001000U
#define STATX_DIOALIGN       0x00002000U
#define STATX_MNT_ID_UNIQUE  0x00004000U
#define STATX_SUBVOL         0x00008000U
#define STATX_WRITE_ATOMIC   0x00010000U
#define STATX_DIO_READ_ALIGN 0x00020000U
#define STATX__RESERVED      0x80000000U
#define STATX_ALL            0x00000fffU

#define STATX_ATTR_COMPRESSED   0x00000004
#define STATX_ATTR_IMMUTABLE    0x00000010
#define STATX_ATTR_APPEND       0x00000020
#define STATX_ATTR_NODUMP       0x00000040
#define STATX_ATTR_ENCRYPTED    0x00000800
#define STATX_ATTR_AUTOMOUNT    0x00001000
#define STATX_ATTR_MOUNT_ROOT   0x00002000
#define STATX_ATTR_VERITY       0x00100000
#define STATX_ATTR_DAX          0x00200000
#define STATX_ATTR_WRITE_ATOMIC 0x00400000

#pragma binding(libc::statx, "statx")
int statx(int dirfd, const char *restrict path, int flags, unsigned int mask,
          struct statx *restrict buf);
#endif
