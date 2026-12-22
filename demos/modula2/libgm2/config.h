/* configure's results for the libgm2 files demos/modula2/libgm2.py builds. */
#define HAVE_CTIME 1
#define HAVE_ERRNO_H 1
#define HAVE_FCNTL_H 1
#define HAVE_LIMITS_H 1
#define HAVE_MATH_H 1
#define HAVE_SIGNBIT 1
#define HAVE_STDARG_H 1
#define HAVE_STDDEF_H 1
#define HAVE_STDIO_H 1
#define HAVE_STDLIB_H 1
#define HAVE_STRING_H 1
#define HAVE_STRTOLD 1
#define HAVE_STRUCT_STAT 1
#define HAVE_SYS_STAT_H 1
#define HAVE_SYS_TYPES_H 1
#define HAVE_TIME_H 1
#define HAVE_WCHAR_H 1
#if defined(_MSC_VER) && !defined(__clang__)
/* cl has no constructor attribute; the constructors register empty initializers. */
#define __attribute__(x)
#endif
#if !defined(_WIN32)
#define HAVE_CFMAKERAW 1
#define HAVE_PWD_H 1
#define HAVE_SIGNAL_H 1
#define HAVE_STRINGS_H 1
#define HAVE_SYS_ERRNO_H 1
#define HAVE_TERMIOS_H 1
#define HAVE_UNISTD_H 1
#endif
