// A 32-bit rotate reads the low five bits of its count, so the right
// shift's count `32 - n` may become `-n` for the rotate. A return that
// reads the same `32 - n` still takes the subtraction. Returns 0 when
// each count and each rotated value matches.

unsigned sink;

__attribute__((noinline)) unsigned long long rotate_left(unsigned x, unsigned long long n) {
    unsigned long long s = 32 - n;
    sink = (x >> s) | (x << n);
    return s;
}

int main(void) {
    for (unsigned long long n = 1; n < 32; n++) {
        unsigned want = (0x12345678u >> (32 - n)) | (0x12345678u << n);
        if (rotate_left(0x12345678u, n) != 32 - n) return 1;
        if (sink != want) return 2;
    }
    return 0;
}
