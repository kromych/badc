// <time.h>'s asctime and asctime_r on Windows, in C17's format (7.27.3.1),
// "%.3s %.3s%3d %.2d:%.2d:%.2d %d\n": msvcrt.dll's asctime pads the day of
// the month with a zero. A field outside the range 7.27.1 gives it, or a
// year longer than four characters, returns NULL with errno EINVAL or
// EOVERFLOW, as POSIX's asctime_r. The file compiles to nothing elsewhere;
// the native-link driver offers it like an archive member.

#ifdef _WIN32

#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <time.h>

static char *two_digits(char *p, int v, char pad) {
    *p++ = v < 10 ? pad : (char)('0' + v / 10);
    *p++ = (char)('0' + v % 10);
    return p;
}

char *asctime_r(const struct tm *restrict tm, char *restrict buf) {
    static const char days[] = "SunMonTueWedThuFriSat";
    static const char months[] = "JanFebMarAprMayJunJulAugSepOctNovDec";
    if (tm->tm_wday < 0 || tm->tm_wday > 6 || tm->tm_mon < 0 || tm->tm_mon > 11 ||
        tm->tm_mday < 1 || tm->tm_mday > 31 || tm->tm_hour < 0 || tm->tm_hour > 23 ||
        tm->tm_min < 0 || tm->tm_min > 59 || tm->tm_sec < 0 || tm->tm_sec > 60) {
        errno = EINVAL;
        return NULL;
    }
    if (tm->tm_year < -2899 || tm->tm_year > 8099) {
        errno = EOVERFLOW;
        return NULL;
    }
    char *p = buf;
    for (int i = 0; i < 3; ++i)
        *p++ = days[tm->tm_wday * 3 + i];
    *p++ = ' ';
    for (int i = 0; i < 3; ++i)
        *p++ = months[tm->tm_mon * 3 + i];
    *p++ = ' ';
    p = two_digits(p, tm->tm_mday, ' ');
    *p++ = ' ';
    p = two_digits(p, tm->tm_hour, '0');
    *p++ = ':';
    p = two_digits(p, tm->tm_min, '0');
    *p++ = ':';
    p = two_digits(p, tm->tm_sec, '0');
    *p++ = ' ';
    int year = tm->tm_year + 1900;
    if (year < 0) {
        *p++ = '-';
        year = -year;
    }
    char digits[4];
    int n = 0;
    do {
        digits[n++] = (char)('0' + year % 10);
        year /= 10;
    } while (year);
    while (n)
        *p++ = digits[--n];
    *p++ = '\n';
    *p = '\0';
    return buf;
}

char *__c5_asctime(const struct tm *tm) {
    static char buf[26];
    return asctime_r(tm, buf);
}

// The plain names, which answer a program that declares one itself when no
// library on the line exports it (__badc_crt.h).
__typeof__(__c5_asctime) __c5_weak_asctime __asm__("asctime")
    __attribute__((weak, alias("__c5_asctime")));

#endif
