/* Links C with cross-platform assembly (fast.S) into one native binary!
 * Switch Platform (Linux / macOS / Windows, x86-64 / AArch64) and build. */
#include <stdint.h>
#include <stdio.h>

extern int64_t add_scaled(int64_t base, int64_t index);

int main(void) {
    for (int64_t i = 0; i < 5; i++) {
        printf("add_scaled(100, %lld) = %lld\n", (long long)i, (long long)add_scaled(100, i));
    }
    return 0;
}
