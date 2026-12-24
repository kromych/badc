// The <wctype.h> functions msvcrt.dll does not export, over its iswctype,
// towlower and towupper, so that they follow its locale: as the UCRT's
// wctype.cpp, wctrans.cpp and corecrt_wctype.h define them. Elsewhere the
// file is empty; the link offers it like an archive member.

#ifdef _WIN32

#include <ctype.h>
#include <string.h>
#include <wctype.h>

static const struct {
    char name[8];
    wctype_t mask;
} classes[] = {
    {"alnum", _ALPHA | _DIGIT}, {"alpha", _ALPHA}, {"cntrl", _CONTROL},
    {"digit", _DIGIT}, {"graph", _PUNCT | _ALPHA | _DIGIT}, {"lower", _LOWER},
    {"print", _BLANK | _PUNCT | _ALPHA | _DIGIT}, {"punct", _PUNCT}, {"blank", _BLANK},
    {"space", _SPACE}, {"upper", _UPPER}, {"xdigit", _HEX},
};

wctype_t __c5_wctype(const char *name) {
    for (size_t i = 0; i < sizeof classes / sizeof *classes; i++)
        if (!strcmp(classes[i].name, name))
            return classes[i].mask;
    return 0;
}

int __c5_iswblank(wint_t c) {
    return c == L'\t' ? _BLANK : iswctype(c, _BLANK);
}

wctrans_t __c5_wctrans(const char *name) {
    return !strcmp(name, "toupper") ? 1 : !strcmp(name, "tolower") ? 2 : 0;
}

wint_t __c5_towctrans(wint_t c, wctrans_t t) {
    return t == 1 ? towupper(c) : towlower(c);
}

// The plain names, which answer a program that declares one itself when no
// library on the line exports it (__badc_crt.h).
__typeof__(__c5_iswblank) __c5_weak_iswblank __asm__("iswblank")
    __attribute__((weak, alias("__c5_iswblank")));
__typeof__(__c5_towctrans) __c5_weak_towctrans __asm__("towctrans")
    __attribute__((weak, alias("__c5_towctrans")));
__typeof__(__c5_wctrans) __c5_weak_wctrans __asm__("wctrans")
    __attribute__((weak, alias("__c5_wctrans")));
__typeof__(__c5_wctype) __c5_weak_wctype __asm__("wctype")
    __attribute__((weak, alias("__c5_wctype")));

#endif
