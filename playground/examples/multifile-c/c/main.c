/* Multi-file C project: runs in the SSA interpreter AND links natively! */
#include <stdio.h>
#include "math_utils.h"

int main(void) {
    printf("gcd(84, 30)   = %lld\n", (long long)gcd_i64(84, 30));
    printf("pow(2, 16)    = %lld\n", (long long)ipow_i64(2, 16));
    printf("calls so far  = %d\n", g_math_calls);
    return 0;
}
