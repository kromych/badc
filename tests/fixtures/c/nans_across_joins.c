/* Words that some paths read as doubles and others as words. One that is a
   signaling NaN, or a NaN with a payload, keeps every bit across the joins:
   moves and loads leave it as it is, where arithmetic would set the quiet bit
   or choose another payload. */
#include <stdio.h>
#include <string.h>

#define NOINLINE __attribute__((noinline))
typedef unsigned long long word;
union bits { double d; word w; };
struct pair { double x, y; };

/* The last word of the list, or a double that a step computes. */
NOINLINE static word last_word(const word *words, double d, int n, int *equal) {
    union bits b = { .w = words[0] };
    for (int i = 1; i < n; i++) {
        *equal += b.d == d;
        if (i & 1) b.w = words[i];
        else b.d = d + i;
    }
    return b.w;
}

/* Two records change places in each step, which reads one of them. */
NOINLINE static double exchange(struct pair *p, struct pair *q, int n) {
    struct pair a = *p, b = *q;
    double sum = 0;
    for (int i = 0; i < n; i++) {
        struct pair t = a;
        a = b;
        b = t;
        if (a.x == 1.0) sum += a.y;
    }
    *p = a;
    *q = b;
    return sum;
}

int main(void) {
    static const word nans[] = {
        0x7ff0000000000001ull, 0xfff0000000000001ull, 0x7ff4000000abcdefull, 0xfff7ffffffffffffull,
        0x7ff8000000000000ull, 0xfff8000012345678ull, 0x7ff8dead0000beefull, 0xffffffffffffffffull,
    };
    enum { COUNT = sizeof nans / sizeof *nans };
    int bad = 0;
    for (int i = 0; i < COUNT; i++) {
        word one = 0x3ff0000000000000ull, other = nans[(i + 3) % COUNT];
        word list[] = { one, nans[i], other };
        int equal = 0;
        word last = last_word(list, 1.0, 2, &equal), first = last_word(list + 1, 1.0, 1, &equal);
        union bits computed = { .w = last_word(list, 1.0, 3, &equal) };
        if (last != nans[i] || first != nans[i] || computed.d != 3.0 || equal != 2)
            bad = 1, printf("%d: %llx %llx %g %d\n", i, last, first, computed.d, equal);
        word given[] = { one, 0x4008000000000000ull, nans[i], other }, back[4];
        struct pair p[2];
        memcpy(p, given, sizeof p);
        double sum = exchange(&p[0], &p[1], 5);
        memcpy(back, p, sizeof back);
        if (sum != 6 || back[0] != nans[i] || back[1] != other || back[2] != given[0] || back[3] != given[1])
            bad = 1, printf("%d: %g %llx %llx %llx %llx\n", i, sum, back[0], back[1], back[2], back[3]);
    }
    return bad;
}
