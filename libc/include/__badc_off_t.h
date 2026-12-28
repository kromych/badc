// __badc_off_t.h -- `off_t`, which POSIX has both <stdio.h> and <sys/types.h>
// define: the 64-bit `long long` of the macOS SDK, WASI, and msvcrt, and
// glibc's `long`.

#ifndef __BADC_OFF_T
#define __BADC_OFF_T
#if defined(__BADC_WINDOWS__) || defined(__APPLE__) || defined(__wasi__)
typedef long long off_t;
#else
typedef long off_t;
#endif
#endif
