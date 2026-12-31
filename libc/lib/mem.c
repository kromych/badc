// The functions that the code generator calls for copies, fills, and
// comparisons, on a target whose system has no C library (C17 7.24). They use
// general registers only, so that kernels can link them, and they are weak: a
// program may define some of them.

#if defined(__corgos__) || defined(__UEFI__) || (defined(__wasm__) && !defined(__wasi__))

typedef __SIZE_TYPE__ size_t;
typedef unsigned char byte;
typedef unsigned long long __attribute__((may_alias, aligned(1))) word;

#define WEAK __attribute__((weak))

#ifdef __wasm__

// The calls become the bulk memory instructions.
WEAK void *memcpy(void *restrict to, const void *restrict from, size_t n) {
    return __builtin_memcpy(to, from, n);
}

WEAK void *memmove(void *to, const void *from, size_t n) { return __builtin_memmove(to, from, n); }

WEAK void *memset(void *to, int c, size_t n) { return __builtin_memset(to, c, n); }

#define KEEP(p)

#else

// Keeps a loop over `p` one of single words: no vector registers.
#define KEEP(p) __asm__("" : "+r"(p))
// From this size on the string instructions of x86-64 are faster.
enum { STRING = 512 };

static void forward(byte *to, const byte *from, size_t n) {
#ifdef __x86_64__
    if (n >= STRING) {
        __asm__ volatile("rep movsb" : "+D"(to), "+S"(from), "+c"(n) : : "memory");
        return;
    }
#endif
    for (; n >= 32; n -= 32, to += 32, from += 32) {
        word a = ((const word *)from)[0], b = ((const word *)from)[1];
        word c = ((const word *)from)[2], d = ((const word *)from)[3];
        ((word *)to)[0] = a;
        ((word *)to)[1] = b;
        ((word *)to)[2] = c;
        ((word *)to)[3] = d;
        KEEP(from);
    }
    for (; n >= 8; n -= 8, to += 8, from += 8) {
        *(word *)to = *(const word *)from;
        KEEP(from);
    }
    for (; n; n--) {
        *to++ = *from++;
        KEEP(from);
    }
}

static void backward(byte *to, const byte *from, size_t n) {
    for (; n >= 32; n -= 32) {
        const word *f = (const word *)(from + n - 32);
        word *t = (word *)(to + n - 32);
        word a = f[0], b = f[1], c = f[2], d = f[3];
        t[0] = a;
        t[1] = b;
        t[2] = c;
        t[3] = d;
        KEEP(from);
    }
    for (; n >= 8; n -= 8) {
        *(word *)(to + n - 8) = *(const word *)(from + n - 8);
        KEEP(from);
    }
    for (; n; n--) {
        to[n - 1] = from[n - 1];
        KEEP(from);
    }
}

WEAK void *memcpy(void *restrict to, const void *restrict from, size_t n) {
    forward(to, from, n);
    return to;
}

WEAK void *memmove(void *to, const void *from, size_t n) {
    // The subtraction wraps if `to` is below `from`.
    if ((size_t)((byte *)to - (const byte *)from) >= n)
        forward(to, from, n);
    else
        backward(to, from, n);
    return to;
}

WEAK void *memset(void *to, int c, size_t n) {
    byte *p = to;
#ifdef __x86_64__
    if (n >= STRING) {
        __asm__ volatile("rep stosb" : "+D"(p), "+c"(n) : "a"((byte)c) : "memory");
        return to;
    }
#endif
    word all = (byte)c * 0x0101010101010101ull;
    for (; n >= 8; n -= 8, p += 8) {
        *(word *)p = all;
        KEEP(p);
    }
    for (; n; n--) {
        *p++ = (byte)c;
        KEEP(p);
    }
    return to;
}

#endif

WEAK int memcmp(const void *a, const void *b, size_t n) {
    const byte *p = a, *q = b;
    for (; n >= 8 && *(const word *)p == *(const word *)q; n -= 8, p += 8, q += 8)
        KEEP(p);
    for (; n; n--, p++, q++)
        if (*p != *q) return *p - *q;
    return 0;
}

WEAK int bcmp(const void *a, const void *b, size_t n) { return memcmp(a, b, n); }

WEAK size_t strlen(const char *s) {
    size_t n = 0;
    while (s[n]) n++;
    return n;
}

#endif
