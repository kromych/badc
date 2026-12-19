// A loop that reads a location and writes it back incremented, until the
// value read reaches a bound: the value returned is the last one read,
// one less than the location holds.
__attribute__((noinline)) long bump_until(long *p, long lim) {
    long old;
    do {
        old = *p;
        *p = old + 1;
    } while (old < lim);
    return old;
}

int main(void) {
    long x = 0;
    long r = bump_until(&x, 9);
    return !(r == 9 && x == 10);
}
