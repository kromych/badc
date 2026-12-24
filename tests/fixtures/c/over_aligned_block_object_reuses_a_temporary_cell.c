// C11 6.2.4p6: an inner block's object exists only while the block runs, so
// its storage may reuse what an earlier statement's temporaries held. Here
// an over-aligned (C11 6.7.5) block object takes the cells of the operand
// temporaries of __builtin_abs, which gcc documents as evaluating its
// argument once. The temporaries are written while y lives and must not
// reach y's storage.
int main(int argc, char **argv) {
    (void)argv;
    _Alignas(16) volatile long long y[4][2] = {{0}};
    int a = argc;
    if (__builtin_abs(a) + __builtin_abs(a + 1) + __builtin_abs(a + 2) + __builtin_abs(a + 3) !=
        4 * a + 6)
        return 100;
    if (argc > 100) {
        _Alignas(16) long long z[2] = {a, a};
        y[0][0] = z[0] + z[1];
    }
    for (int i = 0; i < 4; i++)
        if (y[i][0] | y[i][1])
            return 1 + i;
    return 0;
}
