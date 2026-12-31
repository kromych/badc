/* Walks over the elements of an object that also has the position and the end: by value,
 * with a `continue`, with a check that ends in `longjmp` and says where the walk was, in
 * one another, and with reads of the object at offsets that vary, by bytes as well. */
#include <setjmp.h>
#include <stddef.h>
#include <string.h>

typedef long long i64;
typedef unsigned long long u64;

struct walk { i64 at[3]; u64 start, end; };

static jmp_buf out;
static i64 said[3];

__attribute__((noinline, noreturn)) static void leave(i64 at, i64 sum, i64 third)
{
    said[0] = at, said[1] = sum, said[2] = third;
    longjmp(out, 1);
}

static int next(struct walk *w, i64 *x)
{
    if (w->start == w->end) return 0;
    *x = w->at[w->start++];
    return 1;
}

__attribute__((noinline)) static i64 digits(i64 a, i64 b)
{
    struct walk w = { { a, 0, b }, 0, 3 };
    i64 n = 0, x;
    while (next(&w, &x)) n = n * 10 + x;
    return n;
}

/* The positions are bytes of the object, too, and each step changes them. */
__attribute__((noinline)) static u64 bytes(i64 a, u64 k)
{
    struct walk w = { { a, 2, 3 }, 0, 3 };
    u64 sum = 0;
    i64 x;
    while (next(&w, &x)) {
        sum = sum * 7 + ((const unsigned char *)&w)[k % sizeof w] + (u64)x;
        k += 8;
    }
    return sum;
}

__attribute__((noinline)) static i64 nested(const i64 *p, i64 n, i64 h, i64 w)
{
    struct walk rows = { { h - 1, 0, 1 }, 0, 3 };
    i64 sum = 0, r, c;
    while (next(&rows, &r)) {
        struct walk columns = { { w - 1, 0, 1 }, 0, 3 };
        while (next(&columns, &c)) {
            if (r == 0 && c == 0) continue;
            i64 k = r * w + c;
            if (k >= n) leave(k, sum, (i64)columns.start * 10 + (i64)rows.start);
            sum = sum * 3 + p[k];
        }
    }
    return sum;
}

/* An element is written where the walk is not yet, or was: that keeps the elements. */
__attribute__((noinline)) static i64 written(i64 a, u64 k)
{
    struct walk w = { { a, a + 1, a + 2 }, 0, 3 };
    i64 n = 0, x;
    while (next(&w, &x)) {
        w.at[k % 3] += 100;
        n = n * 5 + x;
    }
    return n + w.at[0] + w.at[1] + w.at[2];
}

int main(void)
{
    static const i64 p[16] = { 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16 };
    volatile i64 one = 1;
    if (digits(one, 7) != 107) return 1;
    u64 sums[5] = { 0 };
    for (u64 k = 0; k < 5 * 8; k += 8) sums[k / 8] = bytes(one * 9, k);
    if (sums[0] != 916 || sums[1] != 580 || sums[2] != 622 || sums[3] != 537 || sums[4] != 670) return 2;
    if (nested(p, 16, 4, 4) != 48342) return 3;
    if (setjmp(out) == 0) {
        nested(p, 10, 4, 4);
        return 4;
    }
    if (said[0] != 15 || said[1] != 0 || said[2] != 11) return 5;
    if (setjmp(out) == 0) {
        nested(p, 5, 1, 4);
        return 6;
    }
    if (said[0] != 7 || said[1] != 140 || said[2] != 13) return 7;
    if (written(one, 2) != 544) return 8;
    return 0;
}
