// `shared` takes 123 from main and 456 from `via_fp`, whose caller reads
// its result as a double: the parameter holds whatever its caller passed,
// so neither constant stands for it.
#include <stdio.h>

__attribute__((noinline)) static int shared(int x) {
    printf("shared %d\n", x);
    return x;
}

__attribute__((noinline)) static double via_fp(int y) { return (double)shared(y); }

int main(void) {
    int a = shared(123);
    double b = via_fp(456);
    printf("%d %d\n", a, (int)b);
    return !(a == 123 && (int)b == 456);
}
