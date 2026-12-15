// fflush and fclose on Windows: msvcrt.dll's, after the streams of memstream.c
// are brought up to date through the hook it sets. The link resolves these
// names to the definitions below, as MSVC's link does, so msvcrt.dll's are
// looked up in the loaded module. Elsewhere the file is empty.

#ifdef _WIN32

#include <stdio.h>
#include <__badc_windows.h>

int (*__c5_memstream_sync)(FILE *f, int closing);

static int (*msvcrt_fflush)(FILE *f), (*msvcrt_fclose)(FILE *f);

static void bind_msvcrt(void) {
    HMODULE m = GetModuleHandleW(L"msvcrt.dll");
    msvcrt_fclose = (int (*)(FILE *))(void *)GetProcAddress(m, "fclose");
    msvcrt_fflush = (int (*)(FILE *))(void *)GetProcAddress(m, "fflush");
}

int __c5_msvcrt_fflush(FILE *f) {
    if (!msvcrt_fflush)
        bind_msvcrt();
    return msvcrt_fflush(f);
}

int fflush(FILE *f) {
    int r = __c5_memstream_sync ? __c5_memstream_sync(f, 0) : 0;
    return __c5_msvcrt_fflush(f) | r;
}

int fclose(FILE *f) {
    int r = f && __c5_memstream_sync ? __c5_memstream_sync(f, 1) : 0;
    if (!msvcrt_fclose)
        bind_msvcrt();
    return msvcrt_fclose(f) | r;
}

#endif
