// A program in three files: gcd.S and pow.S each count their calls in
// g_math_calls, which gcd.S defines and pow.S names. Build it (Output:
// Download Binary) and run it.
#include <stdint.h>
#include <stdio.h>

extern int g_math_calls;
int64_t gcd_i64(int64_t a, int64_t b);
int64_t ipow_i64(int64_t base, int exp);

int main(void) {
    printf("gcd(84, 30)   = %lld\n", (long long)gcd_i64(84, 30));
    printf("pow(2, 16)    = %lld\n", (long long)ipow_i64(2, 16));
    printf("calls so far  = %d\n", g_math_calls);
    return 0;
}
