/* _ftelli64 reports the position of a C library stream, as ftell does,
   after writes, a _fseeki64, reads and an ungetc; msvcrt.dll exports no
   _ftelli64. The exit code is the line of the first mismatch. Elsewhere
   the program exits 0. */

#ifdef _WIN32
#include <stdio.h>

#define CHECK(c) \
    if (!(c)) \
        return __LINE__

int main(void) {
    FILE *f = tmpfile();
    CHECK(f);
    CHECK(_ftelli64(f) == 0);
    CHECK(fputs("0123456789", f) >= 0);
    CHECK(_ftelli64(f) == 10);
    CHECK(_fseeki64(f, 3, SEEK_SET) == 0);
    CHECK(_ftelli64(f) == 3 && ftell(f) == 3);
    CHECK(fgetc(f) == '3' && fgetc(f) == '4');
    CHECK(_ftelli64(f) == 5);
    CHECK(ungetc('4', f) == '4');
    CHECK(_ftelli64(f) == 4);
    CHECK(_fseeki64(f, 0, SEEK_END) == 0);
    CHECK(_ftelli64(f) == 10);
    CHECK(fclose(f) == 0);
    CHECK(_ftelli64(stdout) == ftell(stdout));
    return 0;
}
#else
int main(void) {
    return 0;
}
#endif
