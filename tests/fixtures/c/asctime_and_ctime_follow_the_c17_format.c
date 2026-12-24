// C17 7.27.3.1: asctime writes "%.3s %.3s%3d %.2d:%.2d:%.2d %d\n", the day
// of the month padded with a space; 7.27.3.2: ctime(timer) is
// asctime(localtime(timer)).

#define _POSIX_C_SOURCE 200809L
#include <stdio.h>
#include <string.h>
#include <time.h>

int main(void) {
    static const char days[7][4] = {"Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"};
    for (int mday = 1; mday <= 31; ++mday) {
        struct tm tm = {0};
        tm.tm_sec = 13;
        tm.tm_min = 42;
        tm.tm_hour = 3;
        tm.tm_mday = mday;
        tm.tm_year = 11;
        tm.tm_wday = mday % 7;
        char want[32];
        snprintf(want, sizeof want, "%.3s Jan%3d 03:42:13 1911\n", days[mday % 7], mday);
        if (strcmp(asctime(&tm), want) != 0)
            return mday;
#if !defined(_WIN32) || defined(_POSIX_THREAD_SAFE_FUNCTIONS)
        char buf[26];
        if (asctime_r(&tm, buf) != buf || strcmp(buf, want) != 0)
            return 32;
#endif
    }
    time_t t = 1315194133;
    char want[26];
    strcpy(want, asctime(localtime(&t)));
    if (strcmp(ctime(&t), want) != 0)
        return 33;
    return 0;
}
