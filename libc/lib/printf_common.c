// The numeric locale and the format pre-pass of the printf families of
// <stdio.h> and <wchar.h> on Windows, libc/lib/printf_ext.c and
// wprintf_ext.c. Elsewhere the file is empty; the link offers it like an
// archive member.

#ifdef _WIN32

#include <math.h>
#include <stdarg.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>

#pragma dylib(ucrtbase, "ucrtbase.dll")
#pragma binding(ucrtbase::__c5_ucrt_set_printf_count_output, "_set_printf_count_output")
int __c5_ucrt_set_printf_count_output(int enable);
void *__c5_ucrt_numeric_locale(void);

// ucrtbase refuses %n until a program asks for it; C99 7.19.6.1p8 has it.
void *__c5_printf_locale(void) {
    static int counting;
    if (!__atomic_load_n(&counting, __ATOMIC_ACQUIRE)) {
        __c5_ucrt_set_printf_count_output(1);
        __atomic_store_n(&counting, 1, __ATOMIC_RELEASE);
    }
    return __c5_ucrt_numeric_locale();
}

// C99 7.19.6.1p8: the `#` flag shapes finite values only, while the UCRT
// writes `%#.0e` of an infinity as `i.nf`. The format, of `wide` units,
// with the `#` taken off each floating conversion whose argument is an
// infinity or a NaN, reading the arguments as the conversions consume them;
// `format` itself when there is none, NULL when out of memory.
const void *__c5_finite_sharp(const void *format, int wide, va_list ap) {
    const unsigned char *n8 = format;
    const wchar_t *n16 = format;
#define AT(i) (wide ? (unsigned)n16[i] : (unsigned)n8[i])
#define IN(set, c) ((c) && (c) < 128 && strchr(set, (int)(c)))
    va_list a;
    va_copy(a, ap);
    size_t drops[16], ndrops = 0, len = 0;
    for (size_t i = 0; AT(i); i++) {
        if (AT(i) != '%')
            continue;
        size_t sharp = 0, k = i + 1;
        for (; IN("-+ #0", AT(k)); k++)
            sharp = AT(k) == '#' ? k : sharp;
        for (; AT(k) == '*' || AT(k) == '.' || (AT(k) >= '0' && AT(k) <= '9'); k++)
            if (AT(k) == '*')
                (void)va_arg(a, int);
        int big = 0;
        for (; IN("hljztLIw36", AT(k)); k++)
            big |= AT(k) == 'l' || AT(k) == 'j' || AT(k) == 'z' || AT(k) == 't' || AT(k) == 'I';
        unsigned c = AT(k);
        if (IN("eEfFgGaA", c)) {
            if (!isfinite(va_arg(a, double)) && sharp && ndrops < 16)
                drops[ndrops++] = sharp;
        } else if (IN("diouxX", c)) {
            if (big)
                (void)va_arg(a, long long);
            else
                (void)va_arg(a, int);
        } else if (IN("cC", c)) {
            (void)va_arg(a, int);
        } else if (c && c != '%') {
            (void)va_arg(a, void *);
        }
        i = c ? k : k - 1;
    }
    va_end(a);
    if (!ndrops)
        return format;
    while (AT(len))
        len++;
    size_t unit = wide ? sizeof(wchar_t) : 1, at = 0;
    unsigned char *out = malloc((len + 1) * unit);
    for (size_t i = 0, d = 0; out && i <= len; i++) {
        if (d < ndrops && drops[d] == i) {
            d++;
            continue;
        }
        memcpy(out + at++ * unit, wide ? (const void *)(n16 + i) : (const void *)(n8 + i), unit);
    }
    return out;
#undef AT
#undef IN
}

#endif
