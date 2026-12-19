// The UCRT's standard-stream accessor on Windows, over msvcrt.dll's `_iob`
// array. Elsewhere the file is empty; the link offers it like an archive
// member.

#ifdef _WIN32

#include <stdio.h>

FILE *__acrt_iob_func(unsigned index) {
    return &__iob_func()[index];
}

#endif
