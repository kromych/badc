// Sixteen pseudo-random numbers below 100 on the heap, sorted by quicksort:
// Hoare's partition around the middle element, hand-written in assembly
// (quicksort.S). Build it (Output: Download Binary) and run it.
#include <stdio.h>
#include <stdlib.h>

// quicksort.S: sorts the n ints at a in place.
void quicksort(int *a, size_t n);

int main(void) {
    enum { N = 16 };
    int *a = (int *)malloc(N * sizeof(int));
    unsigned seed = 2026;
    for (int i = 0; i < N; i++) {
        seed = seed * 1103515245u + 12345u;
        a[i] = (int)((seed >> 16) % 100);
    }
    quicksort(a, N);
    for (int i = 0; i < N; i++) {
        printf("%s%d", i ? " " : "", a[i]);
    }
    printf("\n");
    free(a);
    return 0;
}
