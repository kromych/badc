// The C libraries' extensions their headers declare: Darwin's loaded-image
// and section lookups, __sincos, arc4random and syscall, glibc's sincos,
// and timegm (C23 7.29.2.4) on both.

#ifndef _GNU_SOURCE
#define _GNU_SOURCE 1
#endif
#include <math.h>
#include <stdlib.h>
#include <time.h>
#include <unistd.h>
#ifdef __APPLE__
#include <mach-o/dyld.h>
#include <mach-o/getsect.h>
#endif

int main(void) {
#ifdef __APPLE__
    const struct mach_header_64 *mh = (const struct mach_header_64 *)_dyld_get_image_header(0);
    unsigned long size = 0;
    if (_dyld_image_count() == 0 || !mh || !_dyld_get_image_name(0))
        return 1;
    (void)_dyld_get_image_vmaddr_slide(0);
    if (!getsegbyname("__TEXT") || !getsectiondata(mh, "__TEXT", "__text", &size) || !size)
        return 2;
    double s, c;
    float sf, cf;
    unsigned char bytes[16];
    __sincos(0.0, &s, &c);
    __sincosf(0.0f, &sf, &cf);
    arc4random_buf(bytes, sizeof bytes);
    if (s != 0.0 || c != 1.0 || sf != 0.0f || cf != 1.0f || arc4random_uniform(10) >= 10)
        return 3;
    // SYS_getpid
    if (syscall(20) != getpid())
        return 4;
#else
    double s, c;
    float sf, cf;
    long double sl, cl;
    sincos(0.0, &s, &c);
    sincosf(0.0f, &sf, &cf);
    sincosl(0.0L, &sl, &cl);
    if (s != 0.0 || c != 1.0 || sf != 0.0f || cf != 1.0f || sl != 0.0L || cl != 1.0L)
        return 5;
#endif
    struct tm tm = {0};
    tm.tm_year = 70;
    tm.tm_mday = 2;
    if (timegm(&tm) != 86400)
        return 6;
    return 0;
}
