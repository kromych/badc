// A loop over arrays of the frame, whose bases an inlined function gets as
// pointers. Its vector body reads them through registers, one of them as the
// memory operand of an instruction, and the rest of the iterations and the
// loop that fills them index the frame directly.

typedef unsigned long long word;

static inline void pick(word *to, const word *a, const word *b, word mask) {
    for (long i = 0; i < 33; i++) to[i] = a[i] ^ (mask & (a[i] ^ b[i]));
}

static word sum(word mask, volatile word *from) {
    word a[33], b[33], c[33], s = 0;
    for (long i = 0; i < 33; i++) {
        a[i] = from[i];
        b[i] = from[i + 1];
    }
    pick(c, a, b, mask);
    for (long i = 0; i < 33; i++) s = s * 3 + c[i];
    return s;
}

int main(void) {
    static word from[34];
    word first = 0, second = 0;
    for (long i = 0; i < 34; i++) from[i] = i * 7 + 1;
    for (long i = 0; i < 33; i++) {
        first = first * 3 + from[i];
        second = second * 3 + from[i + 1];
    }
    if (sum(0, from) != first) return 1;
    if (sum(~(word)0, from) != second) return 2;
    return 0;
}
