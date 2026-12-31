/* Calls whose results a conditional expression, or a variable that each arm
 * sets, gives to the one `return` of the function: of the same type, of a
 * narrower and of a wider one, behind other calls, and of the function itself. */
#define OUT_OF_LINE __attribute__((noinline))

static volatile int depth;
static OUT_OF_LINE signed char sc(int x) { return (signed char)(x * 3); }
static OUT_OF_LINE unsigned char uc(int x) { return (unsigned char)(x * 5); }
static OUT_OF_LINE short sh(int x) { return (short)(x * 1000); }
static OUT_OF_LINE int in(int x) { return x * 7; }
static OUT_OF_LINE long long ll(long long x) { return x * 100000000007LL; }
static OUT_OF_LINE float fl(float x) { return x / 3; }
static OUT_OF_LINE double db(double x) { return x / 3; }

static OUT_OF_LINE signed char to_sc(int a, int x) { return a ? sc(x) : (signed char)in(x); }
static OUT_OF_LINE unsigned char to_uc(int a, int x) { return a ? uc(x) : (unsigned char)sc(x); }
static OUT_OF_LINE int to_in(int a, int x) { return a == 0 ? sc(x) : a == 1 ? sh(x) : a == 2 ? in(x) : uc(x); }
static OUT_OF_LINE unsigned to_un(int a, int x) { return a ? (unsigned)in(x) : (unsigned)sh(x); }
static OUT_OF_LINE long long to_ll(int a, int x) { return a == 0 ? in(x) : a == 1 ? ll(x) : (unsigned)in(x); }
static OUT_OF_LINE double to_db(int a, float x) { return a ? db(x) : fl(x); }
static OUT_OF_LINE float to_fl(int a, float x) { return a ? fl(x) : (float)db(x); }

static OUT_OF_LINE int set(int a, int x)
{
    int r = -1;
    switch (a) {
    case 0: r = in(x); break;
    case 1: depth += in(x); r = in(x + 1); break;
    case 2: r = in(x); depth += 1; break;
    case 3: r = sc(x); break;
    }
    return r;
}

static OUT_OF_LINE int local(int a, int x)
{
    int kept[4] = { x, x + 1, x + 2, x + 3 };
    int (*volatile f)(int) = in;
    return a ? f(kept[x & 3]) : kept[3 - (x & 3)];
}

static int odd(int n);
static OUT_OF_LINE int even(int n) { return n ? odd(n - 1) : 1; }
static OUT_OF_LINE int odd(int n) { return n ? even(n - 1) : 0; }
static OUT_OF_LINE int sum(int n) { return n > 0 ? n + sum(n - 1) : n; }
static OUT_OF_LINE unsigned char bytes(unsigned char n) { return n ? (unsigned char)(n + bytes(n - 1)) : 3; }
static OUT_OF_LINE int gcd(int a, int b) { return b ? gcd(b, a % b) : a; }
static OUT_OF_LINE double power(double x, int n) { return n ? x * power(x, n - 1) : 1; }

int main(void)
{
    static const long long want[][8] = {
        { -113, 171, -85, 4294958760LL, 399, 399, 59, 0 },
        { -85, 29, -8536, 399, 5700000000399LL, 406, 406, 399 },
        { -85, 29, 399, 399, 399, 399, 406, 400 },
        { -85, 29, 29, 399, 399, -85, 406, 400 },
        { -85, 29, 29, 399, 399, -1, 406, 400 },
    };
    volatile int x = 57;
    int bad = 0;
    for (int a = 0; a < 5; a++) {
        const long long got[] = { to_sc(a, x), to_uc(a, x), to_in(a, x), to_un(a, x), to_ll(a, x), set(a, x), local(a, x), depth };
        for (int i = 0; i < 8; i++)
            bad += got[i] != want[a][i];
        bad += to_db(a, 9.0f) != 3 || to_fl(a, 9.0f) != 3;
    }
    bad += even(1000) != 1 || odd(1000) != 0 || sum(1000) != 500500 || bytes(200) != 135;
    bad += gcd(5040, 1386) != 126 || power(1.5, 7) != 17.0859375;
    return bad;
}
