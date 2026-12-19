// C17 6.5.2.2p4: a struct argument is a copy, but a pointer member of the
// copy still designates the caller's object, so the callee's stores through
// it change that object and its loads see the caller's stores. The struct
// travels in one or two registers here.

struct one { int *p; };
struct two { long *p; long n; };

__attribute__((noinline)) static void put(struct one w) { w.p[1] = 42; }
__attribute__((noinline)) static int get(struct one w) { return w.p[1]; }
__attribute__((noinline)) static void fill(struct two v) {
    for (long i = 0; i < v.n; i++)
        v.p[i] = i + 10;
}
__attribute__((noinline)) static long sum(struct two v) {
    long s = 0;
    for (long i = 0; i < v.n; i++)
        s += v.p[i];
    return s;
}

int main(void) {
    int a[2] = {1, 2};
    struct one w = {a};
    put(w);
    if (a[1] != 42)
        return 1;
    int e[2] = {1, 2};
    put((struct one){e});
    if (e[1] != 42)
        return 5;
    int b[2] = {3, 4};
    b[1] = 7;
    if (get((struct one){b}) != 7)
        return 2;
    long c[3] = {0, 0, 0};
    struct two v = {c, 3};
    fill(v);
    if (c[0] != 10 || c[2] != 12)
        return 3;
    long d[2] = {5, 6};
    d[0] = 9;
    if (sum((struct two){d, 2}) != 15)
        return 4;
    return 0;
}
