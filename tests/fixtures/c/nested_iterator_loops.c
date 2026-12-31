// Loops driven by an inlined function that returns whether it has a value,
// inside other loops. Each of its returns decides the loop's test, and the
// values it leaves are read in the loop, by the next call, and after the loop.
// `checked_*` run the same nests as counted loops. The bounds are volatile, so
// that no result is known at translation time.

typedef unsigned long long Sum;
typedef struct {
    long at, end;
} Range;

static inline int next(Range *r, long *x) {
    if (r->at < r->end) {
        *x = r->at++;
        return 1;
    }
    return 0;
}

// Three results: a value, a gap to skip, and the end.
enum { END, GAP, VALUE };
static inline int step(Range *r, long *x) {
    if (r->at >= r->end)
        return END;
    *x = r->at++;
    return *x % 3 == 1 ? GAP : VALUE;
}

static volatile long bound;

static Sum nest(long n) {
    Sum sum = 0;
    long last = -1;
    Range rows = {0, n};
    long y;
    while (next(&rows, &y)) {
        Range columns = {y, n + 2};
        long x;
        while (next(&columns, &x)) {
            sum = sum * 3 + x * y;
            last = x;
        }
        // Read after the inner loop: its counter and its last value.
        sum += columns.at + last;
    }
    return sum * 7 + rows.at;
}

static Sum checked_nest(long n) {
    Sum sum = 0;
    long last = -1;
    for (long y = 0; y < n; y++) {
        for (long x = y; x < n + 2; x++) {
            sum = sum * 3 + x * y;
            last = x;
        }
        sum += n + 2 + last;
    }
    return sum * 7 + n;
}

static Sum gaps(long n) {
    Sum sum = 0;
    for (long k = 0; k < 4; k++) {
        Range outer = {k, n};
        long y;
        int kind;
        while ((kind = step(&outer, &y)) != END) {
            if (kind == GAP)
                continue;
            Range inner = {0, y};
            long x;
            while ((kind = step(&inner, &x)) != END) {
                if (kind == GAP) {
                    sum ^= x;
                    continue;
                }
                if (x == 7)
                    break;
                sum += x * k + y;
            }
            // The kind at the end tells a break from the end of the range.
            sum = sum * 5 + kind + inner.at;
        }
    }
    return sum;
}

static Sum checked_gaps(long n) {
    Sum sum = 0;
    for (long k = 0; k < 4; k++)
        for (long y = k; y < n; y++) {
            if (y % 3 == 1)
                continue;
            long x, broke = 0;
            for (x = 0; x < y; x++) {
                if (x % 3 == 1) {
                    if (x == 7)
                        broke = 0;
                    sum ^= x;
                    continue;
                }
                if (x == 7) {
                    broke = 1;
                    break;
                }
                sum += x * k + y;
            }
            sum = sum * 5 + (broke ? VALUE + 1 : END) + x;
        }
    return sum;
}

// The merge is itself the header of the inner loop, which one of its entries
// decides and the other does not.
static Sum entries(long n) {
    Sum sum = 0;
    for (long y = 0; y < n; y++) {
        long i = y & 1 ? bound : 0;
        while (i < 5) {
            sum = sum * 3 + i;
            i++;
        }
        sum += i;
    }
    return sum;
}

static Sum checked_entries(long n) {
    Sum sum = 0;
    for (long y = 0; y < n; y++) {
        long first = y & 1 ? n : 0;
        for (long i = first; i < 5; i++)
            sum = sum * 3 + i;
        sum += first < 5 ? 5 : first;
    }
    return sum;
}

static double grid[12][12], from[12][12];

static double stencil(long n) {
    for (long y = 0; y < 12; y++)
        for (long x = 0; x < 12; x++)
            from[y][x] = (double)(x * 5 + y * 7);
    Range rows = {1, n};
    long y;
    while (next(&rows, &y)) {
        Range columns = {1, n};
        long x;
        while (next(&columns, &x))
            grid[y][x] = from[y][x - 1] + from[y][x + 1] + from[y - 1][x] * from[y + 1][x];
    }
    double sum = 0;
    for (y = 0; y < 12; y++)
        for (long x = 0; x < 12; x++)
            sum += grid[y][x] * (double)(y * 12 + x + 1);
    return sum;
}

static double checked_stencil(long n) {
    double sum = 0;
    for (long y = 1; y < n; y++)
        for (long x = 1; x < n; x++) {
            double value = (double)(2 * (x * 5 + y * 7)) + (double)(x * 5 + y * 7 - 7) * (double)(x * 5 + y * 7 + 7);
            sum += value * (double)(y * 12 + x + 1);
        }
    return sum;
}

int main(void) {
    for (long n = 0; n < 12; n++) {
        bound = n;
        if (nest(bound) != checked_nest(n))
            return 1;
        if (gaps(bound) != checked_gaps(n))
            return 2;
        if (entries(bound) != checked_entries(n))
            return 3;
    }
    bound = 11;
    if (stencil(bound) != checked_stencil(11))
        return 4;
    return 0;
}
