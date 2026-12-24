// The check of a format given at run time (F2018 13.3); a constant one is checked at compile time.
#include <string.h>
typedef long long i64;

struct scan {
    const char *f;
    i64 i, n;
};

static int peek(struct scan *p) {
    while (p->i < p->n && (p->f[p->i] == ' ' || p->f[p->i] == '\t'))
        p->i++;
    int c = p->i < p->n ? (unsigned char)p->f[p->i] : 0;
    return c >= 'a' && c <= 'z' ? c - 32 : c;
}

static i64 number(struct scan *p) {
    i64 v = -1;
    for (int c; (c = peek(p)) >= '0' && c <= '9'; p->i++)
        v = v < 0 ? c - '0' : v < p->n ? v * 10 + c - '0' : v;
    return v;
}

// `n`, or 0, an invalid format, when `f` has a comma not between two items (R1303), kP and no
// comma before an item but F, E, EN, ES, EX, D, G, '/', or ':' (C1302), or G0.0 or G0.dEe (C1308).
// Digits before H or P are a count or a scale factor, and G is a G edit descriptor, in a valid one.
i64 __badc_f90_fmt_check(const char *f, i64 n) {
    struct scan s = {f, 0, n}, *p = &s;
    if (peek(p) != '(')
        return n;
    p->i++;
    // `last`: '(' after a parenthesis, ',' after a comma, 'P' after kP, 1 after another item.
    for (int c, depth = 1, last = '('; depth && (c = peek(p));) {
        i64 k = number(p);
        c = k < 0 ? c : peek(p);
        if (last == 'P' && !strchr(k < 0 ? ",)FEDG:/" : "FEDG", c))
            return 0;
        p->i++;
        if (c == ',' || c == ')') {
            if (last == ',' || (c == ',' && last == '('))
                return 0;
            depth -= c == ')';
            last = c == ',' ? ',' : 1;
        } else if (c == '(') {
            depth++;
            last = '(';
        } else if (c == '\'' || c == '"') {
            for (; p->i < n && (f[p->i] != c || (p->i + 1 < n && f[p->i + 1] == c)); p->i++)
                p->i += f[p->i] == c;
            p->i++;
            last = 1;
        } else {
            i64 w = c == 'G' ? number(p) : -1;
            if (!w && peek(p) == '.') {
                p->i++;
                i64 d = number(p);
                if (!d || peek(p) == 'E')
                    return 0;
            }
            p->i += c == 'H' && k > 0 ? k : 0;
            last = c == 'P' && k >= 0 ? 'P' : 1;
        }
    }
    return n;
}
