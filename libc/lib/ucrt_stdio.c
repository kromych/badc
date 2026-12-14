// The UCRT's stdio functions that msvcrt.dll does not export, over
// msvcrt.dll's streams, as mingw-w64 defines them. Elsewhere the file is
// empty; the link offers it like an archive member.

#ifdef _WIN32

#include <stdio.h>

// msvcrt.dll's fgetpos gives the 64-bit position.
long long _ftelli64(FILE *stream) {
    fpos_t pos;
    return fgetpos(stream, &pos) ? -1 : pos;
}

#endif
