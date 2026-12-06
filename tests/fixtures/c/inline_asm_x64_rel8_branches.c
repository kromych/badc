/* The rel8-only branches to a local label of the template: LOOP counts rcx
 * down, LOOPNE also stops on ZF, JRCXZ and JECXZ test the counter at the
 * address size they name without changing it. The counter is `long long`,
 * 64 bits under LP64 and LLP64 alike. */

static int count(long long n)
{
    int x = 0;
    __asm__ volatile(
        "1:\n\t"
        "addl $3, %0\n\t"
        "loop 1b"
        : "+r"(x), "+c"(n) : : "cc");
    return x;
}

static int skip_zero(long long n)
{
    int x = 1;
    __asm__ volatile(
        "jrcxz 1f\n\t"
        "addl $10, %0\n"
        "1:"
        : "+r"(x) : "c"(n) : "cc");
    return x;
}

static int skip_zero32(long long n)
{
    int x = 1;
    __asm__ volatile(
        "jecxz 1f\n\t"
        "addl $10, %0\n"
        "1:"
        : "+r"(x) : "c"(n) : "cc");
    return x;
}

static int until_equal(long long n, int stop)
{
    int i = 0;
    __asm__ volatile(
        "1:\n\t"
        "addl $1, %0\n\t"
        "cmpl %2, %0\n\t"
        "loopne 1b"
        : "+r"(i), "+c"(n) : "r"(stop) : "cc");
    return i;
}

int main(void)
{
    if (count(4) != 12)
        return 1;
    if (skip_zero(0) != 1 || skip_zero(5) != 11)
        return 2;
    /* ecx is zero, rcx is not. */
    if (skip_zero32(0x100000000LL) != 1 || skip_zero(0x100000000LL) != 11)
        return 3;
    if (until_equal(10, 3) != 3 || until_equal(2, 30) != 2)
        return 4;
    return 42;
}
