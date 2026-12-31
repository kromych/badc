// sys/ioctl.h -- device control. The subset terminal-aware programs
// reach for: the window-size query.

#pragma once

#ifdef __APPLE__
#include <sys/ttycom.h>
#include <sys/filio.h>
#include <__badc_timeval.h>
#pragma dylib(libc, "/usr/lib/libSystem.B.dylib")
#pragma binding(libc::ioctl, "_ioctl")
// The BSD names of the window size: TIOCGSIZE fills ts_cols and ts_lines of a
// structure with the layout of `struct winsize`.
struct ttysize {
    unsigned short ts_lines;
    unsigned short ts_cols;
    unsigned short ts_xxx;
    unsigned short ts_yyy;
};
#define TIOCGSIZE TIOCGWINSZ
#define TIOCSSIZE TIOCSWINSZ
#else
// Terminal window size. ws_row / ws_col are the cell dimensions;
// the pixel fields are usually zero.
struct winsize {
    unsigned short ws_row;
    unsigned short ws_col;
    unsigned short ws_xpixel;
    unsigned short ws_ypixel;
};
#endif

#ifdef __linux__
#pragma dylib(libc, "libc.so.6")
#pragma binding(libc::ioctl, "ioctl")
#include <asm/ioctls.h>
// The modem lines, from glibc's <bits/ioctl-types.h>.
#define TIOCM_LE 0x001
#define TIOCM_DTR 0x002
#define TIOCM_RTS 0x004
#define TIOCM_ST 0x008
#define TIOCM_SR 0x010
#define TIOCM_CTS 0x020
#define TIOCM_CAR 0x040
#define TIOCM_CD TIOCM_CAR
#define TIOCM_RNG 0x080
#define TIOCM_RI TIOCM_RNG
#define TIOCM_DSR 0x100
#endif

#ifdef _WIN32
// No POSIX ioctl on Windows; console dimensions come from
// GetConsoleScreenBufferInfo in <windows.h>.
#define TIOCGWINSZ 0x5413
#endif

#ifndef _WIN32
// POSIX (XSH) and both target libcs declare ioctl variadic; Darwin's
// wrapper reads the argument via va_arg, so a fixed-arity prototype
// passes it where the callee does not look (Darwin arm64 takes
// variadic arguments from the stack).
int ioctl(int fd, unsigned long request, ...);
#endif
