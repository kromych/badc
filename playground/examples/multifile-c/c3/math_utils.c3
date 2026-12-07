module math_utils;

int calls = 0;

fn long gcd(long a, long b)
{
    calls++;
    if (a < 0) a = -a;
    if (b < 0) b = -b;
    while (b != 0)
    {
        long t = a % b;
        a = b;
        b = t;
    }
    return a;
}

fn long ipow(long base, int exp)
{
    calls++;
    long res = 1;
    while (exp > 0)
    {
        if (exp & 1) res *= base;
        base *= base;
        exp >>= 1;
    }
    return res;
}
