/* An object compiled against the UCRT's headers reaches msvcrt.dll's
   streams, which badc's <stdio.h> names: __acrt_iob_func returns them, and
   the UCRT's stream formatters and scanners write to and read from them
   under the caller's options -- positional arguments for the _p formatters,
   a size after each %c, %s and %[ destination for the secure scanners, and
   the legacy wide specifiers, under which a wide function's %s is wide and
   its %S narrow. The exit code is the line of the first mismatch. Elsewhere
   the program exits 0. */

#ifdef _WIN32
#include <corecrt.h>
#include <stdarg.h>
#include <stdio.h>
#include <string.h>
#include <wchar.h>

// As the UCRT's corecrt_stdio_config.h defines them.
#define PRINTF_LEGACY_WIDE (1ULL << 2)
#define SCANF_SECURE (1ULL << 0)
#define SCANF_LEGACY_WIDE (1ULL << 1)

// As the UCRT's corecrt_stdio.h and corecrt_wstdio.h declare them.
FILE *__acrt_iob_func(unsigned index);
int __stdio_common_vfprintf(unsigned long long options, FILE *stream, const char *format,
                            _locale_t locale, va_list args);
int __stdio_common_vfprintf_p(unsigned long long options, FILE *stream, const char *format,
                              _locale_t locale, va_list args);
int __stdio_common_vfwprintf(unsigned long long options, FILE *stream, const wchar_t *format,
                             _locale_t locale, va_list args);
int __stdio_common_vfscanf(unsigned long long options, FILE *stream, const char *format,
                           _locale_t locale, va_list args);
int __stdio_common_vfwscanf(unsigned long long options, FILE *stream, const wchar_t *format,
                            _locale_t locale, va_list args);

#define CHECK(c)             \
    do {                     \
        if (!(c))            \
            return __LINE__; \
    } while (0)

// The UCRT's inline fprintf, _fprintf_p, fwprintf, fscanf and fwscanf.
#define CALL(entry, options, stream, format)                       \
    va_list ap;                                                    \
    va_start(ap, format);                                          \
    int r = entry(options, stream, format, NULL, ap);              \
    va_end(ap);                                                    \
    return r
static int print(FILE *s, const char *f, ...) { CALL(__stdio_common_vfprintf, 0, s, f); }
static int print_p(FILE *s, const char *f, ...) { CALL(__stdio_common_vfprintf_p, 0, s, f); }
static int wprint(unsigned long long o, FILE *s, const wchar_t *f, ...) {
    CALL(__stdio_common_vfwprintf, o, s, f);
}
static int scan(unsigned long long o, FILE *s, const char *f, ...) {
    CALL(__stdio_common_vfscanf, o, s, f);
}
static int wscan(unsigned long long o, FILE *s, const wchar_t *f, ...) {
    CALL(__stdio_common_vfwscanf, o, s, f);
}

static FILE *fresh(FILE *f) {
    if (f)
        fclose(f);
    return tmpfile();
}

static int reads(FILE *f, const char *text) {
    char line[64] = "";
    rewind(f);
    return fgets(line, sizeof line, f) && !strcmp(line, text);
}

int main(void) {
    CHECK(__acrt_iob_func(0) == stdin && __acrt_iob_func(1) == stdout &&
          __acrt_iob_func(2) == stderr);
    CHECK(print(__acrt_iob_func(1), "%s\n", "written to stdout") == 18);
    CHECK(fflush(__acrt_iob_func(1)) == 0 && !ferror(stdout));

    FILE *f = fresh(NULL);
    CHECK(f && print(f, "%d-%s", 42, "x") == 4 && reads(f, "42-x"));
    CHECK((f = fresh(f)) && print_p(f, "%2$s-%1$d", 42, "x") == 4 && reads(f, "x-42"));

    wchar_t w[16] = L"";
    CHECK((f = fresh(f)) && wprint(PRINTF_LEGACY_WIDE, f, L"%s|%S", L"wide", "narrow") == 11);
    rewind(f);
    CHECK(fgetws(w, 16, f) && !wcscmp(w, L"wide|narrow"));
    CHECK((f = fresh(f)) && wprint(0, f, L"%s|%S", "narrow", L"wide") == 11);
    rewind(f);
    CHECK(fgetws(w, 16, f) && !wcscmp(w, L"narrow|wide"));

    char s[8] = "", small[3] = "?", c = 0;
    int n = 0;
    CHECK((f = fresh(f)) && fputs("hello z 7 toolong", f) >= 0);
    rewind(f);
    CHECK(scan(SCANF_SECURE, f, "%s %c %d", s, 8, &c, 1, &n) == 3 && !strcmp(s, "hello") &&
          c == 'z' && n == 7);
    CHECK(scan(SCANF_SECURE, f, "%s", small, 3) == 0 && small[0] == 0);

    char narrow[8] = "";
    CHECK((f = fresh(f)) && fputws(L"wide narrow", f) >= 0);
    rewind(f);
    CHECK(wscan(SCANF_LEGACY_WIDE, f, L"%s %S", w, narrow) == 2 && !wcscmp(w, L"wide") &&
          !strcmp(narrow, "narrow"));
    fclose(f);
    return 0;
}
#else
int main(void) { return 0; }
#endif
