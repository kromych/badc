/* Loops that test a flag which is set ahead of them and cleared in each
   iteration, or the other way around, with what the first iteration leaves
   behind read in the loop and past it. */
#include <stdio.h>

#define NOINLINE __attribute__((noinline))

/* The first step is of size 0, as in an iterator over every nth element. */
NOINLINE static long every_nth(unsigned char *bytes, unsigned long from, unsigned long limit, unsigned long step) {
    int first = 1;
    unsigned long at = from;
    long marked = 0;
    for (;;) {
        unsigned long skip = first ? 0 : step - 1;
        first = 0;
        unsigned long next = at + skip;
        if (next < at || next >= limit) break;
        bytes[next] = 1;
        at = next + 1;
        marked++;
    }
    return marked * 1000 + (long)at;
}

/* Both arms do some work, and the loop leaves from either. */
NOINLINE static int separated(char *out, const int *values, int n, int stop) {
    int first = 1, length = 0;
    for (int i = 0; i < n; i++) {
        if (first) {
            if (values[i] == stop) return -length - 1;
            first = 0;
        } else {
            out[length++] = ',';
            if (values[i] == stop) break;
        }
        out[length++] = (char)('0' + values[i]);
    }
    out[length] = 0;
    return length;
}

/* The flag is set again on one way back. */
NOINLINE static int runs(const int *values, int n) {
    int first = 1, count = 0;
    for (int i = 0; i < n; i++) {
        if (first) count++;
        first = values[i] == 0;
    }
    return count;
}

/* The first iteration goes on at one of two places in the loop. */
NOINLINE static int two_ways(int n, int half) {
    int first = 1, sum = 0;
    for (int i = 0; i < n; i++) {
        if (first) {
            first = 0;
            if (half) goto second;
        }
        sum += 10 * i + 1;
    second:
        sum += i;
    }
    return sum;
}

static int failures;
static void check(const char *what, long got, long expected) {
    if (got != expected) {
        printf("%s: %ld, expected %ld\n", what, got, expected);
        failures++;
    }
}

int main(void) {
    unsigned char bytes[64] = { 0 };
    check("every 7th", every_nth(bytes, 5, 64, 7), 9 * 1000 + 62);
    long marked = 0;
    for (int i = 0; i < 64; i++) marked += bytes[i] ? i : 0;
    check("marked", marked, 5 + 12 + 19 + 26 + 33 + 40 + 47 + 54 + 61);
    check("none", every_nth(bytes, 64, 64, 1), 64);
    check("wraps", every_nth(bytes, 3, 64, -1ul), 1000 + 4);
    char text[32];
    static const int values[] = { 3, 1, 4, 1, 5 };
    check("length", separated(text, values, 5, 9), 9);
    check("text", text[0] == '3' && text[1] == ',' && text[8] == '5' && !text[9], 1);
    check("stopped", separated(text, values, 5, 4), 4);
    check("stopped at once", separated(text, values, 5, 3), -1);
    static const int zeros[] = { 1, 0, 0, 2, 0 };
    check("runs", runs(zeros, 5), 3);
    check("no runs", runs(zeros, 0), 0);
    check("whole", two_ways(4, 0), 6 + 60 + 4);
    check("half", two_ways(4, 1), 6 + 60 + 3);
    return failures != 0;
}
