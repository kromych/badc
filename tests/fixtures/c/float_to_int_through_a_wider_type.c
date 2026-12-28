/* C17 6.3.1.4p1: a floating-point value converts to an integer type that can
 * represent its integral part. 6.3.1.3p3: from there to a narrower signed type
 * the implementation defines the result, here the low bits of the value (gcc:
 * "reduced modulo 2^N"). The conversion straight to `int` needs no reduction,
 * and one by way of a wider type does. */
#define N __attribute__((noinline))

N long long int_of_long(double d) { return (int)(long long)d; }
N long long int_of_long_f(float f) { return (int)(long long)f; }
N long long int_of_ulong(double d) { return (int)(unsigned long long)d; }
N long long int_of_uint(double d) { return (int)(unsigned)d; }
N long long short_of_long(double d) { return (short)(long long)d; }
N long long short_of_uint(double d) { return (short)(unsigned)d; }
N long long short_of_int(double d) { return (short)(int)d; }
N long long char_of_long(double d) { return (signed char)(long long)d; }
N long long char_of_uint(double d) { return (signed char)(unsigned)d; }
N long long uint_of_long(double d) { return (unsigned)(long long)d; }
N long long through_objects(double d)
{
    long long l = d;
    int i = l;
    return i;
}
N int element(const int *p, double d) { return p[(int)(long long)d]; }
N int next_element(const int *p, double d)
{
    int i = (int)(long long)d;
    return p[i + 1];
}
N int is_positive(double d) { return (int)(long long)d > 0; }

/* The same double converted both ways: only one of them has to be reduced. */
N long long both(double d, int wide) { return wide ? (int)(long long)d : (int)d; }

N long long int_of_double(double d) { return (int)d; }
N long long int_of_float(float f)
{
    int i = f;
    return i;
}
N int element_of_double(const int *p, double d) { return p[(int)d]; }

int main(void)
{
    /* 0xb2d0fac8, 0xb2d05e00, and 5 * 2^32 + 1 */
    volatile double d = 3000040136.0, odd = 21474836481.0, low = -7.9;
    volatile float f = 3e9f;
    static const int p[4] = {10, 20, 30, 40};

    if (int_of_long(d) != -1294927160 || int_of_long_f(f) != -1294967296)
        return 1;
    if (int_of_ulong(d) != -1294927160 || int_of_uint(d) != -1294927160)
        return 2;
    if (short_of_long(d) != -1336 || short_of_uint(d) != -1336)
        return 3;
    if (short_of_int(70000.5) != 4464 || uint_of_long(-1.5) != 4294967295)
        return 4;
    if (char_of_long(d) != -56 || char_of_uint(d) != -56)
        return 5;
    if (through_objects(d) != -1294927160 || is_positive(d))
        return 6;
    if (element(p, odd) != 20 || next_element(p, odd) != 30)
        return 7;
    if (both(d, 1) != -1294927160 || both(low, 0) != -7)
        return 8;
    if (int_of_double(low) != -7 || int_of_float(-2.5f) != -2)
        return 9;
    return element_of_double(p + 2, -1.5) != 20;
}
