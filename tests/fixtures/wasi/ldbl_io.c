#include <errno.h>
#include <float.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>

#define CHECK(test) do { if (!(test)) { puts(#test); return 1; } } while (0)

static int shows(long double x, const char *fmt, const char *want) {
    char s[200];
    int n = snprintf(s, sizeof s, fmt, x);
    if (n == (int)strlen(want) && !strcmp(s, want)) return 1;
    printf("%s gave %s, expected %s\n", fmt, s, want);
    return 0;
}

int main(void) {
    long double third = 1.0L / 3;
    CHECK(shows(third, "%.30Lf", "0.333333333333333333333333333333"));
    CHECK(shows(third, "%La", "0x1.5555555555555555555555555555p-2"));
    char *end;
    long double x = strtold("0.1000000000000000000000000000001!", &end);
    CHECK(*end == '!');
    CHECK(shows(x, "%.35Lg", "0.1000000000000000000000000000001"));
    CHECK(shows(x, "%#.35Lg", "0.10000000000000000000000000000010000"));
    CHECK(shows(LDBL_MAX, "%.36Le", "1.189731495357231765085759326628007016e+4932"));
    CHECK(shows(LDBL_MIN, "%.36LE", "3.362103143112093506262677817321752603E-4932"));
    CHECK(shows(-0.0L, "%LA", "-0X0P+0"));
    CHECK(shows(strtold("-inf", 0), "%08LA", "    -INF"));
    CHECK(shows(strtold("nan", 0), "%LF", "NAN"));
    CHECK(shows(0x1.28p0L, "%+012.1La", "+0x0001.2p+0"));
    CHECK(shows(0x1.18p0L, "%-12.1La", "0x1.2p+0    "));

    // 1 + 2^-113 is halfway between 1 and its successor.
#define HALF "1.00000000000000000000000000000000009629649721936179265279889712924636592690508241076940976199693977832794189453125"
    long double next = 0x1.0000000000000000000000000001p0L;
    CHECK(strtold(HALF, 0) == 1);
    CHECK(strtold(HALF "1", 0) == next);
    CHECK(strtold("0x1.00000000000000000000000000008p0", 0) == 1);
    CHECK(strtold("0x1.000000000000000000000000000080001p0", 0) == next);
    wchar_t *wend;
    CHECK(wcstold(L"0x1.0000000000000000000000000001p0?", &wend) == next);
    CHECK(*wend == L'?');

    static char buf[16500];
    long double tiny = 0x1p-16494L;
    CHECK(snprintf(buf, sizeof buf, "%.16494Lf", tiny) == 16496);
    CHECK(strtold(buf, &end) == tiny && !*end);
    CHECK(snprintf(buf, sizeof buf, "%.0Lf", LDBL_MAX) == 4933);
    CHECK(strtold(buf, &end) == LDBL_MAX && !*end);
    errno = 0;
    CHECK(strtold("0x1p-16495", 0) == 0 && errno == ERANGE);
    CHECK(strtold("4e-4966", 0) == tiny);
    errno = 0;
    CHECK(shows(strtold("1e5000", 0), "%La", "inf") && errno == ERANGE);

    // The shared conversion rounds to each destination's own grid.
    CHECK(strtod("0x1p-1074", 0) == 0x1p-1074);
    CHECK(strtof("0x1p-149", 0) == 0x1p-149f);
    CHECK(strtof("1.00000005960464477539062501", 0) == 0x1.000002p0f);
    return 0;
}
