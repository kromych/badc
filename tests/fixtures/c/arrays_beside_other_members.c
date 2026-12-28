/* A local structure with an array that is subscripted with variables, and
   members beside it. The members are what was last written to them, also
   where the array is copied whole, where a subscript can reach a member
   through a pointer to the whole object, and where the address goes on. */
#include <stdio.h>
#include <string.h>

#define NOINLINE __attribute__((noinline))

struct stack {
    int items[6];
    unsigned count;
    int limit;
};

struct grid {
    long long before;
    short cells[3][4];
    long long after;
};

static int push(struct stack *s, int v) {
    if (s->count >= 6) return 0;
    s->items[s->count++] = v;
    return 1;
}

static int pop(struct stack *s) {
    return s->count ? s->items[--s->count] : -1;
}

/* Every access is bounded by the tests of `count`. */
NOINLINE static int balance(const int *in, int n) {
    struct stack s = { { 0 }, 0, 100 };
    int sum = 0;
    for (int i = 0; i < n; i++) {
        if (in[i] >= 0) {
            if (!push(&s, in[i])) sum += 1000;
        } else {
            sum += pop(&s) * -in[i];
        }
        s.limit -= in[i];
    }
    while (s.count) sum = sum * 3 + pop(&s);
    return sum + s.limit;
}

/* The array leaves as a whole, the counter beside it does not. */
NOINLINE static void fill(int *out, int step) {
    struct { int values[8]; int next; } f;
    f.next = 0;
    while (f.next < 8) {
        f.values[f.next] = f.next * step;
        f.next++;
    }
    memcpy(out, f.values, sizeof f.values);
}

/* Two subscripts, of which each is bounded. */
NOINLINE static long long rows(const unsigned char *at, int n) {
    struct grid g;
    memset(&g, 0, sizeof g);
    g.before = 7;
    g.after = 9;
    for (int i = 0; i < n; i++) g.cells[at[i] % 3][at[i] & 3] += (short)(i + g.before);
    g.before += g.cells[1][1];
    g.after += g.cells[2][3];
    return g.before * 1000000 + g.after * 1000 + g.cells[0][at[0] & 3];
}

/* Bytes of the whole object: the subscript reaches each member. */
NOINLINE static unsigned bytes(unsigned at, unsigned char v) {
    struct stack s = { { 1, 2, 3, 4, 5, 6 }, 7, 8 };
    ((unsigned char *)&s)[at % sizeof s] = v;
    return s.count * 256 + (unsigned)s.limit + (unsigned)s.items[at % 6];
}

NOINLINE static void raise(int *p) { *p += 40; }

/* The address of an element goes to a function, and a member's as well. */
NOINLINE static int passed(unsigned at) {
    struct stack s = { { 1, 2, 3, 4, 5, 6 }, 2, 3 };
    raise(&s.items[at % 6]);
    s.count += at;
    raise(&s.limit);
    return s.items[at % 6] * 100 + (int)s.count * 10 + s.limit;
}

static int failures;

static void check(const char *what, long long got, long long expected) {
    if (got == expected) return;
    printf("%s: %lld, expected %lld\n", what, got, expected);
    failures++;
}

int main(void) {
    static const int moves[] = { 3, 4, -1, 5, 6, 7, 8, 9, 10, 11, -2, -3, 0, -1, -1, -1, -1, -1, -1, -1, 2 };
    check("balance", balance(moves, 21), 6245);
    check("balance of a part", balance(moves, 12), 166030);
    int out[8], sum = 0;
    fill(out, 5);
    for (int i = 0; i < 8; i++) sum = sum * 2 + out[i];
    check("fill", sum, 1235);
    static const unsigned char at[] = { 3, 7, 1, 13, 4, 11, 23, 0 };
    check("rows", rows(at, 8), 26034007);
    check("bytes in an item", bytes(0, 200), 7 * 256 + 8 + 200);
    check("bytes in the count", bytes(24, 9), 9 * 256 + 8 + 1);
    check("bytes in the limit", bytes(29, 1), 7 * 256 + 8 + 256 + 6);
    check("passed", passed(4), 45 * 100 + 6 * 10 + 43);
    return failures != 0;
}
