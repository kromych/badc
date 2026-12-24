// C17/POSIX <time.h> and <sys/time.h> over WASI Preview 1 clocks and poll.

#ifdef __wasi__

#include <errno.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>

extern int __wasi_errno_to_posix(int w);

#define WASI_IMPORT(name) \
    __attribute__((import_module("wasi_snapshot_preview1"), import_name(name)))

#ifdef __wasm64__
extern int __wasi_raw_clock_res_get(unsigned int id, uint32_t resolution)
    WASI_IMPORT("clock_res_get");
extern int __wasi_raw_clock_time_get(unsigned int id, unsigned long long precision, uint32_t time)
    WASI_IMPORT("clock_time_get");
extern int __wasi_raw_poll_oneoff(uint32_t in, uint32_t out, uint32_t nsubscriptions,
                                  uint32_t nevents) WASI_IMPORT("poll_oneoff");

static int __wasi_clock_res_get(unsigned int id, unsigned long long *resolution) {
    return __wasi_raw_clock_res_get(id, (uint32_t)(uintptr_t)resolution);
}
static int __wasi_clock_time_get(unsigned int id, unsigned long long precision,
                                 unsigned long long *time) {
    return __wasi_raw_clock_time_get(id, precision, (uint32_t)(uintptr_t)time);
}
static int __wasi_poll_oneoff(const void *in, void *out, size_t nsubscriptions, size_t *nevents) {
    uint32_t n = 0;
    int rc = __wasi_raw_poll_oneoff((uint32_t)(uintptr_t)in, (uint32_t)(uintptr_t)out,
                                    (uint32_t)nsubscriptions, (uint32_t)(uintptr_t)&n);
    *nevents = n;
    return rc;
}
#else
extern int __wasi_clock_res_get(unsigned int id, unsigned long long *resolution)
    WASI_IMPORT("clock_res_get");
extern int __wasi_clock_time_get(unsigned int id, unsigned long long precision,
                                 unsigned long long *time) WASI_IMPORT("clock_time_get");
extern int __wasi_poll_oneoff(const void *in, void *out, size_t nsubscriptions, size_t *nevents)
    WASI_IMPORT("poll_oneoff");
#endif

char *tzname[2] = {"UTC", "UTC"};
long timezone = 0;
int daylight = 0;

void tzset(void) {}

static int map_clock_id(clockid_t clk_id, unsigned int *out) {
    switch (clk_id) {
        case CLOCK_REALTIME: *out = 0; return 0;
        case CLOCK_MONOTONIC:
        case CLOCK_MONOTONIC_RAW: *out = 1; return 0;
        case CLOCK_PROCESS_CPUTIME_ID: *out = 2; return 0;
        case CLOCK_THREAD_CPUTIME_ID: *out = 3; return 0;
        default: return -1;
    }
}

int clock_gettime(clockid_t clk_id, struct timespec *ts) {
    unsigned int wid = 0;
    if (!ts || map_clock_id(clk_id, &wid) != 0) {
        errno = EINVAL;
        return -1;
    }
    unsigned long long ns = 0;
    int rc = __wasi_clock_time_get(wid, 1ULL, &ns);
    if (rc != 0) {
        errno = __wasi_errno_to_posix(rc);
        return -1;
    }
    ts->tv_sec = (time_t)(ns / 1000000000ULL);
    ts->tv_nsec = (long)(ns % 1000000000ULL);
    return 0;
}

int clock_getres(clockid_t clk_id, struct timespec *res) {
    unsigned int wid = 0;
    if (map_clock_id(clk_id, &wid) != 0) {
        errno = EINVAL;
        return -1;
    }
    unsigned long long ns = 0;
    int rc = __wasi_clock_res_get(wid, &ns);
    if (rc != 0) {
        errno = __wasi_errno_to_posix(rc);
        return -1;
    }
    if (res) {
        res->tv_sec = (time_t)(ns / 1000000000ULL);
        res->tv_nsec = (long)(ns % 1000000000ULL);
    }
    return 0;
}

int clock_settime(clockid_t clk_id, const struct timespec *ts) {
    (void)clk_id;
    (void)ts;
    errno = EPERM;
    return -1;
}

int timespec_get(struct timespec *ts, int base) {
    if (base != TIME_UTC || !ts) return 0;
    return clock_gettime(CLOCK_REALTIME, ts) == 0 ? base : 0;
}

int gettimeofday(struct timeval *restrict tv, void *restrict tz) {
    (void)tz;
    if (!tv) return 0;
    struct timespec ts;
    if (clock_gettime(CLOCK_REALTIME, &ts) != 0) return -1;
    tv->tv_sec = ts.tv_sec;
    tv->tv_usec = ts.tv_nsec / 1000L;
    return 0;
}

time_t time(time_t *out) {
    struct timespec ts;
    if (clock_gettime(CLOCK_REALTIME, &ts) != 0) return (time_t)-1;
    if (out) *out = ts.tv_sec;
    return ts.tv_sec;
}

clock_t clock(void) {
    unsigned long long ns = 0;
    if (__wasi_clock_time_get(2U, 1ULL, &ns) != 0 && __wasi_clock_time_get(1U, 1ULL, &ns) != 0) {
        return (clock_t)-1;
    }
    return (clock_t)(ns / 1000ULL);
}

double difftime(time_t t1, time_t t0) { return (double)(t1 - t0); }

struct wasi_sub_clock {
    unsigned long long userdata;
    unsigned char tag;
    unsigned char pad0[7];
    unsigned int clock_id;
    unsigned int pad1;
    unsigned long long timeout;
    unsigned long long precision;
    unsigned short flags;
    unsigned char pad2[6];
};

struct wasi_event {
    unsigned long long userdata;
    unsigned short error;
    unsigned char type;
    unsigned char pad[21];
};

int clock_nanosleep(clockid_t clk_id, int flags, const struct timespec *req,
                    struct timespec *rem) {
    (void)rem;
    unsigned int wid = 0;
    if (!req || req->tv_sec < 0 || req->tv_nsec < 0 || req->tv_nsec >= 1000000000L ||
        map_clock_id(clk_id, &wid) != 0) {
        return EINVAL;
    }
    unsigned long long timeout =
        (unsigned long long)req->tv_sec * 1000000000ULL + (unsigned long long)req->tv_nsec;
    unsigned long long now = 0;
    int rc = __wasi_clock_time_get(wid, 1ULL, &now);
    if (rc != 0) {
        return __wasi_errno_to_posix(rc);
    }
    unsigned long long deadline = (flags & TIMER_ABSTIME) ? timeout : now + timeout;
    // POSIX has the sleep last the whole interval; a clock subscription
    // may end before its timeout, so the poll repeats until the deadline.
    while (now < deadline) {
        struct wasi_sub_clock sub;
        struct wasi_event ev;
        memset(&sub, 0, sizeof(sub));
        sub.clock_id = wid;
        sub.timeout = deadline - now;
        sub.precision = 1ULL;
        size_t nev = 0;
        rc = __wasi_poll_oneoff(&sub, &ev, 1, &nev);
        if (rc == 0) {
            rc = __wasi_clock_time_get(wid, 1ULL, &now);
        }
        if (rc != 0) {
            return __wasi_errno_to_posix(rc);
        }
    }
    return 0;
}

int nanosleep(const struct timespec *req, struct timespec *rem) {
    int err = clock_nanosleep(CLOCK_MONOTONIC, 0, req, rem);
    if (err != 0) {
        errno = err;
        return -1;
    }
    return 0;
}

int usleep(unsigned int usec) {
    struct timespec ts;
    ts.tv_sec = (time_t)(usec / 1000000U);
    ts.tv_nsec = (long)((usec % 1000000U) * 1000U);
    return nanosleep(&ts, 0);
}

unsigned int sleep(unsigned int seconds) {
    struct timespec ts = {(time_t)seconds, 0};
    return nanosleep(&ts, 0) == 0 ? 0U : seconds;
}

// ---- Civil calendar conversions (Howard Hinnant's exact algorithms) ----

static int is_leap_year(long long y) {
    return (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0);
}

static long long days_from_civil(long long y, unsigned int m, unsigned int d) {
    y -= m <= 2;
    long long era = (y >= 0 ? y : y - 399) / 400;
    unsigned int yoe = (unsigned int)(y - era * 400);
    unsigned int doy = (153U * (m + (m > 2 ? (unsigned int)-3 : 9U)) + 2U) / 5U + d - 1U;
    unsigned int doe = yoe * 365U + yoe / 4U - yoe / 100U + doy;
    return era * 146097LL + (long long)doe - 719468LL;
}

struct tm *gmtime_r(const time_t *t, struct tm *out) {
    if (!t || !out) return 0;
    long long secs = (long long)*t;
    long long days = secs >= 0 ? secs / 86400LL : (secs - 86399LL) / 86400LL;
    long long rem = secs - days * 86400LL;
    out->tm_hour = (int)(rem / 3600LL);
    rem %= 3600LL;
    out->tm_min = (int)(rem / 60LL);
    out->tm_sec = (int)(rem % 60LL);

    long long wday = (days + 4LL) % 7LL;
    if (wday < 0) wday += 7LL;
    out->tm_wday = (int)wday;

    long long z = days + 719468LL;
    long long era = (z >= 0 ? z : z - 146096LL) / 146097LL;
    unsigned int doe = (unsigned int)(z - era * 146097LL);
    unsigned int yoe = (doe - doe / 1460U + doe / 36524U - doe / 146096U) / 365U;
    long long y = (long long)yoe + era * 400LL;
    unsigned int doy = doe - (365U * yoe + yoe / 4U - yoe / 100U);
    unsigned int mp = (5U * doy + 2U) / 153U;
    unsigned int d = doy - (153U * mp + 2U) / 5U + 1U;
    unsigned int m = mp + (mp < 10U ? 3U : (unsigned int)-9);
    y += (m <= 2U);

    static const int mdays_cum[12] = {0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334};
    out->tm_year = (int)(y - 1900LL);
    out->tm_mon = (int)(m - 1U);
    out->tm_mday = (int)d;
    out->tm_yday = mdays_cum[out->tm_mon] + (int)d - 1 + (out->tm_mon >= 2 && is_leap_year(y));
    out->tm_isdst = 0;
    out->tm_gmtoff = 0;
    out->tm_zone = "UTC";
    return out;
}

struct tm *localtime_r(const time_t *t, struct tm *out) { return gmtime_r(t, out); }

struct tm *gmtime(const time_t *t) {
    static struct tm buf;
    return gmtime_r(t, &buf);
}

struct tm *localtime(const time_t *t) {
    static struct tm buf;
    return localtime_r(t, &buf);
}

time_t mktime(struct tm *tm) {
    if (!tm) return (time_t)-1;
    long long y = (long long)tm->tm_year + 1900LL;
    long long m = (long long)tm->tm_mon;
    if (m < 0 || m >= 12) {
        long long dy = m >= 0 ? m / 12LL : (m - 11LL) / 12LL;
        y += dy;
        m -= dy * 12LL;
    }
    long long days = days_from_civil(y, (unsigned int)(m + 1LL), 1U) + (long long)(tm->tm_mday - 1);
    long long total = days * 86400LL + (long long)tm->tm_hour * 3600LL +
                      (long long)tm->tm_min * 60LL + (long long)tm->tm_sec;
    time_t res = (time_t)total;
    gmtime_r(&res, tm);
    return res;
}

static const char *const WDAY_ABBR[7] = {"Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"};
static const char *const WDAY_FULL[7] = {
    "Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"
};
static const char *const MON_ABBR[12] = {
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"
};
static const char *const MON_FULL[12] = {
    "January", "February", "March", "April", "May", "June",
    "July", "August", "September", "October", "November", "December"
};

char *asctime_r(const struct tm *restrict tm, char *restrict buf) {
    if (!tm || !buf) return 0;
    const char *wd = (tm->tm_wday >= 0 && tm->tm_wday < 7) ? WDAY_ABBR[tm->tm_wday] : "???";
    const char *mo = (tm->tm_mon >= 0 && tm->tm_mon < 12) ? MON_ABBR[tm->tm_mon] : "???";
    snprintf(buf, 26, "%.3s %.3s%3d %.2d:%.2d:%.2d %d\n", wd, mo, tm->tm_mday, tm->tm_hour,
             tm->tm_min, tm->tm_sec, 1900 + tm->tm_year);
    return buf;
}

char *asctime(const struct tm *tm) {
    static char buf[26];
    return asctime_r(tm, buf);
}

char *ctime_r(const time_t *t, char *buf) {
    struct tm tm;
    if (!localtime_r(t, &tm)) return 0;
    return asctime_r(&tm, buf);
}

char *ctime(const time_t *t) {
    static char buf[26];
    return ctime_r(t, buf);
}

static int append_str(char *dst, size_t max, size_t *pos, const char *s) {
    while (*s) {
        if (*pos + 1U >= max) return 0;
        dst[(*pos)++] = *s++;
    }
    return 1;
}

size_t strftime(char *buf, size_t max, const char *fmt, const struct tm *tm) {
    if (!buf || max == 0 || !fmt || !tm) return 0;
    size_t pos = 0;
    char tmp[64];
    for (; *fmt; fmt++) {
        if (*fmt != '%') {
            if (pos + 1U >= max) return 0;
            buf[pos++] = *fmt;
            continue;
        }
        fmt++;
        if (*fmt == 'E' || *fmt == 'O') fmt++;
        if (!*fmt) break;
        const char *s = tmp;
        switch (*fmt) {
            case '%': s = "%"; break;
            case 'n': s = "\n"; break;
            case 't': s = "\t"; break;
            case 'a': s = (tm->tm_wday >= 0 && tm->tm_wday < 7) ? WDAY_ABBR[tm->tm_wday] : ""; break;
            case 'A': s = (tm->tm_wday >= 0 && tm->tm_wday < 7) ? WDAY_FULL[tm->tm_wday] : ""; break;
            case 'b':
            case 'h': s = (tm->tm_mon >= 0 && tm->tm_mon < 12) ? MON_ABBR[tm->tm_mon] : ""; break;
            case 'B': s = (tm->tm_mon >= 0 && tm->tm_mon < 12) ? MON_FULL[tm->tm_mon] : ""; break;
            case 'Y': snprintf(tmp, sizeof(tmp), "%04d", tm->tm_year + 1900); break;
            case 'y': snprintf(tmp, sizeof(tmp), "%02d", (tm->tm_year + 1900) % 100); break;
            case 'C': snprintf(tmp, sizeof(tmp), "%02d", (tm->tm_year + 1900) / 100); break;
            case 'm': snprintf(tmp, sizeof(tmp), "%02d", tm->tm_mon + 1); break;
            case 'd': snprintf(tmp, sizeof(tmp), "%02d", tm->tm_mday); break;
            case 'e': snprintf(tmp, sizeof(tmp), "%2d", tm->tm_mday); break;
            case 'H': snprintf(tmp, sizeof(tmp), "%02d", tm->tm_hour); break;
            case 'I': {
                int h = tm->tm_hour % 12;
                snprintf(tmp, sizeof(tmp), "%02d", h == 0 ? 12 : h);
                break;
            }
            case 'M': snprintf(tmp, sizeof(tmp), "%02d", tm->tm_min); break;
            case 'S': snprintf(tmp, sizeof(tmp), "%02d", tm->tm_sec); break;
            case 'p': s = tm->tm_hour < 12 ? "AM" : "PM"; break;
            case 'j': snprintf(tmp, sizeof(tmp), "%03d", tm->tm_yday + 1); break;
            case 'w': snprintf(tmp, sizeof(tmp), "%d", tm->tm_wday); break;
            case 'u': snprintf(tmp, sizeof(tmp), "%d", tm->tm_wday == 0 ? 7 : tm->tm_wday); break;
            case 'F':
                snprintf(tmp, sizeof(tmp), "%04d-%02d-%02d", tm->tm_year + 1900, tm->tm_mon + 1,
                         tm->tm_mday);
                break;
            case 'T':
            case 'X':
                snprintf(tmp, sizeof(tmp), "%02d:%02d:%02d", tm->tm_hour, tm->tm_min, tm->tm_sec);
                break;
            case 'R': snprintf(tmp, sizeof(tmp), "%02d:%02d", tm->tm_hour, tm->tm_min); break;
            case 'D':
            case 'x':
                snprintf(tmp, sizeof(tmp), "%02d/%02d/%02d", tm->tm_mon + 1, tm->tm_mday,
                         (tm->tm_year + 1900) % 100);
                break;
            case 'c': {
                const char *wd = (tm->tm_wday >= 0 && tm->tm_wday < 7) ? WDAY_ABBR[tm->tm_wday] : "";
                const char *mo = (tm->tm_mon >= 0 && tm->tm_mon < 12) ? MON_ABBR[tm->tm_mon] : "";
                snprintf(tmp, sizeof(tmp), "%s %s %2d %02d:%02d:%02d %04d", wd, mo, tm->tm_mday,
                         tm->tm_hour, tm->tm_min, tm->tm_sec, tm->tm_year + 1900);
                break;
            }
            case 'Z': s = "UTC"; break;
            case 'z': s = "+0000"; break;
            default:
                tmp[0] = '%';
                tmp[1] = *fmt;
                tmp[2] = '\0';
                break;
        }
        if (!append_str(buf, max, &pos, s)) return 0;
    }
    buf[pos] = '\0';
    return pos;
}

#endif /* __wasi__ */
