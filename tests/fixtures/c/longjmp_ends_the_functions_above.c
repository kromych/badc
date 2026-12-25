/* C99 7.13: `setjmp` returns 0, and again with the value of each `longjmp`,
   1 for 0. The functions called since then end, a library function that
   called the program back among them, and volatile objects keep their
   values. */
#include <setjmp.h>
#include <stdlib.h>

static jmp_buf outer, inner;
static int depth;

static void dive(int n) {
    volatile char pad[64];
    pad[0] = (char)n;
    depth++;
    if (n == 0)
        longjmp(outer, 0);
    if (n == 100)
        longjmp(inner, 7);
    dive(n - 1);
    depth = -1000 + pad[0];
}

static int compare(const void *a, const void *b) {
    if (*(const int *)a == 3 || *(const int *)b == 3)
        longjmp(outer, 9);
    return *(const int *)a - *(const int *)b;
}

int main(void) {
    volatile int round = 0, sum = 0;
    int r = setjmp(outer);
    if (round == 0 && (r != 0 || depth != 0))
        return 1;
    if (round == 1 && (r != 1 || depth != 6))
        return 2;
    if (round == 2 && (r != -4 || depth != 10))
        return 3;
    if (round == 3 && r != 9)
        return 4;
    round++;
    if (round == 1)
        dive(5);
    if (round == 2) {
        int again = setjmp(inner);
        if (again == 0)
            dive(103);
        if (again != 7)
            return 5;
        longjmp(outer, -4);
    }
    if (round == 3) {
        int v[] = {5, 4, 3, 2, 1};
        qsort(v, 5, sizeof *v, compare);
        return 6;
    }
    for (volatile int i = 0; i < 3; i++) {
        int k = setjmp(inner);
        if (k < 2)
            longjmp(inner, k + 1);
        sum += k;
    }
    return sum == 6 && round == 4 ? 0 : 7;
}
