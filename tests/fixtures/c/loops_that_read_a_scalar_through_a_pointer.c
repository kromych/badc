/* A scalar that a loop reads through a pointer in each iteration may lie in
   what the loop writes: each iteration then has to see it as it is by then.
   Also a pointer that the loop reads again and again to find its array. */
#include <stddef.h>
#include <stdio.h>
#include <string.h>

#define NOINLINE __attribute__((noinline))
#define COUNT 40
typedef unsigned long long word;

struct view {
    long long tag;
    int *data;
    int step;
};

NOINLINE static void scaled(double *to, const double *from, const double *by, word n) {
    for (word i = 0; i < n; i++) to[i] += from[i] * *by;
}

NOINLINE static void raised(int *to, const int *by, const int *also, word n) {
    for (word i = 0; i < n; i++) to[i] = to[i] * 3 + *by - *also;
}

NOINLINE static void stepped(struct view *v, word n) {
    for (word i = 0; i < n; i++) v->data[i] += v->step;
}

NOINLINE static void own_element(int *to, word n) {
    for (word i = 0; i < n; i++) to[i] += to[5];
}

static int *kept;

NOINLINE static void keep(int *table) {
    for (int i = 0; i < COUNT; i++) table[i] = i * 3 + 1;
    kept = table;
}

/* Elements of an array of the function, which `to` may lead to. */
NOINLINE static unsigned own_array(int **to, int from, word n, int steps) {
    int table[COUNT];
    unsigned hash = 0;
    keep(table);
    int *at = *to + from;
    if (steps)
        for (volatile word i = 0; i < n; i++) at[i] += table[5] * 2 - table[9];
    else
        for (word i = 0; i < n; i++) at[i] += table[5] * 2 - table[9];
    for (int i = 0; i < COUNT; i++) hash = hash * 31 + table[i];
    return hash;
}

/* The same without a loop that could be changed as a whole. */
static int scaled_by_steps(double *to, const double *from, const double *by, word n) {
    for (volatile word i = 0; i < n; i++) {
        double factor;
        memcpy(&factor, by, sizeof factor);
        to[i] += from[i] * factor;
    }
    return 0;
}

static int failures;

static void check(const char *what, int at, const void *a, const void *b, size_t size) {
    if (memcmp(a, b, size)) {
        printf("%s at %d\n", what, at);
        failures++;
    }
}

int main(void) {
    /* The factor at each element of a buffer that the loop writes a part of. */
    for (int at = 0; at < COUNT; at++) {
        double got[COUNT], expected[COUNT], from[COUNT];
        for (int i = 0; i < COUNT; i++) {
            got[i] = expected[i] = 1 + i * 0.25;
            from[i] = i % 7 - 3;
        }
        scaled(got + 8, from, got + at, 24);
        scaled_by_steps(expected + 8, from, expected + at, 24);
        check("scaled", at, got, expected, sizeof got);
    }
    for (int at = 0; at < COUNT; at++) {
        int got[COUNT], expected[COUNT];
        for (int i = 0; i < COUNT; i++) got[i] = expected[i] = i * 5;
        raised(got + 4, got + at, got + (at * 7) % COUNT, 30);
        for (volatile int i = 0; i < 30; i++)
            expected[4 + i] = expected[4 + i] * 3 + expected[at] - expected[(at * 7) % COUNT];
        check("raised", at, got, expected, sizeof got);
    }
    /* The step inside of the array, and elsewhere. */
    for (int at = 0; at < 2; at++) {
        union {
            struct view view;
            int cells[COUNT];
        } got;
        int apart[COUNT], expected[COUNT];
        struct view *v = &got.view;
        memset(&got, 0, sizeof got);
        for (int i = 0; i < COUNT; i++) apart[i] = i;
        v->step = 3;
        v->data = at ? &v->step : apart;
        stepped(v, 20);
        if (at) {
            /* The step itself doubles first, and the zeros behind it take that. */
            size_t first = offsetof(struct view, step) / sizeof(int);
            for (int i = 0; i < 20; i++) expected[i] = 6;
            check("own step", at, got.cells + first, expected, 20 * sizeof(int));
        } else {
            for (int i = 0; i < COUNT; i++) expected[i] = i + (i < 20 ? 3 : 0);
            check("stepped", at, apart, expected, sizeof apart);
        }
    }
    /* An array written from each of its elements on, and another one. */
    for (int from = 0; from < 16; from++) {
        unsigned got = own_array(&kept, from, 24, 0), expect = own_array(&kept, from, 24, 1);
        check("own array", from, &got, &expect, sizeof got);
    }
    int apart[2][COUNT] = {{0}}, *rows[2] = {apart[0], apart[1]};
    own_array(&rows[0], 3, 30, 0);
    own_array(&rows[1], 3, 30, 1);
    check("another array", 3, apart[0], apart[1], sizeof apart[0]);
    int cells[COUNT];
    for (int i = 0; i < COUNT; i++) cells[i] = 1;
    own_element(cells, COUNT);
    for (int i = 0; i < COUNT; i++) {
        int expect = i < 6 ? 2 : 3;
        check("own element", i, &cells[i], &expect, sizeof expect);
    }
    return failures != 0;
}
