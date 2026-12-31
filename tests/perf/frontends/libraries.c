#include "vendor.h"

static int crypto(void) {
    unsigned char buf[128];
    for (int i = 0; i < 128; ++i) buf[i] = (unsigned char)(i * 31 + 7);
    int sum = 0;
    for (int i = 0; i < 200000; ++i) {
        int byte = perf_sha(buf);
        if (byte < 0) return -1;
        buf[i & 127] ^= (unsigned char)byte;
        sum += byte;
    }
    return sum;
}

static int compress(void) {
    unsigned char src[16384], dec[16384];
    for (int i = 0; i < 16384; ++i) src[i] = (unsigned char)((i * 73) ^ (i >> 3));
    int sum = 0;
    for (int i = 0; i < 3000; ++i) {
        int len = perf_deflate(src, dec);
        if (len < 0) return -1;
        sum += len + dec[i];
        src[i] ^= (unsigned char)len;
    }
    return sum;
}

static int perlin(void) {
    int sum = 0;
    for (int f = 0; f < 300; ++f) {
        for (int y = 0; y < 96; ++y) {
            for (int x = 0; x < 96; ++x) {
                sum += (int)(perf_noise(x * 0.10f, y * 0.10f, f * 0.05f) * 256.0f);
            }
        }
    }
    return sum;
}

static int rows(void) {
    if (perf_open()) return -1;
    for (int i = 0; i < 30000; ++i) {
        if (perf_insert(i, (int)((i * 2654435761u) >> 16))) return -1;
    }
    return perf_total();
}

static int batch(void) {
    if (perf_batch()) return -1;
    int a = perf_count(1), b = perf_count(2), c = perf_count(3);
    perf_close();
    return a == 85715 && b == 10000 && c == 50000 ? a + b + c : -1;
}

double bench(int kind) {
    switch (kind) {
        case 1: return crypto();
        case 2: return compress();
        case 3: return perlin();
        case 4: return rows();
        case 5: return batch();
        case 6: return perf_eval();
        default: return -1;
    }
}
