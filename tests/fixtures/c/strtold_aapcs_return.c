// AAPCS64 returns `long double` (IEEE binary128) in q0. A power of two
// has a zero low half, so a result read as binary64 from d0 would be 0;
// each parsed value converts to double exactly.
//
// Returns 0 on success; distinct nonzero codes flag each failure
// mode for diagnostics.

#include <stdio.h>
#include <stdlib.h>

int main(void) {
    // Powers of two are exact in both binary64 and binary128.
    long double v32 = strtold("4294967296", (char **)0);
    long double v64 = strtold("18446744073709551616", (char **)0);
    if ((double)v32 != 4294967296.0)             return 1;
    if ((double)v64 != 18446744073709551616.0)   return 2;

    // A negative value keeps its sign through the conversion.
    long double vn = strtold("-1024.0", (char **)0);
    if ((double)vn != -1024.0) return 3;

    // `%.0f` reads a `double`.
    char buf[32];
    int n = sprintf(buf, "%.0f", (double)v32);
    if (n <= 0) return 4;
    if (buf[0] != '4') return 5;

    return 0;
}
