// A select reading the low word of `x & m` tests only the bits of `m`
// below bit 32, even where `m` also has bits above it. The expected
// values are spelled out: computing them with the same expression would
// share any error. Returns 0 when each select takes the right arm.

static volatile unsigned long long in[] = {
    0, 0x80000000ull, 0x100000000ull, 0x8000000000000000ull, 0xffffffff00000000ull, 1,
};

__attribute__((noinline)) int sign_word(unsigned long long x, int a, int b) {
    return ((int)(x & 0xffffffff80000000ull) != 0) ? a : b;
}

__attribute__((noinline)) int two_bits(unsigned long long x, int a, int b) {
    return ((int)(x & 0x8000000080000000ull) != 0) ? a : b;
}

__attribute__((noinline)) int low_bit(unsigned long long x, int a, int b) {
    return ((unsigned)(x & 0xffffffff00000001ull)) ? a : b;
}

__attribute__((noinline)) int low_mask(unsigned long long x, int a, int b) {
    return ((int)(x & 0xffff8000ull) != 0) ? a : b;
}

int main(void) {
    static const int sign_want[] = {2, 1, 2, 2, 2, 2};
    static const int bits_want[] = {2, 1, 2, 2, 2, 2};
    static const int low_want[] = {2, 2, 2, 2, 2, 1};
    static const int mask_want[] = {2, 1, 2, 2, 2, 2};
    for (int i = 0; i < 6; i++) {
        unsigned long long x = in[i];
        if (sign_word(x, 1, 2) != sign_want[i]) return 1 + i;
        if (two_bits(x, 1, 2) != bits_want[i]) return 11 + i;
        if (low_bit(x, 1, 2) != low_want[i]) return 21 + i;
        if (low_mask(x, 1, 2) != mask_want[i]) return 31 + i;
    }
    return 0;
}
