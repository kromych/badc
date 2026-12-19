// POSIX.1-2008 memory streams: open_memstream's buffer and size, current
// after fflush and fclose, and fmemopen over a caller's buffer or one of its
// own. libSystem and the Linux C library export both; on Windows
// `libc/lib/memstream.c` supplies them. The cases below are the ones the
// two platform libraries agree on.
//
// Returns 0 on success, otherwise the number of the failing check.

#define _POSIX_C_SOURCE 200809L

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(void) {
    char *p = 0;
    size_t n = 99;
    FILE *f = open_memstream(&p, &n);
    if (!f)
        return 1;
    fprintf(f, "%s-%d", "abc", 42);
    if (fflush(f) != 0 || n != 6 || strcmp(p, "abc-42") != 0)
        return 2;
    for (int i = 0; i < 10000; i++)
        fputc('x', f);
    fseek(f, 2, SEEK_SET);
    if (fflush(f) != 0 || n != 2)
        return 3;
    fputs("\nend", f);
    if (fclose(f) != 0 || n != 6 || memcmp(p, "ab\nend", 6) != 0)
        return 4;
    free(p);

    char src[] = "12 hello";
    int v = 0;
    char w[8] = {0};
    f = fmemopen(src, strlen(src), "r");
    if (!f || fscanf(f, "%d %7s", &v, w) != 2 || v != 12 || strcmp(w, "hello") != 0)
        return 5;
    if (fgetc(f) != EOF || !feof(f))
        return 6;
    if (fclose(f) != 0)
        return 7;

    char out[16];
    memset(out, '#', sizeof out);
    f = fmemopen(out, sizeof out, "w");
    fputs("hi\nthere", f);
    if (fflush(f) != 0 || strcmp(out, "hi\nthere") != 0)
        return 8;
    if (fclose(f) != 0 || strcmp(out, "hi\nthere") != 0)
        return 9;

    char ap[16] = "abc";
    f = fmemopen(ap, sizeof ap, "a");
    fputs("def", f);
    if (fclose(f) != 0 || strcmp(ap, "abcdef") != 0)
        return 10;

    char back[8] = {0};
    f = fmemopen(0, 32, "w+");
    fputs("scratch", f);
    rewind(f);
    if (fread(back, 1, 7, f) != 7 || strcmp(back, "scratch") != 0 || fclose(f) != 0)
        return 11;
    return 0;
}
