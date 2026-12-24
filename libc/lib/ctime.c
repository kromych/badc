// <time.h>'s ctime and ctime_r on Windows: asctime(localtime(timer)) (C17
// 7.27.3.2) over msvcrt.dll's localtime, which keeps its result per thread,
// and libc/lib/asctime.c's asctime. The file compiles to nothing elsewhere;
// the native-link driver offers it like an archive member.

#ifdef _WIN32

#define _POSIX_C_SOURCE 200809L
#include <time.h>

char *__c5_ctime(const time_t *t) {
    struct tm *tm = localtime(t);
    return tm ? asctime(tm) : NULL;
}

char *ctime_r(const time_t *t, char *buf) {
    struct tm *tm = localtime(t);
    return tm ? asctime_r(tm, buf) : NULL;
}

// The plain names, which answer a program that declares one itself when no
// library on the line exports it (__badc_crt.h).
__typeof__(__c5_ctime) __c5_weak_ctime __asm__("ctime")
    __attribute__((weak, alias("__c5_ctime")));

#endif
