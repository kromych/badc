#include <stdint.h>
#include <stdio.h>

void show(const char *name, void *base, void *field, unsigned n, unsigned size)
{
    long off = (long)((char *)field - (char *)base);
    printf("%s size=%u off=%ld aligned=%d\n", name, size, off, (uintptr_t)field % n == 0);
}
