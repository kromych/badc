/* The UCRT's <time.h> declares _difftime64, _mktime64 and _mkgmtime64,
   which msvcrt.dll exports, and _get_timezone, which reports the
   `_timezone` the C library's conversions set. _mkgmtime64 inverts
   gmtime and _mktime64 inverts localtime. The exit code is the line of
   the first mismatch. Elsewhere the program exits 0. */

#ifdef _WIN32
#include <errno.h>
#include <time.h>

#define CHECK(c) \
    if (!(c)) \
        return __LINE__

int main(void) {
    struct tm tm = {0};
    tm.tm_year = 124;
    tm.tm_mon = 1;
    tm.tm_mday = 29;
    tm.tm_hour = 12;
    __time64_t t = _mkgmtime64(&tm);
    CHECK(t == 1709208000);
    CHECK(tm.tm_wday == 4 && tm.tm_yday == 59);
    time_t now = (time_t)t;
    struct tm local = *localtime(&now);
    CHECK(_mktime64(&local) == t);
    CHECK(_difftime64(t + 90, t) == 90.0);
    long seconds = -1;
    CHECK(_get_timezone(&seconds) == 0);
    CHECK(seconds == timezone);
    CHECK(_get_timezone(NULL) == EINVAL);
    return 0;
}
#else
int main(void) {
    return 0;
}
#endif
