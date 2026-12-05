// N-queens: the placements of n queens on an n x n board with no two in a
// column or on a diagonal, counted by backtracking one row at a time. The
// taken columns and both diagonal directions are bit masks; the diagonals
// move one bit per row, a row's free squares are the complement of their
// union, and x & -x takes the lowest of them.
#include <stdio.h>

#define MAX_N 10

static long place(unsigned cols, unsigned left, unsigned right, unsigned full)
{
    if (cols == full)
        return 1;
    long count = 0;
    unsigned free_squares = full & ~(cols | left | right);
    while (free_squares != 0) {
        unsigned bit = free_squares & -free_squares;
        free_squares ^= bit;
        count += place(cols | bit, (left | bit) << 1, (right | bit) >> 1, full);
    }
    return count;
}

int main(void)
{
    long total = 0;
    for (int n = 1; n <= MAX_N; n++) {
        long count = place(0, 0, 0, (1u << n) - 1);
        printf("%2d queens: %ld\n", n, count);
        total += count;
    }
    printf("total: %ld\n", total);
    return 0;
}
