// A callee writes through a pointer that its loop steps. The caller stored
// constants in the object before, and reads elements after the first one that
// the callee writes, and elements that it does not write.

typedef unsigned short half;

__attribute__((noinline)) static void clear(half *d, long n) {
    while (n--)
        *d++ = 0;
}

__attribute__((noinline)) static void clear_down(half *end, half *start) {
    while (end != start)
        *--end = 0;
}

__attribute__((noinline)) static void through(half *d, long n) {
    clear(d + 1, n);
}

struct pair {
    long a, b;
};

__attribute__((noinline)) static void count(struct pair *p, int n, long by) {
    for (struct pair *q = p; q < p + n; q++)
        q->b += by;
}

__attribute__((noinline)) static void behind(struct pair *p, long n) {
    if (n == 0)
        return;
    behind(p + 1, n - 1);
    p->a = n;
}

__attribute__((noinline)) static void one_of_two(half *d, int second) {
    *(second ? d + 1 : d) = 0;
}

// Two pointers take turns, two elements at a time.
__attribute__((noinline)) static void in_turns(half *d, long n) {
    half *e = d + 1;
    while (n--) {
        *d = 0;
        half *next = d + 2;
        d = e;
        e = next;
    }
}

static half shared[6];
static volatile long three = 3;

__attribute__((noinline)) static int up(void) {
    half z[6];
    for (int i = 0; i < 6; i++)
        z[i] = (half)(0x8000 + i);
    clear(z + 1, three);
    if (z[1] != 0) return 1;
    if (z[2] != 0) return 2;
    if (z[3] != 0) return 3;
    return z[0] == 0x8000 && z[4] == 0x8004 && z[5] == 0x8005 ? 0 : 4;
}

__attribute__((noinline)) static int down(void) {
    half z[6];
    for (int i = 0; i < 6; i++)
        z[i] = (half)(0x8000 + i);
    clear_down(z + 5, z + 5 - three);
    if (z[4] != 0) return 5;
    if (z[3] != 0) return 6;
    if (z[2] != 0) return 7;
    return z[0] == 0x8000 && z[1] == 0x8001 && z[5] == 0x8005 ? 0 : 8;
}

__attribute__((noinline)) static int chosen(void) {
    half z[4] = {0x8000, 0x8001, 0x8002, 0x8003};
    one_of_two(z + 1, (int)three);
    if (z[2] != 0) return 22;
    if (z[1] != 0x8001) return 23;
    in_turns(z, three);
    if (z[0] != 0) return 24;
    if (z[1] != 0) return 25;
    return z[2] == 0 && z[3] == 0x8003 ? 0 : 26;
}

__attribute__((noinline)) static int global(void) {
    for (int i = 0; i < 6; i++)
        shared[i] = (half)(0x8000 + i);
    through(shared, three);
    if (shared[1] != 0) return 9;
    if (shared[2] != 0) return 10;
    if (shared[3] != 0) return 11;
    return shared[0] == 0x8000 && shared[4] == 0x8004 ? 0 : 12;
}

__attribute__((noinline)) static int records(void) {
    struct pair p[4] = {{1, 10}, {2, 20}, {3, 30}, {4, 40}};
    count(p, (int)three, 5);
    if (p[0].b != 15) return 13;
    if (p[1].b != 25) return 14;
    if (p[2].b != 35) return 15;
    if (p[3].b != 40 || p[1].a != 2) return 16;
    behind(p, three);
    if (p[0].a != 3) return 17;
    if (p[1].a != 2) return 18;
    if (p[2].a != 1) return 19;
    return p[3].a == 4 ? 0 : 20;
}

// The value read in each round is the one of the call before it.
__attribute__((noinline)) static int in_a_loop(void) {
    struct pair p[3] = {{1, 0}, {2, 0}, {3, 0}};
    long sum = 0;
    for (long i = 1; i <= 4; i++) {
        count(p, (int)three, i);
        sum += p[2].b;
    }
    return sum == 1 + 3 + 6 + 10 ? 0 : 21;
}

int main(void) {
    int (*volatile checks[])(void) = {up, down, chosen, global, records, in_a_loop};
    for (unsigned i = 0; i < sizeof checks / sizeof checks[0]; i++) {
        int r = checks[i]();
        if (r != 0) return r;
    }
    return 0;
}
