/* Auto-vectorized at -O (AVX2 ymm on x86-64, NEON .4s on AArch64).
 * Try -march=x86-64-v4 (AVX-512 zmm) or -fno-vectorize to compare. */
#include <stdint.h>

int32_t sum_i32(const int32_t *a, int n) {
    int32_t s = 0;
    for (int i = 0; i < n; i++) {
        s += a[i];
    }
    return s;
}

void add_f32(float *restrict out, const float *restrict a, const float *restrict b, int n) {
    for (int i = 0; i < n; i++) {
        out[i] = a[i] + b[i];
    }
}
