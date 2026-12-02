/* MSVC low-level I/O (<io.h>). Underscored POSIX-shaped calls over
** msvcrt. The C99-visible stream API lives in <stdio.h>; this header
** carries the fd-level surface Windows sources reach for directly. */
#pragma once

#ifdef _WIN32

#include <stddef.h>
#include <__badc_wio.h>

#pragma dylib(msvcrt, "msvcrt.dll")
#pragma binding(msvcrt::_open,    "_open")
#pragma binding(msvcrt::_sopen,   "_sopen")
#pragma binding(msvcrt::_sopen_s, "_sopen_s")
#pragma binding(msvcrt::_close,   "_close")
#pragma binding(msvcrt::_read,    "_read")
#pragma binding(msvcrt::_write,   "_write")
#pragma binding(msvcrt::_lseek,   "_lseek")
#pragma binding(msvcrt::_lseeki64, "_lseeki64")
#pragma binding(msvcrt::_unlink,  "_unlink")
#pragma binding(msvcrt::_chmod,   "_chmod")
#pragma binding(msvcrt::_dup,     "_dup")
#pragma binding(msvcrt::_dup2,    "_dup2")
#pragma binding(msvcrt::_isatty,  "_isatty")
#pragma binding(msvcrt::_setmode, "_setmode")
#pragma binding(msvcrt::_access,  "_access")
#pragma binding(msvcrt::_commit,  "_commit")
#pragma binding(msvcrt::_findclose, "_findclose")
#pragma binding(msvcrt::open,     "_open")
#pragma binding(msvcrt::lseek,    "_lseek")
#ifndef _MSC_VER
#pragma binding(msvcrt::mkdir,    "_mkdir")
#pragma binding(msvcrt::rmdir,    "_rmdir")
#pragma binding(msvcrt::chdir,    "_chdir")
#endif
#pragma binding(msvcrt::chmod,    "_chmod")
#pragma binding(msvcrt::mktemp,   "_mktemp")

// The mode is read only with _O_CREAT.
int       _open(const char *path, int oflag, ...);
int       _sopen(const char *path, int oflag, int shflag, ...);
int       _sopen_s(int *pfh, const char *path, int oflag, int shflag, int pmode);
int       _close(int fd);
int       _read(int fd, void *buf, unsigned int count);
int       _write(int fd, const void *buf, unsigned int count);
long      _lseek(int fd, long offset, int origin);
long long _lseeki64(int fd, long long offset, int origin);
int       _unlink(const char *path);
int       _chmod(const char *path, int mode);
int       _dup(int fd);
int       _dup2(int fd1, int fd2);
int       _isatty(int fd);
int       _setmode(int fd, int mode);
int       _access(const char *path, int mode);
int       _commit(int fd);
int       _findclose(__INTPTR_TYPE__ _FindHandle);
// The POSIX spellings, which <unistd.h> reaches through this header.
int       open(const char *path, int oflag, ...);
long      lseek(int fd, long offset, int origin);
#ifndef _MSC_VER
// The CRT's directory calls under their POSIX names, as mingw-w64 declares
// them here (MSVC declares them only in <direct.h>); mkdir takes no mode.
int       mkdir(const char *path);
int       rmdir(const char *path);
int       chdir(const char *path);
#endif
int       chmod(const char *path, int mode);
char     *mktemp(char *templ);

#include <corecrt.h>
// The bounds-checked forms <tchar.h>'s _s mappings reach, with mingw-w64's
// prototypes (sec_api/*_s.h); msvcrt.dll exports each on both targets.
#pragma binding(msvcrt::_access_s, "_access_s")
errno_t _access_s(const char *_Filename, int _AccessMode);
#pragma binding(msvcrt::_mktemp_s, "_mktemp_s")
errno_t _mktemp_s(char *_TemplateName, size_t _Size);

#define _S_IREAD  0x0100
#define _S_IWRITE 0x0080

// File attribute constants returned by _findfirst / _wfindfirst.
#define _A_NORMAL 0x00
#define _A_RDONLY 0x01
#define _A_HIDDEN 0x02
#define _A_SYSTEM 0x04
#define _A_SUBDIR 0x10
#define _A_ARCH   0x20

#endif
