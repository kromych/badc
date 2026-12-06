/* Linux x86-64 Shared Library (.so) -- non-static functions are exported */
#include <stddef.h>
#include <stdint.h>

int64_t add_i64(int64_t a, int64_t b) {
    return a + b;
}

uint32_t fnv1a_32(const uint8_t *data, size_t len) {
    uint32_t h = 2166136261u;
    for (size_t i = 0; i < len; i++) {
        h ^= data[i];
        h *= 16777619u;
    }
    return h;
}
