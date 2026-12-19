// The UCRT's stdio functions that msvcrt.dll does not export, over
// msvcrt.dll's streams. Elsewhere the file is empty; the link offers it
// like an archive member.

#ifdef _WIN32

#include <stdio.h>
#include <wchar.h>

// msvcrt.dll's fgetpos gives the 64-bit position, as mingw-w64 defines it.
long long _ftelli64(FILE *stream) {
    fpos_t pos;
    return fgetpos(stream, &pos) ? -1 : pos;
}

#ifdef __aarch64__
void __c5_lock_stream(FILE *stream);
void __c5_unlock_stream(FILE *stream);

// Exported by the x64 msvcrt.dll alone. As the UCRT's gets.cpp reads it: NULL
// when stdin is at its end, else the line without its newline.
wchar_t *_getws(wchar_t *s) {
    __c5_lock_stream(stdin);
    wint_t c = fgetwc(stdin);
    wchar_t *r = c == WEOF ? NULL : s, *p = s;
    for (; r && c != L'\n' && c != WEOF; c = fgetwc(stdin))
        *p++ = (wchar_t)c;
    if (r)
        *p = 0;
    __c5_unlock_stream(stdin);
    return r;
}
#endif

#endif
