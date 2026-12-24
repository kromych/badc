// fflush and fclose on Windows: the C runtime's, after the streams of
// memstream.c are brought up to date through the hook it sets. The program's
// references take these definitions; the import-address slots below take the
// C runtime's, from a DLL on the line, else from msvcrt.dll. Elsewhere the
// file is empty.

#ifdef _WIN32

#include <stdio.h>

__declspec(dllimport) int __c5_crt_fflush(FILE *f) __asm__("fflush");
__declspec(dllimport) int __c5_crt_fclose(FILE *f) __asm__("fclose");

int (*__c5_memstream_sync)(FILE *f, int closing);

int fflush(FILE *f) {
    int r = __c5_memstream_sync ? __c5_memstream_sync(f, 0) : 0;
    return __c5_crt_fflush(f) | r;
}

int fclose(FILE *f) {
    int r = f && __c5_memstream_sync ? __c5_memstream_sync(f, 1) : 0;
    return __c5_crt_fclose(f) | r;
}

#endif
