// Formatted input and output for the Fortran frontend (Fortran 2018 13): the
// format is parsed at run time, a constant one and a computed one alike. A
// value is edited from its exact decimal expansion and read with exact
// decimal-to-binary conversion. The frontend passes the items one at a time,
// writes each record the engine hands back, and hands it each record to read.

#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef long long i64;
typedef unsigned long long u64;

enum {
    K_END, K_LIT, K_OPEN, K_CLOSE, K_SLASH, K_COLON, K_DOLLAR, K_X, K_TL, K_T,
    K_P, K_SIGN, K_ROUND, K_DECIMAL, K_BLANK,
    // Data edit descriptors, from here on.
    K_I, K_B, K_O, K_Z, K_F, K_E, K_D, K_EN, K_ES, K_EX, K_G, K_L, K_A,
};

// Rounding modes; RP and no mode at all round as RN, as gfortran does.
enum { R_N, R_U, R_D, R_Z, R_C };

// IOSTAT= values, those of gfortran.
enum { E_END = -1, E_EOR = -2, E_FORMAT = 5006, E_VALUE = 5010, E_OVERFLOW = 5011, E_MEMORY = 5014 };

// A number in a format is at most gfortran's limit, INT_MAX. The characters
// one numeric field takes are at most FIELD_MAX, which keeps their count an int.
#define NUMBER_MAX 2147483647
#define FIELD_MAX (1 << 28)
// The units the frontend's tables hold: 0 to USER_UNIT_SLOTS - 1, then
// NEWUNIT_SLOTS NEWUNIT values down from NEWUNIT_BASE.
#define USER_UNIT_SLOTS (256)
#define NEWUNIT_SLOTS (256)
#define NEWUNIT_BASE (-10)

struct item {
    int kind, rep, w, d, e; // rep: -1 for an unlimited format item
    int lit, len; // K_LIT: literal in the pool
    int match;    // K_OPEN / K_CLOSE: the other parenthesis
    int left;     // K_OPEN: repetitions left
};

// The frontend reserves 160 bytes for the state and reads the record from
// `rec` and `len`. A file of `nrecs` records of `reclen` characters, an
// internal file, bounds them; -1 does not.
struct fmt {
    char *rec;
    i64 len, cap, pos, reclen, nrecs;
    struct item *items;
    char *pool;
    const char *msg;
    int n, pc, rep_left, revert, scale, status;
    int room; // the width the optional zero of a G0 or E0 field fits in
    char sign, round, comma, blank, ready, no_advance, consumed, input;
    // List-directed output (1), namelist output (2, 3 to an internal file, 4
    // to one of one record); the last value written, 2 for a character one.
    char list, last;
    // Namelist output: the value pending at `pp` repeated `reps` times, of
    // type `ptype` - 1 and size `psize`; the values on the record.
    char ptype;
    // PAD='NO' on input; DELIM= as __badc_f90_fmt_modes codes it.
    char pad_no, delim;
    int reps, count;
    const char *pp;
    i64 psize;
};
_Static_assert(sizeof(struct fmt) <= 160, "the frontend reserves 160 bytes");
_Static_assert(offsetof(struct fmt, len) == 8, "the frontend reads the length at 8");
_Static_assert(offsetof(struct fmt, msg) == 48 + 2 * sizeof(void *),
               "the frontend reads the message past two pointers");
_Static_assert(offsetof(struct fmt, comma) == offsetof(struct fmt, msg) + sizeof(void *) + 30,
               "the frontend reads the decimal mode past the message, seven ints and two chars");

static void fail(struct fmt *s, int status, const char *msg) {
    if (!s->status) {
        s->status = status;
        s->msg = msg;
    }
}

static int up(int c) {
    return c >= 'a' && c <= 'z' ? c - 32 : c;
}

struct parser {
    const char *f;
    i64 i, n;
    struct item *items;
    int count, cap;
    char *pool;
    int pool_len;
};

static int peek(struct parser *p) {
    while (p->i < p->n && (p->f[p->i] == ' ' || p->f[p->i] == '\t'))
        p->i++;
    return p->i < p->n ? up((unsigned char)p->f[p->i]) : 0;
}

static int number(struct parser *p, int *out) {
    if (peek(p) < '0' || peek(p) > '9')
        return 0;
    i64 v = 0;
    while (peek(p) >= '0' && peek(p) <= '9') {
        v = v * 10 + (p->f[p->i++] - '0');
        if (v > NUMBER_MAX)
            return -1;
    }
    *out = (int)v;
    return 1;
}

static struct item *add(struct parser *p, int kind) {
    if (p->count == p->cap) {
        int cap = p->cap ? p->cap * 2 : 16;
        struct item *g = realloc(p->items, (size_t)cap * sizeof *g);
        if (!g)
            return 0;
        p->items = g;
        p->cap = cap;
    }
    struct item *it = &p->items[p->count++];
    memset(it, 0, sizeof *it);
    it->kind = kind;
    it->rep = 1;
    it->w = it->d = it->e = -1;
    return it;
}

static int literal(struct parser *p, const char *s, int len) {
    char *g = realloc(p->pool, (size_t)p->pool_len + (size_t)len + 1);
    if (!g)
        return -1;
    p->pool = g;
    memcpy(g + p->pool_len, s, (size_t)len);
    int at = p->pool_len;
    p->pool_len += len;
    return at;
}

// `w[.d[Ee]]` of a data edit descriptor: `.d` required with `need_d` but for
// G0, `Ee` allowed with `allow_e`.
static int widths(struct parser *p, struct item *it, int need_d, int allow_e) {
    if (number(p, &it->w) <= 0)
        return 0;
    if (peek(p) != '.')
        return !need_d || (it->w == 0 && it->kind == K_G);
    p->i++;
    if (number(p, &it->d) <= 0)
        return 0;
    if (!allow_e || peek(p) != 'E')
        return 1;
    p->i++;
    return number(p, &it->e) > 0 && it->e > 0;
}

// The data edit descriptor `c` (consumed), `c2` following it.
static int data(struct parser *p, int c, int c2, int rep) {
    static const char kinds[] = "IBOZFDGLAE";
    static const int kind_of[] = {K_I, K_B, K_O, K_Z, K_F, K_D, K_G, K_L, K_A, K_E};
    const char *at = c ? strchr(kinds, c) : 0;
    if (!at)
        return 0;
    int k = kind_of[at - kinds];
    if (k == K_E && (c2 == 'N' || c2 == 'S' || c2 == 'X')) {
        k = c2 == 'N' ? K_EN : c2 == 'S' ? K_ES : K_EX;
        p->i++;
    }
    struct item *it = add(p, k);
    if (!it)
        return 0;
    it->rep = rep;
    switch (k) {
    case K_I: case K_B: case K_O: case K_Z:
        return widths(p, it, 0, 0) && !(it->d > it->w && it->w > 0);
    case K_F: case K_D:
        return widths(p, it, 1, 0);
    case K_L:
        return number(p, &it->w) >= 0;
    case K_A:
        return number(p, &it->w) >= 0 && it->w != 0;
    default:
        return widths(p, it, 1, 1);
    }
}

static int parse(struct parser *p) {
    int depth = 0, last_top_open = -1, stack[64];
    if (peek(p) != '(' || !add(p, K_OPEN))
        return 0;
    p->i++;
    stack[depth++] = 0;
    while (depth > 0) {
        int c = peek(p);
        struct item *it;
        if (c == ',') {
            p->i++;
            continue;
        }
        if (c == ')') {
            p->i++;
            int open = stack[--depth], k = open;
            // An unlimited format item holds a data edit descriptor, as gfortran requires.
            while (p->items[open].rep < 0 && ++k < p->count && p->items[k].kind < K_I) {}
            if (k == p->count || !(it = add(p, depth ? K_CLOSE : K_END)))
                return 0;
            it->match = open;
            p->items[open].match = p->count - 1;
            if (depth == 1)
                last_top_open = open;
            continue;
        }
        if (c == '\'' || c == '"') {
            int start = p->pool_len;
            for (p->i++;; p->i++) {
                if (p->i >= p->n)
                    return 0;
                if (p->f[p->i] == c && !(p->i + 1 < p->n && p->f[p->i + 1] == c))
                    break;
                p->i += p->f[p->i] == c;
                if (literal(p, &p->f[p->i], 1) < 0)
                    return 0;
            }
            p->i++;
            if (!(it = add(p, K_LIT)))
                return 0;
            it->lit = start;
            it->len = p->pool_len - start;
            continue;
        }
        int sign = c == '+' || c == '-', num = 0;
        p->i += sign;
        int has = number(p, &num);
        if (has < 0 || (sign && !has))
            return 0;
        int kind = peek(p);
        if (!kind)
            return 0;
        p->i++;
        if (kind == 'P') {
            if (!has || !(it = add(p, K_P)))
                return 0;
            it->w = c == '-' ? -num : num;
            continue;
        }
        if (sign || (has && num == 0))
            return 0;
        int rep = has ? num : 1;
        if (kind == '*') { // an unlimited format item, F2018 R1305 and 13.4
            if (has || peek(p) != '(')
                return 0;
            p->i++;
            kind = '(';
            rep = -1;
        }
        if (kind == 'H' && has) {
            if (p->i + num > p->n || !(it = add(p, K_LIT)))
                return 0;
            if ((it->lit = literal(p, p->f + p->i, num)) < 0)
                return 0;
            it->len = num;
            p->i += num;
            continue;
        }
        int c2 = peek(p);
        if (kind == '(') {
            if (depth == 64 || !(it = add(p, K_OPEN)))
                return 0;
            it->rep = rep;
            stack[depth++] = p->count - 1;
            continue;
        }
        // A count-less X is 1X, as gfortran takes it.
        if (kind == '/' || kind == 'X') {
            if (!(it = add(p, kind == '/' ? K_SLASH : K_X)))
                return 0;
            it->rep = it->w = rep;
            continue;
        }
        if (!has)
            switch (kind) {
            case ':': case '$':
                if (!add(p, kind == ':' ? K_COLON : K_DOLLAR))
                    return 0;
                continue;
            case 'T':
                if (!(it = add(p, c2 == 'L' ? K_TL : c2 == 'R' ? K_X : K_T)))
                    return 0;
                p->i += c2 == 'L' || c2 == 'R';
                if (number(p, &it->w) <= 0 || it->w == 0)
                    return 0;
                continue;
            case 'S':
                if (!(it = add(p, K_SIGN)))
                    return 0;
                it->w = c2 == 'P';
                p->i += c2 == 'P' || c2 == 'S';
                continue;
            case 'B': case 'R': case 'D': {
                const char *m = kind == 'B' ? "NZ" : kind == 'R' ? "NUDZCP" : "PC";
                const char *at = c2 ? strchr(m, c2) : 0;
                if (!at && kind != 'R')
                    break;
                if (!at || !(it = add(p, kind == 'B' ? K_BLANK : kind == 'R' ? K_ROUND : K_DECIMAL)))
                    return 0;
                it->w = (int)(at - m) % 5; // RP rounds as RN
                p->i++;
                continue;
            }
            }
        if (!data(p, kind, c2, rep))
            return 0;
    }
    if (last_top_open >= 0)
        p->items[p->count - 1].match = last_top_open;
    return 1;
}

static char *reserve(struct fmt *s, i64 n) {
    i64 end = s->pos + n;
    if (s->status)
        return 0;
    if (s->reclen >= 0 && end > s->reclen) {
        fail(s, E_EOR, "end of record");
        return 0;
    }
    if (end > s->cap) {
        i64 cap = s->cap ? s->cap : 128;
        while (cap < end)
            cap *= 2;
        char *g = realloc(s->rec, (size_t)cap);
        if (!g) {
            fail(s, E_MEMORY, "out of memory");
            return 0;
        }
        s->rec = g;
        s->cap = cap;
    }
    if (s->pos > s->len)
        memset(s->rec + s->len, ' ', (size_t)(s->pos - s->len));
    char *at = s->rec + s->pos;
    s->pos = end;
    if (end > s->len)
        s->len = end;
    return at;
}

static void put_bytes(struct fmt *s, const char *b, i64 n) {
    char *at = reserve(s, n);
    if (at)
        memcpy(at, b, (size_t)n);
}

static void stars(struct fmt *s, i64 w) {
    char *at = reserve(s, w);
    if (at)
        memset(at, '*', (size_t)w);
}

// A field of width `w` (its content when 0) holding `b` right-justified, or
// asterisks when `b` does not fit.
static void field(struct fmt *s, const char *b, i64 n, i64 w) {
    if (w == 0)
        w = n;
    if (n > w) {
        stars(s, w);
        return;
    }
    char *at = reserve(s, w);
    if (!at)
        return;
    memset(at, ' ', (size_t)(w - n));
    memcpy(at + w - n, b, (size_t)n);
}

// |v| = 0.d[0]d[1]...d[n-1] x 10^x, without trailing zeros; n = 0 for zero.
struct num {
    char d[800];
    int n, x, neg, inf, nan;
};

static unsigned pow5(int k) {
    unsigned f = 1;
    while (k-- > 0)
        f *= 5;
    return f;
}

static void mul(unsigned *limb, int *nl, unsigned f) {
    u64 carry = 0;
    for (int i = 0; i < *nl; i++) {
        u64 t = (u64)limb[i] * f + carry;
        limb[i] = (unsigned)(t % 1000000000u);
        carry = t / 1000000000u;
    }
    while (carry) {
        limb[(*nl)++] = (unsigned)(carry % 1000000000u);
        carry /= 1000000000u;
    }
}

static void expand(double v, struct num *r) {
    u64 bits;
    memcpy(&bits, &v, sizeof bits);
    r->neg = (int)(bits >> 63);
    int be = (int)((bits >> 52) & 0x7ff);
    u64 m = bits & ((1ull << 52) - 1);
    r->n = r->x = r->inf = r->nan = 0;
    if (be == 0x7ff) {
        r->inf = m == 0;
        r->nan = m != 0;
        return;
    }
    if (be == 0 && m == 0)
        return;
    int e2 = be ? be - 1075 : -1074;
    if (be)
        m |= 1ull << 52;
    while (!(m & 1)) {
        m >>= 1;
        e2++;
    }
    unsigned limb[100];
    int nl = 0;
    for (; m; m /= 1000000000u)
        limb[nl++] = (unsigned)(m % 1000000000u);
    for (int k = e2; k > 0; k -= 29)
        mul(limb, &nl, 1u << (k < 29 ? k : 29));
    for (int k = -e2; k > 0; k -= 13)
        mul(limb, &nl, pow5(k < 13 ? k : 13));
    int n = 0;
    for (int i = nl - 1; i >= 0; i--) {
        char t[9];
        unsigned l = limb[i];
        for (int j = 8; j >= 0; j--, l /= 10)
            t[j] = (char)('0' + l % 10);
        int j = 0;
        if (i == nl - 1)
            while (j < 8 && t[j] == '0')
                j++;
        for (; j < 9; j++)
            r->d[n++] = t[j];
    }
    r->x = e2 < 0 ? n + e2 : n;
    while (n > 0 && r->d[n - 1] == '0')
        n--;
    r->n = n;
}

// Whether rounding by `mode` increments the kept magnitude, the remainder
// being nonzero and `cmp` its comparison with half a unit (F2018 13.7.2.3.8).
static int bump(int mode, int neg, int cmp, int odd) {
    return mode == R_U   ? !neg
           : mode == R_D ? neg
           : mode == R_Z ? 0
           : mode == R_C ? cmp >= 0
                         : cmp > 0 || (cmp == 0 && odd);
}

// Keep `keep` leading digits (zeros appended past n), rounding the rest by
// `mode` (F2018 13.7.2.3.8). A value rounding to zero has n = 0.
static void round_to(struct num *r, int keep, int mode) {
    if (keep > 790)
        keep = 790;
    if (keep >= r->n) {
        for (int i = r->n; i < keep; i++)
            r->d[i] = '0';
        if (r->n)
            r->n = keep;
        return;
    }
    // The remainder is nonzero: its last digit is.
    int cmp = -1; // against half a unit
    if (keep >= 0)
        cmp = r->d[keep] > '5' ? 1 : r->d[keep] < '5' ? -1 : keep + 1 < r->n ? 1 : 0;
    int up = bump(mode, r->neg, cmp, keep > 0 && ((r->d[keep - 1] - '0') & 1));
    if (keep <= 0) {
        if (up) {
            r->d[0] = '1';
            r->x = r->x - keep + 1;
        }
        r->n = up;
        return;
    }
    r->n = keep;
    if (!up)
        return;
    int i = keep - 1;
    while (i >= 0 && r->d[i] == '9')
        r->d[i--] = '0';
    if (i >= 0) {
        r->d[i]++;
    } else {
        r->d[0] = '1';
        r->x++;
    }
}

static char digit_at(const struct num *r, int i) {
    return i >= 0 && i < r->n ? r->d[i] : '0';
}

// A buffer for one field; `b` grows on the heap past the inline part.
struct out {
    char inl[400];
    char *b;
    int n, cap, lost;
};

static void out_c(struct out *o, char c) {
    if (o->n == o->cap) {
        int cap = o->cap * 2;
        char *g = o->b == o->inl ? malloc((size_t)cap) : realloc(o->b, (size_t)cap);
        if (!g) {
            o->lost = 1;
            return;
        }
        if (o->b == o->inl)
            memcpy(g, o->inl, (size_t)o->n);
        o->b = g;
        o->cap = cap;
    }
    o->b[o->n++] = c;
}

// Start a field with the sign character `c`, if any.
static void out_init(struct out *o, int c) {
    o->b = o->inl;
    o->n = o->lost = 0;
    o->cap = (int)sizeof o->inl;
    if (c)
        out_c(o, (char)c);
}

// `a` in base `base`, zero-padded to `min` digits; zero takes `min` zeros.
static void digits(struct out *o, u64 a, unsigned base, int min) {
    char t[64];
    int n = 0;
    for (; a; a /= base)
        t[n++] = "0123456789ABCDEF"[a % base];
    for (int i = n; i < min; i++)
        out_c(o, '0');
    while (n > 0)
        out_c(o, t[--n]);
}

static void out_done(struct fmt *s, struct out *o, i64 w) {
    if (o->lost)
        fail(s, E_MEMORY, "out of memory");
    else
        field(s, o->b, o->n, w);
    if (o->b != o->inl)
        free(o->b);
}

// Whether a field of width w > 0 cannot hold `need` characters, written as
// asterisks, or a field needs more than FIELD_MAX of them (IOSTAT 5014).
static int oversized(struct fmt *s, i64 w, i64 need) {
    if (w > 0 && need > w)
        stars(s, w);
    else if (need > FIELD_MAX)
        fail(s, E_MEMORY, "a field is too long");
    else
        return 0;
    return 1;
}

static int sign_char(const struct fmt *s, int neg) {
    return neg ? '-' : s->sign == 1 ? '+' : 0;
}

// F2018 13.7.2.3.2: the plus sign of an infinity is optional.
static void special(struct fmt *s, const struct num *r, i64 w) {
    char b[10];
    int n = 0;
    if (r->nan) {
        memcpy(b, "NaN", 3);
        n = 3;
    } else {
        int c = sign_char(s, r->neg);
        if (c && (c == '-' || w == 0 || w > 3))
            b[n++] = (char)c;
        int full = w >= n + 8;
        memcpy(b + n, full ? "Infinity" : "Inf", full ? 8 : 3);
        n += full ? 8 : 3;
    }
    field(s, b, n, w);
}

// F2018 13.7.2.3.2: Fw.d of a value scaled by 10^k, followed by `trail`
// blanks; the optional zero is written when the field fits in `room`.
static void edit_f(struct fmt *s, struct num *r, int w, int d, int k, i64 trail, int room) {
    i64 whole = r->n ? (i64)r->x + k : 0;
    if (oversized(s, w, (whole > 0 ? whole : 0) + 1 + (i64)d + trail))
        return;
    // Below -(d + 400), every scale factor rounds the value alike.
    if (r->n)
        r->x += k < -(d + 400) ? -(d + 400) : k;
    round_to(r, r->x + d, s->round);
    struct out o;
    out_init(&o, sign_char(s, r->neg));
    int ip = r->n && r->x > 0 ? r->x : 0;
    for (int i = 0; i < ip; i++)
        out_c(&o, digit_at(r, i));
    int lead = !ip && (d == 0 || o.n + 2 + d + trail <= room);
    if (lead)
        out_c(&o, '0');
    out_c(&o, s->comma ? ',' : '.');
    for (int i = 0; i < d; i++)
        out_c(&o, digit_at(r, r->x + i));
    for (int i = 0; i < trail; i++)
        out_c(&o, ' ');
    out_done(s, &o, w);
}

// The length of the exponent part of x, appended to `o` when given, or zero
// when x does not fit: `letter` and e digits, else two digits or three without
// the letter (F2018 13.7.2.3.3, table 13.1), or for EX the digits x takes.
static int exponent(struct out *o, int letter, int e, int x, int ex) {
    int a = x < 0 ? -x : x, n = 1;
    for (int t = a; t >= 10; t /= 10)
        n++;
    int len = e > 0 ? e : ex ? n : a <= 99 ? 2 : 3, tag = e > 0 || ex || a <= 99;
    if (n > len)
        return 0;
    if (o) {
        if (tag)
            out_c(o, (char)letter);
        out_c(o, x < 0 ? '-' : '+');
        digits(o, (u64)a, 10, len);
    }
    return tag + 1 + len;
}

// E, D, ES and EN editing (F2018 13.7.2.3.3 to 13.7.2.3.5); `g0` drops a zero
// exponent, as gfortran does in a G0 or G0.d field.
static void edit_e(struct fmt *s, struct num *r, int kind, int w, int d, int e, int k, int g0) {
    int before, sig;
    if ((kind == K_E || kind == K_D) && (k <= -d || k >= (i64)d + 2)) {
        fail(s, E_FORMAT, "scale factor out of range for E or D editing");
        return;
    }
    if (oversized(s, w, (i64)d + 1 + (e > 0 ? e : 0)))
        return;
    if (kind == K_ES) {
        before = 1;
        sig = d + 1;
    } else if (kind == K_EN) {
        int x = r->n ? r->x : 1;
        before = ((x - 1) % 3 + 3) % 3 + 1;
        sig = before + d;
    } else {
        before = k > 0 ? k : 0;
        sig = k > 0 ? d + 1 : d + k;
    }
    if (r->n) {
        int x0 = r->x;
        round_to(r, sig, s->round);
        if (kind == K_EN && r->x != x0) {
            before = ((r->x - 1) % 3 + 3) % 3 + 1;
            sig = before + d;
            round_to(r, sig, R_Z);
        }
    }
    int e_or_d = kind == K_E || kind == K_D;
    int x = r->n ? r->x - (e_or_d ? k : before) : 0, bare = g0 && x == 0;
    int elen = bare ? 0 : exponent(0, 0, e, x, 0);
    if (!bare && !elen) {
        stars(s, w ? w : 1);
        return;
    }
    struct out o;
    out_init(&o, sign_char(s, r->neg));
    int zeros = e_or_d && k < 0 ? -k : 0, after = sig - before;
    for (int i = 0; i < before; i++)
        out_c(&o, digit_at(r, i));
    if (!before && o.n + 1 + zeros + after + elen < (w ? w : s->room))
        out_c(&o, '0');
    out_c(&o, s->comma ? ',' : '.');
    for (int i = 0; i < zeros; i++)
        out_c(&o, '0');
    for (int i = 0; i < after; i++)
        out_c(&o, digit_at(r, before + i));
    if (!bare)
        exponent(&o, kind == K_D ? 'D' : 'E', e, x, 0);
    out_done(s, &o, w);
}

// EX editing (F2018 13.7.2.3.6): a hexadecimal significand 1.h... and a
// binary exponent; d = 0 takes the digits the value needs.
static void edit_ex(struct fmt *s, double v, int w, int d, int e) {
    if (oversized(s, w, (i64)d + 4 + (e > 0 ? e : 0)))
        return;
    u64 bits;
    memcpy(&bits, &v, sizeof bits);
    int neg = (int)(bits >> 63), be = (int)((bits >> 52) & 0x7ff), x = be ? be - 1023 : 0;
    u64 m = bits & ((1ull << 52) - 1);
    int lead = be || m;
    if (!be && m) {
        for (x = -1022; !(m >> 52); m <<= 1)
            x--;
        m &= (1ull << 52) - 1;
    }
    if (d == 0)
        for (d = 13; d > 0 && !((m >> (52 - 4 * d)) & 0xf); d--)
            ;
    int kept_digits = d < 13 ? d : 13, shift = 52 - 4 * kept_digits;
    u64 kept = m >> shift;
    u64 rest = m & ((1ull << shift) - 1), half = (1ull << shift) >> 1;
    if (rest)
        kept += (u64)bump(s->round, neg, rest > half ? 1 : rest < half ? -1 : 0, (int)(kept & 1));
    if (kept >> (4 * kept_digits)) {
        kept = 0;
        x++;
    }
    if (!exponent(0, 0, e, x, 1)) {
        stars(s, w ? w : 1);
        return;
    }
    struct out o;
    out_init(&o, sign_char(s, neg));
    out_c(&o, '0');
    out_c(&o, 'X');
    out_c(&o, (char)('0' + lead));
    out_c(&o, s->comma ? ',' : '.');
    for (int i = kept_digits - 1; i >= 0; i--)
        out_c(&o, "0123456789ABCDEF"[(kept >> (4 * i)) & 0xf]);
    for (int i = kept_digits; i < d; i++)
        out_c(&o, '0');
    exponent(&o, 'P', e, x, 1);
    out_done(s, &o, w);
}

// `fewer`: one digit fewer in the E form of G editing under a positive scale
// factor, as gfortran writes G0 and list-directed values.
static void edit_real(struct fmt *s, const struct item *it, double v, int kind, int fewer) {
    struct num r;
    expand(v, &r);
    if (r.inf || r.nan) {
        special(s, &r, it->w);
        return;
    }
    int w = it->w, d = it->d, e = it->e, k = s->scale;
    // The widths gfortran gives G0 and E0 fields, which the optional zero
    // has to fit in, and the digits of G0.
    int digits = kind == 4 ? 9 : 17;
    s->room = kind == 4 ? 16 : 25;
    if (w == 0 && e < 0)
        e = kind == 4 ? 2 : 3;
    switch (it->kind) {
    case K_F:
        edit_f(s, &r, w, d, k, 0, w);
        return;
    case K_EX:
        edit_ex(s, v, w, d, it->e);
        return;
    case K_G:
        break;
    default:
        edit_e(s, &r, it->kind, w, d, e, k, 0);
        return;
    }
    // F2018 13.7.5.2.3: Gw.d chooses F editing when the value, rounded to d
    // significant digits, lies in [0.1, 10^d), and E editing when d is zero.
    // G0 takes the kind's digits.
    int g0 = w == 0 && d <= 0;
    if (g0)
        d = digits;
    i64 trail = w == 0 ? 0 : e > 0 ? (i64)e + 2 : 4;
    struct num t = r;
    if (t.n)
        round_to(&t, d, s->round);
    int x = t.n ? t.x : 1;
    if (d > 0 && (!t.n || (x >= 0 && x <= d))) {
        edit_f(s, &r, w, d - x, 0, trail, w ? w : s->room);
        return;
    }
    edit_e(s, &r, K_E, w, (g0 || fewer) && k > 0 ? d - 1 : d, e, k, w == 0);
}

// I, B, O and Z editing (F2018 13.7.2.2, 13.7.2.4) of the magnitude `a` and
// the sign `c`: Iw.m has at least m digits, so Iw.0 of zero has none.
static void edit_int(struct fmt *s, const struct item *it, u64 a, int c) {
    unsigned base = it->kind == K_B ? 2 : it->kind == K_O ? 8 : it->kind == K_Z ? 16 : 10;
    int m = it->d < 0 ? 1 : it->d;
    if (oversized(s, it->w, m))
        return;
    struct out o;
    out_init(&o, a || m ? c : 0);
    digits(&o, a, base, m);
    if (it->w == 0 && !o.n)
        out_c(&o, ' ');
    out_done(s, &o, it->w);
}

static void edit_logical(struct fmt *s, const struct item *it, i64 v) {
    char c = v ? 'T' : 'F';
    field(s, &c, 1, it->w > 0 ? it->w : 1);
}

static void edit_char(struct fmt *s, const struct item *it, const char *p, i64 len) {
    i64 w = it->w > 0 ? it->w : len;
    if (w <= len) {
        put_bytes(s, p, w);
        return;
    }
    char *at = reserve(s, w);
    if (!at)
        return;
    memset(at, ' ', (size_t)(w - len));
    memcpy(at + w - len, p, (size_t)len);
}

i64 __badc_f90_fmt_begin(struct fmt *s, const char *f, i64 n, i64 reclen, i64 nrecs) {
    memset(s, 0, sizeof *s);
    s->reclen = reclen;
    s->nrecs = nrecs;
    struct parser p = {f, 0, n, 0, 0, 0, 0, 0};
    int ok = parse(&p);
    s->items = p.items;
    s->pool = p.pool;
    s->n = p.count;
    if (!ok) {
        fail(s, E_FORMAT, "invalid format");
        return -E_FORMAT;
    }
    s->revert = s->items[s->n - 1].match;
    if (s->revert < 0 || s->revert >= s->n)
        s->revert = 0;
    s->items[0].left = 1;
    s->pc = 1;
    return 0;
}

// Process format items up to the next data edit descriptor. Returns 1 when
// a record is complete, 0 at a data edit descriptor, and 2 at the end of the
// statement's format scan (`stop` set: no item is left to transfer).
static int advance(struct fmt *s, int stop) {
    for (; !s->status; s->pc++) {
        struct item *it = &s->items[s->pc];
        switch (it->kind) {
        case K_END:
            if (stop)
                return 2;
            // F2018 13.4p9 reverts to a part that has to hold a data edit
            // descriptor for the item left over.
            if (!s->consumed) {
                fail(s, E_FORMAT, "no data edit descriptor for an item");
                return -1;
            }
            s->consumed = 0;
            s->pc = s->revert ? s->revert : 1;
            if (s->revert)
                s->items[s->revert].left = 0;
            return 1;
        case K_OPEN:
            if (!it->left)
                it->left = it->rep;
            break;
        case K_CLOSE:
            if (s->items[it->match].rep < 0 || --s->items[it->match].left > 0)
                s->pc = it->match;
            break;
        case K_LIT:
            if (s->input)
                fail(s, E_FORMAT, "a character string edit descriptor in an input format");
            else
                put_bytes(s, s->pool + it->lit, it->len);
            break;
        case K_SLASH:
            if (!s->rep_left)
                s->rep_left = it->rep;
            s->pc += --s->rep_left == 0;
            return 1;
        case K_COLON:
            if (stop)
                return 2;
            break;
        case K_DOLLAR: s->no_advance = 1; break;
        case K_X: s->pos += it->w; break;
        case K_TL: s->pos = s->pos > it->w ? s->pos - it->w : 0; break;
        case K_T: s->pos = it->w - 1; break;
        case K_P: s->scale = it->w; break;
        case K_SIGN: s->sign = (char)it->w; break;
        case K_ROUND: s->round = (char)it->w; break;
        case K_DECIMAL: s->comma = (char)it->w; break;
        case K_BLANK: s->blank = (char)it->w; break;
        default: return stop ? 2 : 0;
        }
    }
    return -1;
}

// A record is complete; the frontend writes it out before the next call.
static int complete(struct fmt *s) {
    s->ready = 1;
    s->nrecs -= s->nrecs > 0;
    return 1;
}

// Start the next record once the frontend wrote the last one out.
static void resume(struct fmt *s) {
    if (!s->ready)
        return;
    s->ready = 0;
    s->len = s->pos = 0;
    if (s->nrecs == 0)
        fail(s, E_END, "end of file");
}

// The next data edit descriptor (2), a record to write first (1), or an
// error (0).
static int next_data(struct fmt *s, struct item **out) {
    resume(s);
    int r = advance(s, 0);
    if (r)
        return r > 0 ? complete(s) : 0;
    struct item *it = &s->items[s->pc];
    if (!s->rep_left)
        s->rep_left = it->rep;
    if (--s->rep_left == 0)
        s->pc++;
    s->consumed = 1;
    *out = it;
    return 2;
}

static void mismatch(struct fmt *s) {
    fail(s, E_FORMAT, "edit descriptor does not match the type of the item");
}

// List-directed output (F2018 13.10.4) in gfortran's layout: a blank begins
// the record and precedes each value but a character value after another;
// an integer is right-justified in the width of its kind's range, a real is
// 1PG editing with 9 or 17 digits, and a complex value is its parts as G0.d.
static void list_sep(struct fmt *s, int chars) {
    if (!(chars && s->last == 2))
        put_bytes(s, " ", 1);
    s->last = (char)(chars ? 2 : 1);
}

// A character value between quotes `q`, each `q` in it doubled.
static void put_delimited(struct fmt *s, const char *p, i64 size, char q) {
    put_bytes(s, &q, 1);
    for (i64 i = 0, j; i < size; i = j + 1) {
        for (j = i; j < size && p[j] != q; j++)
            ;
        put_bytes(s, p + i, j - i + (j < size));
        if (j < size)
            put_bytes(s, &q, 1);
    }
    put_bytes(s, &q, 1);
}

static void list_real(struct fmt *s, double v, int kind, int part) {
    int w = part ? 0 : kind == 4 ? 16 : 25;
    struct item it = {.kind = K_G, .w = w, .d = kind == 4 ? 9 : 17, .e = kind == 4 ? 2 : 3};
    edit_real(s, &it, v, kind, !part);
}

// Begin list-directed (`mode` 1) or namelist output (2, 3 to an internal file),
// as __badc_f90_fmt_begin begins formatted output.
i64 __badc_f90_fmt_begin_list(struct fmt *s, i64 reclen, i64 nrecs, i64 mode) {
    memset(s, 0, sizeof *s);
    s->reclen = reclen;
    s->nrecs = nrecs;
    s->list = (char)(mode == 3 && nrecs == 1 ? 4 : mode);
    s->scale = 1;
    return 0;
}

// The modes (F2018 12.5.2) of a statement, `stmt`, over those of the connection of `unit`
// in `conn`: BLANK=, DECIMAL=, DELIM=, PAD=, ROUND=, and SIGN= in 4 bits each, 0 when
// not given, 15 for no value of the specifier, else 1 + the index of the value.
i64 __badc_f90_fmt_modes(struct fmt *s, const i64 *conn, i64 unit, i64 stmt) {
    static const char *const bad[] = {
        "Bad BLANK parameter in data transfer statement",
        "Bad DECIMAL parameter in data transfer statement",
        "Bad DELIM parameter in data transfer statement",
        "Bad PAD parameter in data transfer statement",
        "Bad ROUND parameter in data transfer statement",
        "Bad SIGN parameter in data transfer statement",
    };
    i64 d = NEWUNIT_BASE - unit, u = unit >= 0 && unit < USER_UNIT_SLOTS ? unit
                                     : d >= 0 && d < NEWUNIT_SLOTS     ? d + USER_UNIT_SLOTS
                                                                       : -1;
    // Each field the statement gives, else the connection's.
    i64 held = conn && u >= 0 ? conn[2 * u] >> 32 : 0;
    i64 given = ((stmt | stmt >> 1 | stmt >> 2 | stmt >> 3) & 0x111111) * 15;
    i64 m = (stmt & given) | (held & ~given & 0xffffff), bad15 = m & m >> 1 & m >> 2 & m >> 3 & 0x111111;
    if (bad15) {
        int k = 0;
        while (!(bad15 >> 4 * k & 1))
            k++;
        fail(s, 5002, bad[k]);
        return 5002;
    }
    s->blank = (m & 15) == 2;
    s->comma = (m >> 4 & 15) == 2;
    s->delim = (char)(m >> 8 & 15);
    s->pad_no = (m >> 12 & 15) == 2;
    int r = (int)(m >> 16 & 15);
    s->round = (char)(r > 0 && r < 6 ? r - 1 : 0);
    s->sign = (m >> 20 & 15) == 1;
    return 0;
}

// Namelist output (F2018 13.11.4) in gfortran's layout: "&GROUP", then each
// object on a record of its own as " NAME=" and its values, each followed by a
// comma, a run of equal values as " r*value"; " /" ends it. A record ends after
// the value that brings the name and the values on it past five, a complex value
// counting two, and the next record begins with a blank. An integer is
// left-justified, as is a repeated finite real; a character value is delimited
// by quotes. An internal file of one record takes a blank for each record
// break; a break after the last record of a longer one is an end of record.
static int nml_break(struct fmt *s) {
    if (s->list == 4) {
        put_bytes(s, " ", 1);
        return 0;
    }
    if (s->nrecs == 1)
        fail(s, E_EOR, "end of record");
    return s->status ? 0 : complete(s);
}

static void left_justify(struct fmt *s, i64 p0) {
    if (s->status)
        return;
    i64 n = s->pos - p0, b = 0;
    while (b < n && s->rec[p0 + b] == ' ')
        b++;
    memmove(s->rec + p0, s->rec + p0 + b, (size_t)(n - b));
    memset(s->rec + p0 + n - b, ' ', (size_t)b);
}

static i64 load_int(const char *p, i64 size) {
    u64 v = 0;
    memcpy(&v, p, (size_t)size);
    int sh = 64 - (int)size * 8;
    return (i64)(v << sh) >> sh;
}

static double load_real(const char *p, i64 size) {
    if (size == 4) {
        float f;
        memcpy(&f, p, sizeof f);
        return f;
    }
    double d;
    memcpy(&d, p, sizeof d);
    return d;
}

static void nml_value(struct fmt *s) {
    const char *p = s->pp;
    i64 size = s->psize, p0;
    if (s->reps > 1) {
        struct item t = {.kind = K_I, .d = -1};
        put_bytes(s, " ", 1);
        edit_int(s, &t, (u64)s->reps, 0);
        put_bytes(s, "*", 1);
    }
    p0 = s->pos;
    switch (s->ptype - 1) {
    case 0: {
        i64 v = load_int(p, size);
        int w = size == 1 ? 4 : size == 2 ? 6 : size == 4 ? 11 : 20;
        struct item t = {.kind = K_I, .w = w, .d = -1};
        edit_int(s, &t, v < 0 ? 0 - (u64)v : (u64)v, sign_char(s, v < 0));
        left_justify(s, p0);
        break;
    }
    case 1: {
        double v = load_real(p, size);
        list_real(s, v, (int)size, 0);
        if (s->reps > 1 && v - v == 0)
            left_justify(s, p0);
        break;
    }
    case 2: put_bytes(s, load_int(p, size) ? "T" : "F", 1); break;
    case 3:
        if (s->delim == 3) {
            put_bytes(s, p, size);
            return;
        }
        put_delimited(s, p, size, s->delim == 1 ? '\'' : '"');
        break;
    default:
        put_bytes(s, "(", 1);
        list_real(s, load_real(p, size), (int)size, 1);
        put_bytes(s, s->comma ? ";" : ",", 1);
        list_real(s, load_real(p + size, size), (int)size, 1);
        put_bytes(s, ")", 1);
    }
    put_bytes(s, s->comma ? ";" : ",", 1);
}

// Write the pending value and end the record by the rule above; count -1 marks
// the blank the next record begins with. Returns 1 when a record is to be
// written first.
static int nml_flush(struct fmt *s) {
    if (s->status)
        return 0;
    if (s->count < 0) {
        put_bytes(s, " ", 1);
        s->count = 0;
    }
    if (!s->ptype)
        return 0;
    nml_value(s);
    s->count += s->ptype == 5 ? 2 : 1;
    s->ptype = 0;
    if (s->count <= 5)
        return 0;
    s->count = -1;
    return nml_break(s) || nml_flush(s);
}

// Part of a namelist record: `start` 2 begins the group's "&GROUP", 1 an
// object's " NAME", and 0 goes on with the name. Returns 0, or 1 when a record
// is to be written first, after which the call is repeated.
i64 __badc_f90_nml_name(struct fmt *s, const char *p, i64 n, i64 start) {
    resume(s);
    if (start) {
        if (nml_flush(s))
            return 1;
        if (s->len && !s->status && nml_break(s))
            return 1;
        if (start == 1 || s->list >= 3)
            put_bytes(s, " ", 1);
        s->count = 1;
    }
    put_bytes(s, p, n);
    return 0;
}

// Subscript `v` of an array element in an object's name.
i64 __badc_f90_nml_subscript(struct fmt *s, i64 v, i64 first, i64 last) {
    struct item t = {.kind = K_I, .d = -1};
    put_bytes(s, first ? "(" : ",", 1);
    edit_int(s, &t, v < 0 ? 0 - (u64)v : (u64)v, v < 0 ? '-' : 0);
    if (last)
        put_bytes(s, ")", 1);
    return 0;
}

// A value of the object: `size` bytes at `p` of type 0 (integer), 1 (real), 2
// (logical), 3 (character), or 4 (complex, `size` the bytes of a part). The
// value is written when a different one follows; returns as __badc_f90_nml_name.
i64 __badc_f90_nml_put(struct fmt *s, const char *p, i64 type, i64 size) {
    resume(s);
    size_t n = (size_t)(type == 4 ? 2 * size : size);
    if (s->ptype == type + 1 && s->psize == size && !memcmp(s->pp, p, n)) {
        s->reps++;
        return 0;
    }
    if (nml_flush(s))
        return 1;
    s->pp = p;
    s->psize = size;
    s->ptype = (char)(type + 1);
    s->reps = 1;
    return 0;
}

// "(re,im)", right-justified in the width of two real fields and three characters.
i64 __badc_f90_fmt_put_complex(struct fmt *s, double re, double im, i64 kind) {
    list_sep(s, 0);
    i64 p0 = s->pos;
    put_bytes(s, "(", 1);
    list_real(s, re, (int)kind, 1);
    put_bytes(s, s->comma ? ";" : ",", 1);
    list_real(s, im, (int)kind, 1);
    put_bytes(s, ")", 1);
    i64 n = s->pos - p0, pad = (kind == 4 ? 35 : 53) - n;
    if (pad > 0 && reserve(s, pad)) {
        memmove(s->rec + p0 + pad, s->rec + p0, (size_t)n);
        memset(s->rec + p0, ' ', (size_t)pad);
    }
    return 0;
}

// Each put_ function edits one value and returns 0, or 1 when a record is to
// be written first, after which the call is repeated.
i64 __badc_f90_fmt_put_int(struct fmt *s, i64 v, i64 kind) {
    if (s->list) {
        int w = kind == 1 ? 4 : kind == 2 ? 6 : kind == 4 ? 11 : 20;
        struct item t = {.kind = K_I, .w = w, .d = -1};
        list_sep(s, 0);
        edit_int(s, &t, v < 0 ? 0 - (u64)v : (u64)v, sign_char(s, v < 0));
        return 0;
    }
    struct item *it;
    int r = next_data(s, &it);
    if (r != 2)
        return r;
    struct item t = *it;
    if (t.kind == K_G) {
        t.kind = K_I;
        t.d = -1;
    }
    if (t.kind == K_I)
        edit_int(s, &t, v < 0 ? 0 - (u64)v : (u64)v, sign_char(s, v < 0));
    else if (t.kind >= K_B && t.kind <= K_Z)
        edit_int(s, &t, kind < 8 ? (u64)v & ((1ull << kind * 8) - 1) : (u64)v, 0);
    else
        mismatch(s);
    return 0;
}

i64 __badc_f90_fmt_put_real(struct fmt *s, double v, i64 kind) {
    if (s->list) {
        list_sep(s, 0);
        list_real(s, v, (int)kind, 0);
        return 0;
    }
    struct item *it;
    int r = next_data(s, &it);
    if (r != 2)
        return r;
    switch (it->kind) {
    case K_F: case K_E: case K_D: case K_EN: case K_ES: case K_EX: case K_G:
        edit_real(s, it, v, (int)kind, 0);
        break;
    case K_B: case K_O: case K_Z: {
        u64 bits;
        if (kind == 4) {
            float f = (float)v;
            unsigned b4;
            memcpy(&b4, &f, sizeof b4);
            bits = b4;
        } else {
            memcpy(&bits, &v, sizeof bits);
        }
        edit_int(s, it, bits, 0);
        break;
    }
    default: mismatch(s);
    }
    return 0;
}

i64 __badc_f90_fmt_put_logical(struct fmt *s, i64 v) {
    if (s->list) {
        list_sep(s, 0);
        put_bytes(s, v ? "T" : "F", 1);
        return 0;
    }
    struct item *it;
    int r = next_data(s, &it);
    if (r != 2)
        return r;
    if (it->kind == K_L || it->kind == K_G)
        edit_logical(s, it, v);
    else
        mismatch(s);
    return 0;
}

i64 __badc_f90_fmt_put_char(struct fmt *s, const char *p, i64 len) {
    if (s->list) {
        int q = s->delim == 1 ? '\'' : s->delim == 2 ? '"' : 0;
        list_sep(s, !q);
        if (q)
            put_delimited(s, p, len, (char)q);
        else
            put_bytes(s, p, len);
        return 0;
    }
    struct item *it;
    int r = next_data(s, &it);
    if (r != 2)
        return r;
    if (it->kind == K_A || it->kind == K_G)
        edit_char(s, it, p, len);
    else
        mismatch(s);
    return 0;
}

// The character at record position i; a record is padded with blanks.
static int at(const struct fmt *s, i64 i) {
    return i < s->len ? (unsigned char)s->rec[i] : ' ';
}

// The value of a digit in base 16, else 99.
static int digit(int c) {
    c |= 32;
    return c >= '0' && c <= '9' ? c - '0' : c >= 'a' && c <= 'f' ? c - 'a' + 10 : 99;
}

// The next character of a field from *p, a blank skipped or, under BZ, read
// as a zero (F2018 13.8.6); 0 at the end of the field.
static int next_char(const struct fmt *s, i64 *p, i64 e) {
    for (; *p < e; ++*p) {
        int c = at(s, *p);
        if (c != ' ')
            return c;
        if (s->blank)
            return '0';
    }
    return 0;
}

static void skip_blanks(const struct fmt *s, i64 *p, i64 e) {
    while (*p < e && at(s, *p) == ' ')
        ++*p;
}

// A case-insensitive match of `w` at *p, consumed when it matches.
static int word(const struct fmt *s, i64 *p, i64 e, const char *w) {
    i64 i = *p;
    for (; *w; w++, i++)
        if (i >= e || (at(s, i) | 32) != (*w | 32))
            return 0;
    *p = i;
    return 1;
}

// The rest of the field is blank.
static int blank_rest(const struct fmt *s, i64 p, i64 e) {
    skip_blanks(s, &p, e);
    return p == e;
}

// An I, B, O or Z input field (F2018 13.7.2.2, 13.7.2.4) of `bits` bits: only
// I takes a sign, and a blank field is zero.
static int in_int(const struct fmt *s, i64 p, i64 w, unsigned base, int bits, u64 *out) {
    i64 e = p + w;
    skip_blanks(s, &p, e);
    int neg = 0, c = p < e ? at(s, p) : 0;
    if (base == 10 && (c == '+' || c == '-')) {
        neg = c == '-';
        p++;
    }
    u64 v = 0, lim = base == 10 ? (1ull << (bits - 1)) - !neg : bits < 64 ? (1ull << bits) - 1 : ~0ull;
    if (c && !next_char(s, &p, e))
        return c == '+' || c == '-' ? E_VALUE : 0;
    while ((c = next_char(s, &p, e))) {
        unsigned d = (unsigned)digit(c);
        if (d >= base)
            return E_VALUE;
        if (v > (lim - d) / base)
            return E_OVERFLOW;
        v = v * base + d;
        p++;
    }
    *out = neg ? 0 - v : v;
    return 0;
}

// An unsigned integer of 32-bit limbs, least significant first.
struct big {
    unsigned v[128];
    int n;
};

static void big_mul(struct big *b, unsigned m, unsigned add) {
    u64 carry = add;
    for (int i = 0; i < b->n; i++, carry >>= 32)
        b->v[i] = (unsigned)(carry += (u64)b->v[i] * m);
    if (carry)
        b->v[b->n++] = (unsigned)carry;
}

static int big_bits(const struct big *b) {
    int n = b->n * 32;
    for (unsigned t = b->n ? b->v[b->n - 1] : 0; n > 0 && !(t >> 31); t <<= 1)
        n--;
    return b->n ? n : 0;
}

static void big_shl(struct big *b, int k) {
    int w = k / 32, r = k % 32;
    if (!b->n)
        return;
    b->v[b->n] = 0;
    for (int i = b->n; i >= 0; i--)
        b->v[i + w] = (b->v[i] << r) | (r && i ? b->v[i - 1] >> (32 - r) : 0);
    for (int i = 0; i < w; i++)
        b->v[i] = 0;
    b->n += w + 1;
    while (b->n && !b->v[b->n - 1])
        b->n--;
}

static void big_shr1(struct big *b) {
    for (int i = 0; i < b->n; i++)
        b->v[i] = (b->v[i] >> 1) | (i + 1 < b->n ? b->v[i + 1] << 31 : 0);
    while (b->n && !b->v[b->n - 1])
        b->n--;
}

static int big_cmp(const struct big *a, const struct big *b) {
    if (a->n != b->n)
        return a->n < b->n ? -1 : 1;
    for (int i = a->n - 1; i >= 0; i--)
        if (a->v[i] != b->v[i])
            return a->v[i] < b->v[i] ? -1 : 1;
    return 0;
}

static void big_sub(struct big *a, const struct big *b) {
    long long borrow = 0;
    for (int i = 0; i < a->n; i++) {
        long long t = (long long)a->v[i] - (i < b->n ? b->v[i] : 0) - borrow;
        borrow = t < 0;
        a->v[i] = (unsigned)t;
    }
    while (a->n && !a->v[a->n - 1])
        a->n--;
}

// The bits of a real of `kind` nearest to (q + sticky) x 2^b2 by `mode`, the
// sticky part being below one unit of q (F2018 13.7.2.3.8).
static u64 to_bits(u64 q, int b2, int sticky, int neg, int kind, int mode) {
    int p = kind == 4 ? 24 : 53, emax = kind == 4 ? 127 : 1023, emin = 1 - emax;
    u64 sign = (u64)neg << (kind * 8 - 1), m;
    if (!q)
        return sign;
    int len = 64;
    while (!(q >> (len - 1)))
        len--;
    int top = len - 1 + b2, ulp = (top < emin ? emin : top) - p + 1, shift = ulp - b2, cmp;
    if (shift <= 0) {
        m = q << -shift;
        cmp = sticky ? -1 : -2;
    } else if (shift > 64) {
        m = 0;
        cmp = -1;
    } else {
        u64 rest = shift == 64 ? q : q & ((1ull << shift) - 1), half = 1ull << (shift - 1);
        m = shift == 64 ? 0 : q >> shift;
        cmp = rest > half ? 1 : rest < half ? -1 : sticky;
        cmp = !rest && !sticky ? -2 : cmp;
    }
    if (cmp != -2)
        m += (u64)bump(mode, neg, cmp, (int)(m & 1));
    if (m >> p) {
        m >>= 1;
        ulp++;
    }
    if (m && ulp + p - 1 > emax) {
        if (!(mode == R_Z || (mode == R_U && neg) || (mode == R_D && !neg)))
            return sign | (u64)(2 * emax + 1) << (p - 1);
        m = (1ull << p) - 1;
        ulp = emax - p + 1;
    }
    u64 biased = m >> (p - 1) ? (u64)(ulp + p - 1 + emax) : 0;
    return sign | biased << (p - 1) | (m & ((1ull << (p - 1)) - 1));
}

// The bits nearest to the decimal digits `dg` x 10^e10, plus `sticky` below
// the last of them: the significand divided by 5^-e10 or multiplied by 5^e10
// to 64 bits, by exact integer arithmetic.
static u64 decimal_bits(const char *dg, int n, int e10, int sticky, int neg, int kind, int mode) {
    struct big a = {{0}, 0}, f = {{0}, 0};
    for (int i = 0; i < n; i++)
        big_mul(&a, 10, (unsigned)(dg[i] - '0'));
    f.v[0] = 1;
    f.n = 1;
    for (int k = e10 < 0 ? -e10 : e10; k > 0; k -= 13)
        big_mul(e10 < 0 ? &f : &a, pow5(k < 13 ? k : 13), 0);
    int b2 = e10, len = big_bits(&a);
    u64 q = 0;
    if (e10 >= 0) {
        for (int i = len - 1; i >= 0 && i >= len - 64; i--)
            q = q << 1 | ((a.v[i / 32] >> (i % 32)) & 1);
        for (int i = 0; i < len - 64; i++)
            sticky |= (a.v[i / 32] >> (i % 32)) & 1;
        b2 += len > 64 ? len - 64 : 0;
    } else {
        int k = big_bits(&f) - len + 63;
        big_shl(k > 0 ? &a : &f, k > 0 ? k : -k);
        big_shl(&f, 63);
        for (int i = 63; i >= 0; i--, big_shr1(&f))
            if (big_cmp(&a, &f) >= 0) {
                big_sub(&a, &f);
                q |= 1ull << i;
            }
        sticky |= a.n > 0;
        b2 -= k;
    }
    return to_bits(q, b2, sticky, neg, kind, mode);
}

// An F, E, EN, ES, EX, D or G input field (F2018 13.7.2.3.2): an IEEE
// exceptional value, a hexadecimal significand with a binary exponent, or a
// decimal number. Its point is implied d digits from the right when it has
// none, and the scale factor applies when it has no exponent.
static int in_real(const struct fmt *s, i64 p, i64 w, int d, int kind, u64 *out) {
    i64 e = p + w;
    char dg[800];
    int n = 0, e10 = 0, sticky = 0, point = 0, neg = 0, c, hex;
    long x = 0;
    skip_blanks(s, &p, e);
    c = p < e ? at(s, p) : 0;
    if (c == '+' || c == '-') {
        neg = c == '-';
        p++;
    }
    u64 sign = (u64)neg << (kind * 8 - 1), inf = kind == 4 ? 0x7f800000ull : 0x7ffull << 52;
    // A sign followed by blanks reads as a blank field, as gfortran takes it.
    if (blank_rest(s, p, e)) {
        *out = 0;
        return 0;
    }
    if (word(s, &p, e, "INFINITY") || word(s, &p, e, "INF")) {
        *out = sign | inf;
        return blank_rest(s, p, e) ? 0 : E_VALUE;
    }
    if (word(s, &p, e, "NAN")) {
        if (p < e && at(s, p) == '(')
            while (p < e && at(s, p++) != ')')
                ;
        *out = inf | inf >> 1;
        return blank_rest(s, p, e) ? 0 : E_VALUE;
    }
    hex = word(s, &p, e, "0X");
    u64 q = 0;
    for (; (c = next_char(s, &p, e)); p++) {
        int v = digit(c);
        if (c == (s->comma ? ',' : '.') && !point) {
            point = 1;
        } else if (v >= (hex ? 16 : 10)) {
            break;
        } else if (hex) {
            if (q >> 59) {
                sticky |= v != 0;
                e10 += 4 * !point;
            } else {
                q = q * 16 + (u64)v;
                e10 -= 4 * point;
            }
        } else if (n < (int)sizeof dg && (n || v)) {
            dg[n++] = (char)c;
            e10 -= point;
        } else {
            sticky |= v != 0;
            e10 += n ? !point : -point;
        }
    }
    int has_exp = p < e && c && strchr(hex ? "Pp" : "EeDdQq+-", c);
    if (has_exp) {
        p += c != '+' && c != '-';
        skip_blanks(s, &p, e);
        c = p < e ? at(s, p) : 0;
        int xneg = c == '-', digits = 0;
        p += c == '+' || c == '-';
        for (; (c = next_char(s, &p, e)) && c >= '0' && c <= '9'; p++, digits++)
            x = x < 100000 ? x * 10 + c - '0' : x;
        if (!digits)
            return E_VALUE;
        x = xneg ? -x : x;
    }
    if (p < e && c)
        return E_VALUE;
    if (hex) {
        *out = to_bits(q, e10 + (int)x, sticky, neg, kind, s->round);
        return 0;
    }
    i64 e64 = e10 + (has_exp ? (i64)x : -(i64)s->scale) - (point || d < 0 ? 0 : d);
    if (!n) {
        *out = sign;
        return 0;
    }
    // A value beyond the range of every kind keeps its side of it.
    if (n + e64 > 320 || n + e64 < -340) {
        e64 = n + e64 > 0 ? 400 : -400;
        n = 1;
        dg[0] = '1';
    }
    e10 = (int)e64;
    *out = decimal_bits(dg, n, e10, sticky, neg, kind, s->round);
    return 0;
}

// An L input field (F2018 13.7.3): blanks, an optional point, then T or F.
static int in_logical(const struct fmt *s, i64 p, i64 w, u64 *out) {
    i64 e = p + w;
    skip_blanks(s, &p, e);
    p += p < e && at(s, p) == '.';
    int c = p < e ? at(s, p) | 32 : 0;
    *out = c == 't';
    return c == 't' || c == 'f' ? 0 : E_VALUE;
}

// Read one item into `p`: an integer, real or logical value of `size` bytes
// (type 0, 1 or 2) or `size` characters (type 3). Returns 0, or 1 when a record
// is to be read first, after which the call is repeated.
i64 __badc_f90_fmt_get(struct fmt *s, void *p, i64 size, i64 type) {
    struct item *it;
    int r = next_data(s, &it);
    if (r != 2)
        return r;
    int k = it->kind, bits = k == K_B || k == K_O || k == K_Z;
    int fits = type == 0   ? k == K_I || bits
               : type == 1 ? (k >= K_F && k < K_G) || bits
               : type == 2 ? k == K_L
                           : k == K_A;
    i64 w = type == 3 && it->w <= 0 ? size : it->w, f = s->pos;
    if (!fits && k != K_G) {
        mismatch(s);
        return 0;
    }
    if (w <= 0) {
        fail(s, E_FORMAT, "an input edit descriptor has no width");
        return 0;
    }
    // PAD='NO': a field that begins in the record and ends past it, as gfortran reads.
    if (s->pad_no && f < s->len && f + w > s->len) {
        fail(s, E_EOR, "end of record");
        return 0;
    }
    s->pos += w;
    // A: the rightmost characters of a field wider than the item, else the
    // field padded with blanks (F2018 13.7.4).
    for (i64 i = 0; type == 3 && i < size; i++)
        ((char *)p)[i] = (char)(w >= size ? at(s, f + w - size + i) : i < w ? at(s, f + i) : ' ');
    u64 v;
    unsigned base = k == K_B ? 2 : k == K_O ? 8 : k == K_Z ? 16 : 10;
    int st = type == 3   ? -1
             : type == 2 ? in_logical(s, f, w, &v)
             : type == 1 && !bits ? in_real(s, f, w, it->d, (int)size, &v)
                                  : in_int(s, f, w, base, (int)size * 8, &v);
    if (st > 0)
        fail(s, st, st == E_VALUE ? "bad value in an input field" : "value overflows its kind");
    else if (!st)
        memcpy(p, &v, (size_t)size);
    return 0;
}

// A numeric list value: a digit, a point and a digit, Inf, or NaN after a sign.
static int numeric(const struct fmt *s, i64 p, i64 e) {
    skip_blanks(s, &p, e);
    p += p < e && (at(s, p) == '+' || at(s, p) == '-');
    int c = p < e ? at(s, p) | 32 : 0, d = p + 1 < e ? at(s, p + 1) : 0;
    int point = c == (s->comma ? ',' : '.') && d >= '0' && d <= '9';
    return (c >= '0' && c <= '9') || point || c == 'i' || c == 'n';
}

// A list-directed or namelist value `t` (F2018 13.10.3.1): an integer, real or
// logical of `size` bytes (type 0, 1 or 2) read as an I, F or L field of its
// length, or a complex "(re, im)", "(re; im)" in the decimal mode COMMA (type
// 4), in the DECIMAL= and ROUND= modes of `m`, if any; returns 0 or the
// IOSTAT value.
i64 __badc_f90_fmt_value(const char *t, void *p, i64 size, i64 type, const struct fmt *m) {
    struct fmt s = {0};
    if (m) {
        s.comma = m->comma;
        s.round = m->round;
    }
    s.rec = (char *)t;
    s.len = (i64)strlen(t);
    i64 a = 0, e = s.len, part[3];
    int n = 1, st = 0;
    u64 v[2];
    part[0] = 0;
    part[1] = e;
    if (type == 4) {
        skip_blanks(&s, &a, e);
        const char *c = a < e && t[a] == '(' ? strchr(t + a, s.comma ? ';' : ',') : 0;
        const char *r = c ? strchr(c, ')') : 0;
        i64 end = r ? r - t + 1 : e;
        if (!r || !blank_rest(&s, end, e))
            return E_VALUE;
        part[0] = a + 1;
        part[1] = c - t + 1;
        part[2] = r - t + 1;
        n = 2;
    }
    for (int i = 0; i < n && !st; i++) {
        i64 f = part[i], w = part[i + 1] - f - (n > 1);
        if (type != 2 && !numeric(&s, f, f + w))
            st = E_VALUE;
        else
            st = type == 0   ? in_int(&s, f, w, 10, (int)size * 8, &v[i])
                 : type == 2 ? in_logical(&s, f, w, &v[i])
                             : in_real(&s, f, w, 0, (int)size, &v[i]);
    }
    if (st)
        return E_VALUE;
    for (int i = 0; i < n; i++)
        memcpy((char *)p + i * size, &v[i], (size_t)size);
    return 0;
}

// The next record of an input transfer, a NUL-terminated `rec`; `end` is set
// at the end of the file instead.
void __badc_f90_fmt_record(struct fmt *s, const char *rec, i64 end) {
    s->ready = 0;
    s->len = s->pos = 0;
    if (end) {
        fail(s, E_END, "end of file");
        return;
    }
    i64 n = (i64)strlen(rec);
    if (reserve(s, n))
        memcpy(s->rec, rec, (size_t)n);
    s->pos = 0;
}

i64 __badc_f90_fmt_begin_read(struct fmt *s, const char *f, i64 n) {
    i64 r = __badc_f90_fmt_begin(s, f, n, -1, -1);
    s->input = 1;
    return r;
}

// End the transfer: 1 while a record is ready to write, then 2 with the last
// record, 3 when it does not end the record (`$`), or 0 with none, as after
// an error that left the record empty.
i64 __badc_f90_fmt_end(struct fmt *s) {
    resume(s);
    if (!s->list && advance(s, 1) == 1)
        return complete(s);
    return s->status == E_END || (s->status && !s->len) ? 0 : s->no_advance ? 3 : 2;
}

void __badc_f90_io_fail(i64 status, const char *msg);

// Release the state and return the IOSTAT= value. A condition `handled` lacks its
// bit for ends the program (F2018 12.11): 1 for an error, 2 for an end of file, 4
// for an end of record.
i64 __badc_f90_fmt_finish(struct fmt *s, i64 handled) {
    free(s->items);
    free(s->pool);
    free(s->rec);
    if (s->status && !(handled & (s->status == E_END ? 2 : s->status < 0 ? 4 : 1)))
        __badc_f90_io_fail(s->status, s->msg);
    return s->status;
}
