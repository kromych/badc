/* A function whose result is the structure that another call returns, for
 * structures in registers and in memory, through a pointer, and with an
 * argument that is the object of the result (C17 6.8.6.4p3). */
struct pair { long a, b; };
struct mixed { double x; int n; };
struct quad { double x, y, z, w; };
struct big { long at[9]; };

__attribute__((noinline)) struct pair pair_of(long a, long b) { return (struct pair){a, b}; }
__attribute__((noinline)) struct mixed mixed_of(double x, int n) { return (struct mixed){x, n}; }
__attribute__((noinline)) struct quad quad_of(double x) { return (struct quad){x, x + 1, x + 2, x + 3}; }
__attribute__((noinline)) struct big big_of(long n)
{
    struct big r;
    for (int i = 0; i < 9; i++) r.at[i] = n * i + 1;
    return r;
}
__attribute__((noinline)) struct big turned(struct big v)
{
    struct big r;
    for (int i = 0; i < 9; i++) r.at[i] = v.at[8 - i];
    return r;
}

static inline struct pair swapped(long a, long b) { return pair_of(b, a); }
static inline struct mixed next(struct mixed m) { return mixed_of(m.x * 2, m.n + 1); }
static inline struct quad quad_at(int i) { return quad_of(i * 0.5); }
static inline struct big big_at(long n) { return big_of(n + 1); }
static inline struct big back(struct big v) { return turned(v); }
static inline struct big twice(struct big v) { return back(back(v)); }
static inline struct pair through(struct pair (*f)(long, long), long a) { return f(a, a + 1); }

int main(void)
{
    struct pair p = swapped(3, 4);
    if (p.a != 4 || p.b != 3) return 1;
    p = swapped(p.a, p.b);
    if (p.a != 3 || p.b != 4) return 2;
    struct mixed m = {1.5, 2};
    for (int i = 0; i < 3; i++) m = next(m);
    if (m.x != 12 || m.n != 5) return 3;
    struct quad q = quad_at(5);
    if (q.x != 2.5 || q.y != 3.5 || q.z != 4.5 || q.w != 5.5) return 4;
    struct big b = big_at(6);
    for (int i = 0; i < 9; i++)
        if (b.at[i] != 7 * i + 1) return 5;
    b = back(b);
    for (int i = 0; i < 9; i++)
        if (b.at[i] != 7 * (8 - i) + 1) return 6;
    b = twice(b);
    if (b.at[0] != 57 || b.at[8] != 1 || back(b).at[0] != 1) return 7;
    p = through(pair_of, 8);
    if (p.a != 8 || p.b != 9) return 8;
    return 0;
}
