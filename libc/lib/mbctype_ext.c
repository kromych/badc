// <mbctype.h>'s __p__mbctype and __p__mbcasemap on the Windows targets, as
// libmsvcrt.a defines them: the addresses of the multibyte classification
// and case tables msvcrt.dll exports as data only. The file compiles to
// nothing elsewhere; the native-link driver offers it like an archive
// member.

#ifdef _WIN32

#pragma dylib(msvcrt, "msvcrt.dll")
#pragma binding(data msvcrt::__c5_mbctype, "_mbctype")
#pragma binding(data msvcrt::__c5_mbcasemap, "_mbcasemap")
extern unsigned char __c5_mbctype[];
extern unsigned char __c5_mbcasemap[];

unsigned char *__c5___p__mbctype(void) {
    return __c5_mbctype;
}

unsigned char *__c5___p__mbcasemap(void) {
    return __c5_mbcasemap;
}

// The plain names, which answer a program that declares one itself when no
// library on the line exports it (__badc_crt.h).
__typeof__(__c5___p__mbcasemap) __c5_weak___p__mbcasemap __asm__("__p__mbcasemap")
    __attribute__((weak, alias("__c5___p__mbcasemap")));
__typeof__(__c5___p__mbctype) __c5_weak___p__mbctype __asm__("__p__mbctype")
    __attribute__((weak, alias("__c5___p__mbctype")));

#endif
