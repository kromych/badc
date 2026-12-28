/* Records of doubles that are copied as a whole where paths join: their
   members are read as doubles, as words, and through both, in and past the
   loops that hand them on. */
#include <math.h>
#include <stdio.h>
#include <string.h>

#define NOINLINE __attribute__((noinline))
typedef unsigned long long word;
struct state { double x, y, vx, vy; };
union bits { double d; word w; };

static struct state slope(struct state s) {
    double k = 1.0 / (s.x * s.x + s.y * s.y);
    struct state r = { s.vx, s.vy, -s.x * k, -s.y * k };
    return r;
}

static struct state step(struct state s, double h) {
    struct state d = slope(s);
    struct state r = { s.x + h * d.x, s.y + h * d.y, s.vx + h * d.vx, s.vy + h * d.vy };
    return r;
}

NOINLINE static struct state orbit(int n, const struct state *from, double h) {
    struct state s = *from;
    for (int i = 0; i < n; i++) s = step(s, h);
    return s;
}

/* The words themselves are read past the loop, and one of them in it. */
NOINLINE static word digest(int n, const struct state *from, double h) {
    struct state s = *from;
    word mix = 0;
    for (int i = 0; i < n; i++) {
        union bits b = { s.x };
        mix = mix * 31 + (b.w >> 40);
        s = step(s, h);
    }
    word all[4];
    memcpy(all, &s, sizeof all);
    return mix ^ all[0] ^ all[1] ^ all[2] ^ all[3];
}

/* One way into the join brings words that no arithmetic made. */
NOINLINE static double joined(const word *words, double d, int n) {
    union bits b;
    double sum = 0;
    b.w = words[0];
    for (int i = 0; i < n; i++) {
        sum += b.d;
        if (words[i] & 1) b.w = words[i] ^ 1;
        else b.d = d * i;
    }
    return sum + b.d;
}

/* A generator: each step is arithmetic on the word, one is read as a double. */
NOINLINE static double generated(word seed, int n) {
    union bits b = { .w = seed };
    for (int i = 0; i < n; i++) b.w = b.w * 6364136223846793005ull + 1442695040888963407ull;
    b.w = b.w >> 12 | 0x3ff0000000000000ull;
    return b.d;
}

/* Values that arithmetic could change stay as they are. */
NOINLINE static int keeps(const struct state *from, int n) {
    struct state s = *from, last = *from;
    for (int i = 0; i < n; i++) {
        struct state t = s;
        s = last;
        last = t;
    }
    return !memcmp(&s, from, sizeof s) && signbit(s.y) && isnan(s.vx);
}

int main(void) {
    struct state from = { 1, 0, 0, 1 };
    struct state s = orbit(1000, &from, 0.001);
    int ok = fabs(s.x - cos(1.0)) < 1e-2 && fabs(s.y - sin(1.0)) < 1e-2;
    if (!ok) printf("orbit: %.17g %.17g\n", s.x, s.y);
    struct state end = orbit(3, &from, 0.25);
    word words[4], mix = 0;
    memcpy(words, &end, sizeof words);
    for (int i = 0; i < 3; i++) {
        struct state at = orbit(i, &from, 0.25);
        union bits b = { at.x };
        mix = mix * 31 + (b.w >> 40);
    }
    word expected = mix ^ words[0] ^ words[1] ^ words[2] ^ words[3];
    if (digest(3, &from, 0.25) != expected) ok = 0, puts("digest");
    /* 2.0, then 0.5 * 0, 1.0 from its word, and 0.5 * 2. */
    static const word given[] = { 0x4000000000000000ull, 0x3ff0000000000001ull, 0 };
    if (joined(given, 0.5, 3) != 2.0 + 0.0 + 1.0 + 1.0) ok = 0, printf("joined %g\n", joined(given, 0.5, 3));
    double g = generated(42, 5);
    if (!(g >= 1 && g < 2)) ok = 0, printf("generated %g\n", g);
    struct state odd = { 1, -0.0, NAN, 5e-324 };
    if (!keeps(&odd, 4)) ok = 0, puts("keeps");
    return !ok;
}
