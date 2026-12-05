// C99 6.5.2.2 + System V AMD64 3.2.3: a MEMORY-class aggregate is copied
// by value into the caller's outgoing stack area. Past a few hundred bytes
// the copy is a loop of 16-byte steps, and each size here leaves a
// different tail after them: none (256), 8 + 4 bytes (300), 8 + 1 (1001),
// and 8 past six pages (24584), whose outgoing area is allocated a page at
// a time. The callee sees every byte, the register arguments on either
// side are intact, a call through a pointer copies the same way, and the
// callee's writes reach only its copy.

struct s256 { unsigned char b[256]; };
struct s300 { unsigned char b[300]; };
struct s1001 { unsigned char b[1001]; };
struct s24584 { unsigned char b[24584]; };

static unsigned char at(unsigned i, unsigned k) { return (unsigned char)(i * 7u + k); }

#define CHECK(T, N, K)                                              \
    static int check_##N(int lead, struct T s, int tail) {          \
        int bad = (lead != (K)) + (tail != (K) + 1);                \
        for (unsigned i = 0; i < sizeof s.b; i++)                   \
            bad += s.b[i] != at(i, K);                              \
        s.b[0] ^= 0xff;                                             \
        s.b[sizeof s.b - 1] ^= 0xff;                                \
        return bad;                                                 \
    }
CHECK(s256, 256, 1)
CHECK(s300, 300, 2)
CHECK(s1001, 1001, 3)
CHECK(s24584, 24584, 4)

static struct s256 a;
static struct s300 b;
static struct s1001 c;
static struct s24584 d;

static int unchanged(const unsigned char *p, unsigned n, unsigned k) {
    int bad = 0;
    for (unsigned i = 0; i < n; i++)
        bad += p[i] != at(i, k);
    return bad;
}

int main(void) {
    for (unsigned i = 0; i < sizeof a.b; i++) a.b[i] = at(i, 1);
    for (unsigned i = 0; i < sizeof b.b; i++) b.b[i] = at(i, 2);
    for (unsigned i = 0; i < sizeof c.b; i++) c.b[i] = at(i, 3);
    for (unsigned i = 0; i < sizeof d.b; i++) d.b[i] = at(i, 4);
    int bad = check_256(1, a, 2) + check_300(2, b, 3) + check_1001(3, c, 4);
    bad += check_24584(4, d, 5);
    int (*via)(int, struct s1001, int) = check_1001;
    bad += via(3, c, 4);
    bad += unchanged(a.b, sizeof a.b, 1) + unchanged(b.b, sizeof b.b, 2);
    bad += unchanged(c.b, sizeof c.b, 3) + unchanged(d.b, sizeof d.b, 4);
    return bad != 0;
}
