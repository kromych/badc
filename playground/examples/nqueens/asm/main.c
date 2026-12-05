// N-queens with the search in hand-written assembly (place.S): this file
// prints what it counts. Build it (Output: Download Binary) and run it.
#include <stdio.h>

#define MAX_N 10

long long place(unsigned cols, unsigned left, unsigned right, unsigned full);

int main(void)
{
    long long total = 0;
    for (int n = 1; n <= MAX_N; n++) {
        long long count = place(0, 0, 0, (1u << n) - 1);
        printf("%2d queens: %lld\n", n, count);
        total += count;
    }
    printf("total: %lld\n", total);
    return 0;
}
