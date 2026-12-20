// <ctype.h>'s C99 `isblank` on the Windows targets, whose msvcrt.dll does
// not export it. The file compiles to nothing elsewhere; the native-link
// driver offers it like an archive member.

#if defined(_WIN32) || defined(__wasi__)

#include <ctype.h>

// C99 7.4.1.3: in the "C" locale, only space and horizontal tab.
int __c5_isblank(int c) {
    return c == ' ' || c == '\t';
}

// The plain names, which answer a program that declares one itself when no
// library on the line exports it (__badc_crt.h).
__typeof__(__c5_isblank) __c5_weak_isblank __asm__("isblank")
    __attribute__((weak, alias("__c5_isblank")));

#endif
