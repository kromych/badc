#include <stdio.h>
#include <stdlib.h>

static int cmp_int(const void *a, const void *b) {
    int x = *(const int *)a;
    int y = *(const int *)b;
    return (x > y) - (x < y);
}

int main(void) {
    enum { N = 16 };
    int *a = (int *)malloc(N * sizeof(int));
    unsigned seed = 2026;
    for (int i = 0; i < N; i++) {
        seed = seed * 1103515245u + 12345u;
        a[i] = (int)((seed >> 16) % 100);
    }
    qsort(a, N, sizeof(int), cmp_int);
    for (int i = 0; i < N; i++) {
        printf("%s%d", i ? " " : "", a[i]);
    }
    printf("\n");
    free(a);
    return 0;
}
