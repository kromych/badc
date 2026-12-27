#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef HARE
void panic(void) __asm__("rt.abort_fixed");
void panic(void) { abort(); }

void fill(void *, unsigned char, size_t) __asm__("rt.memset");
void fill(void *out, unsigned char c, size_t n) { memset(out, c, n); }

// Hare fills repeated array initializers by copying forward from a prefix.
void copy(void *, const void *, size_t) __asm__("rt.memcpy");
void copy(void *out, const void *in, size_t n) {
    unsigned char *d = out;
    const unsigned char *s = in;
    for (size_t i = 0; i < n; ++i) d[i] = s[i];
}
#endif

extern double bench(int);
int main(int argc, char **argv) {
    if (argc != 3) return 1;
    int arg = atoi(argv[1]);
    int calls = atoi(argv[2]);
    double value = bench(arg);
    for (int i = 1; i < calls; ++i) {
        if (bench(arg) != value) return 2;
    }
    printf("%.17g\n", value);
    return 0;
}
