// sys/types.h -- POSIX-style fundamental scalar typedefs.
//
// Width-sensitive types (`ssize_t`, `off_t`, byte counts) are
// pointer-wide so libc routines that take them through their
// natural register slot don't see truncation -- e.g.
// `read(fd, buf, BIG)` was silently passing a 4-byte length
// before #52 lifted these to `long`. Smaller scalar types
// (uid_t, mode_t, ...) are 4 bytes or narrower, as the platform's
// are.
//
// On Windows we're LLP64, so `long` is 32 bits. The byte-count
// and offset types have to switch to `long long` to keep the
// 8-byte width that the Windows ABI / UCRT expects (e.g.
// `_off64_t`, `__time64_t`, `size_t`).
#pragma once

/* POSIX-2017 requires `<sys/types.h>` to make `size_t` visible.
** In c5 the canonical declaration lives in `<stddef.h>`; pulling
** it in transitively lets `<unistd.h>` (which includes this
** header) deliver `size_t` alongside `ssize_t` / `off_t` /
** `pid_t` without each caller needing a separate `<stddef.h>`. */
#include <stddef.h>

/* POSIX-2017 also requires `time_t` and `clock_t` here. Their
** canonical (per-target width) definitions live in `<time.h>`;
** including it keeps one definition site, as `<sys/time.h>` does.
** System headers layered over this file spell `time_t` in
** declarations without including `<time.h>` themselves. */
#include <time.h>

#ifdef __BADC_WINDOWS__
typedef long long ssize_t;
typedef long long off64_t;
typedef long long loff_t;
#elif defined(__wasi__)
typedef long ssize_t;
typedef long long off64_t;
typedef long long loff_t;
#else
typedef long ssize_t;
typedef long off64_t;
typedef long loff_t;
#endif
#ifndef __BADC_OFF_T
#define __BADC_OFF_T
// The file offset: the SDK's, WASI's and msvcrt's 64-bit long long, glibc's long.
#if defined(__BADC_WINDOWS__) || defined(__APPLE__) || defined(__wasi__)
typedef long long off_t;
#else
typedef long off_t;
#endif
#endif

typedef int pid_t;
// glibc and Darwin make the user and group ids unsigned; the Windows CRT
// defines neither.
#ifdef __BADC_WINDOWS__
typedef int uid_t;
typedef int gid_t;
#else
typedef unsigned int uid_t;
typedef unsigned int gid_t;
#endif
// The UCRT spells `mode_t` as `_mode_t`, an `unsigned short`, and the
// Windows `struct stat` carries `st_mode` at that width. Source that
// declares its own `mode_t` on Windows -- MSVC's headers leave it to
// the program -- then redefines the
// name to the same type, which C11 6.7p3 permits. glibc's is `unsigned
// int`, Darwin's `__uint16_t`.
#if defined(__BADC_WINDOWS__) || defined(__APPLE__)
typedef unsigned short mode_t;
#else
typedef unsigned int mode_t;
#endif
// `dev_t` is the device number. Its width is platform-defined and
// matters in struct layout (it sits in stat and in libc runtime state):
// 4 bytes on macOS (`int32_t`) and Windows (`unsigned int`), 8 on Linux
// (glibc `__dev_t` is `unsigned long`).
#if defined(__APPLE__)
typedef int dev_t;
#elif defined(__BADC_WINDOWS__)
typedef unsigned int dev_t;
#elif defined(__wasi__)
typedef unsigned long long dev_t;
#else
typedef unsigned long dev_t;
#endif
#ifdef __APPLE__
// Darwin device-number split: major in the high 8 bits, minor in the
// low 24 (sys/types.h). Linux uses a wider split via <sys/sysmacros.h>.
#define major(x)      ((int)(((unsigned int)(x) >> 24) & 0xff))
#define minor(x)      ((int)((x) & 0xffffff))
#define makedev(x, y) ((dev_t)(((x) << 24) | ((y) & 0xffffff)))
#endif
// BSD fixed-width unsigned aliases. Present on Linux and macOS; some
// platform sources (macOS file-attribute code) use them directly.
typedef unsigned char u_int8_t;
typedef unsigned short u_int16_t;
typedef unsigned int u_int32_t;
typedef __UINT64_TYPE__ u_int64_t;
// Classic BSD unsigned aliases (glibc exposes these under _DEFAULT_SOURCE,
// which _GNU_SOURCE enables). Used by network headers (net/eth.h's tcp/udp
// header structs spell fields `u_short`, `u_char`).
typedef unsigned char u_char;
typedef unsigned short u_short;
typedef unsigned int u_int;
typedef unsigned long u_long;
typedef __INT64_TYPE__ quad_t;
typedef __UINT64_TYPE__ u_quad_t;
// The file serial number: msvcrt's _ino_t, the SDK's __uint64_t, glibc's
// unsigned long.
#ifdef __BADC_WINDOWS__
typedef unsigned short ino_t;
typedef unsigned long long ino64_t;
#elif defined(__APPLE__) || defined(__wasi__)
typedef unsigned long long ino_t;
typedef unsigned long long ino64_t;
#else
typedef unsigned long ino_t;
typedef unsigned long ino64_t;
#endif
// The link count and the I/O block size: the SDK's uint16_t and int32_t,
// glibc's unsigned long and long on x86_64, unsigned int and int on aarch64.
#if defined(__APPLE__)
typedef unsigned short nlink_t;
typedef int blksize_t;
#elif defined(__linux__) && defined(__x86_64__)
typedef unsigned long nlink_t;
typedef long blksize_t;
#elif defined(__linux__)
typedef unsigned int nlink_t;
typedef int blksize_t;
#else
typedef int nlink_t;
typedef int blksize_t;
#endif
// The block count: the SDK's, WASI's and Windows's __int64_t, glibc's long.
#if defined(__BADC_WINDOWS__) || defined(__APPLE__) || defined(__wasi__)
typedef long long blkcnt_t;
typedef long long blkcnt64_t;
#else
typedef long blkcnt_t;
typedef long blkcnt64_t;
#endif
// Unsigned 32-bit in glibc and Darwin; Winsock's socklen_t is `int`.
#ifdef __BADC_WINDOWS__
typedef int id_t;
typedef unsigned int useconds_t;
#else
typedef unsigned int id_t;
typedef unsigned int useconds_t;
#endif
#ifdef __linux__
typedef long suseconds_t;
#else
typedef int suseconds_t;
#endif
#ifndef __BADC_CLOCKID_T
#define __BADC_CLOCKID_T
// The SDK's is an enum of non-negative clocks, unsigned as gcc and clang
// give such an enum.
#ifdef __APPLE__
typedef unsigned int clockid_t;
#else
typedef int clockid_t;
#endif
#endif
typedef int timer_id_t;
// statvfs block and inode counts: the SDK's are 32-bit, glibc LP64's are
// unsigned long.
#ifdef __BADC_WINDOWS__
typedef long long fsblkcnt_t;
typedef long long fsfilcnt_t;
#elif defined(__APPLE__)
typedef unsigned int fsblkcnt_t;
typedef unsigned int fsfilcnt_t;
#else
typedef unsigned long fsblkcnt_t;
typedef unsigned long fsfilcnt_t;
#endif
#ifdef __BADC_WINDOWS__
typedef int socklen_t;
#else
typedef unsigned int socklen_t;
#endif
typedef int key_t;

/* The Linux <sys/types.h> makes `fd_set` and the `FD_*` macros visible
** (under __USE_MISC, on by default), so POSIX code that reaches select()
** through <sys/types.h> alone -- without <sys/select.h> and without a
** configure-detected HAVE_SYS_SELECT_H -- still sees the type. The
** select surface is POSIX; on Windows `fd_set` comes from ws2_32, so
** the transitive include is gated off there. <sys/select.h> guards with
** `#pragma once`, so a direct include elsewhere stays a no-op. */
#ifndef __BADC_WINDOWS__
#include <sys/select.h>
#endif
