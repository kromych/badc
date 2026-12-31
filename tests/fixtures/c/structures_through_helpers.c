/* Helpers that take and return structures of a few words, spliced into loops
   at more than one place: the state, the results, and what an early return
   leaves of both. */
#include <stdio.h>

typedef unsigned long long U;
typedef struct { const unsigned *p; U n; } Span;
typedef struct { int some; Span span; } Maybe;
typedef struct { Span rest; U size; int calls; } Windows;
typedef struct { double x, y; int tag; } Point;
typedef struct { Point a, b; } Pair;

static inline Maybe part(Span s, U from, U to) {
    Maybe r = { 0, { 0, 0 } };
    if (from <= to && to <= s.n) {
        r.some = 1;
        r.span.p = s.p + from;
        r.span.n = to - from;
    }
    return r;
}

static inline Maybe next(Windows *w) {
    w->calls++;
    Maybe first = part(w->rest, 0, w->size);
    if (!first.some) return first;
    Maybe rest = part(w->rest, 1, w->rest.n);
    w->rest = rest.span;
    return first;
}

static inline Maybe nth(Windows *w, U k) {
    Maybe rest = part(w->rest, k < w->rest.n ? k : w->rest.n, w->rest.n);
    w->rest = rest.span;
    return next(w);
}

static U walk(const unsigned *p, U n, U size, U step, int *calls) {
    Windows w = { { p, n }, size, 0 };
    U sum = 0;
    for (Maybe m = next(&w); m.some; m = nth(&w, step))
        sum = sum * 31 + (m.span.p[0] ^ m.span.p[m.span.n - 1]);
    *calls = w.calls;
    return sum + w.rest.n;
}

static U by_hand(const unsigned *p, U n, U size, U step, int *calls) {
    U sum = 0, at = 0;
    *calls = 1;
    while (n - at >= size) {
        sum = sum * 31 + (p[at] ^ p[at + size - 1]);
        at++;
        at += step < n - at ? step : n - at;
        ++*calls;
    }
    return sum + (n - at);
}

static inline Pair swapped(Pair q) {
    Pair r = { q.b, q.a };
    r.a.tag++;
    return r;
}

static inline Pair moved(Pair q, double dx) {
    q.a.x += dx;
    q.b.y -= dx;
    return q.a.tag & 1 ? q : swapped(q);
}

static double pairs(int n) {
    Pair q = { { 1, 2, 0 }, { 3, 4, 1 } };
    double sum = 0;
    for (int i = 0; i < n; i++) {
        q = moved(swapped(q), i);
        sum += q.a.x * 2 + q.b.y - q.a.tag + q.b.tag * 0.5;
    }
    return sum;
}

static double pairs_by_hand(int n) {
    double ax = 1, ay = 2, bx = 3, by = 4, sum = 0, t;
    int at = 0, bt = 1, k;
    for (int i = 0; i < n; i++) {
        int swaps = 1;
        do {
            t = ax, ax = bx, bx = t;
            t = ay, ay = by, by = t;
            k = at, at = bt + 1, bt = k;
            if (swaps == 1) ax += i, by -= i;
        } while (swaps++ == 1 && !(at & 1));
        sum += ax * 2 + by - at + bt * 0.5;
    }
    return sum;
}

int main(void) {
    static unsigned data[40];
    unsigned x = 0x1357;
    for (int i = 0; i < 40; i++) data[i] = x = x * 1103515245u + 12345u;
    for (U n = 0; n <= 40; n++)
        for (U size = 1; size < 7; size++)
            for (U step = 0; step < 9; step += 2) {
                int a, b;
                U got = walk(data, n, size, step, &a), want = by_hand(data, n, size, step, &b);
                if (got != want || a != b) {
                    printf("walk %llu %llu %llu: %llu, not %llu\n", n, size, step, got, want);
                    return 1;
                }
            }
    for (int n = 0; n < 30; n++)
        if (pairs(n) != pairs_by_hand(n)) {
            printf("pairs %d: %g, not %g\n", n, pairs(n), pairs_by_hand(n));
            return 2;
        }
    return 0;
}
