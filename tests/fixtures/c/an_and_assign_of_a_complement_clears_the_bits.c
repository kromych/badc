// C17 6.5.16.2: `E1 &= ~E2` stores E1 & ~E2 to E1's object, wherever the
// object is: a global, an object a pointer designates, or an array
// element.

typedef unsigned long long u64;

u64 g = 0xFF;

__attribute__((noinline)) static void clear_bit(int s) { g &= ~(1ull << s); }
__attribute__((noinline)) static void clear_mask(u64 *p, u64 m) { *p &= ~m; }
__attribute__((noinline)) static void clear_at(unsigned *a, int i, unsigned m) { a[i] &= ~m; }

int main(void) {
    clear_bit(3);
    if (g != 0xF7)
        return 1;
    u64 x = 0xF0;
    clear_mask(&x, 0x30);
    if (x != 0xC0)
        return 2;
    unsigned a[3] = {0xFFFF, 0xFFFF, 0xFFFF};
    clear_at(a, 1, 0xF00F);
    if (a[0] != 0xFFFF || a[1] != 0x0FF0 || a[2] != 0xFFFF)
        return 3;
    return 0;
}
