/* Two loops bounded by one remainder, with more values live than there are
   registers: the divisions have one constant, and what they yield is spilled. */
#include <stdio.h>
typedef unsigned long long U;
typedef struct { U at, end; } Range;
U x;
static int next(Range *r, U *to) {
    if (r->at < r->end) { *to = r->at++; return 1; }
    return 0;
}
__attribute__((noinline)) U f(U n) {
    U h = 0, last = 5;
    Range a = { 4, n };
    while (next(&a, &last)) {
        Range b = { 1, n };
        do {
            for (U k = 0; k < n; k++)
                if (last) h = 1;
            h += n % 8;
        } while (next(&b, &x));
        Range d = { 1, n % 6 };
        while (next(&d, &x)) {
            h += 0;
            int go = a.at;
            while (go)
                if (h % 5 == 1 && (1 + h) % 5) go = 0;
        }
        Range e = { 0, n % 6 };
        while (next(&e, &x)) {
            if (a.at == 1) break;
            h = h * 31;
        }
    }
    return h + last;
}
int main(void) {
    U got = f(7);
    if (got != 254) printf("%llu, not 254\n", got);
    return got != 254;
}
