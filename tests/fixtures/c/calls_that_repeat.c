/* Calls made again with equal arguments: of functions that only give a value, which
 * need not be made again, and of ones that also write, print, or read what changes.
 * Recursions whose calls overlap, by sums of their parameters at several widths. */
#define OUT_OF_LINE __attribute__((noinline))

static int state;
static const int fixed[4] = { 3, 1, 4, 1 };

static OUT_OF_LINE int listed(int n) { int r = 1; for (int i = 0; i < n; i++) r = r * 5 + fixed[i & 3]; return r; }
static OUT_OF_LINE int counted(int n) { state++; return listed(n) + state; }
static OUT_OF_LINE int seen(int n) { return listed(n) + state; }
static OUT_OF_LINE double real(double x, int n) { while (n-- > 0) x = x * x - 1; return x; }

static OUT_OF_LINE int twice(int n) { int r = listed(n); state = n; return r - listed(n); }
static OUT_OF_LINE int in_a_loop(int n, int k) { int r = listed(n); for (int i = 0; i < k; i++) r -= listed(n) * i; return r; }
static OUT_OF_LINE int on_one_way(int n, int k) { int r = 0; if (k) r = listed(n); return r + listed(n); }
static OUT_OF_LINE int with_effects(int n)
{
    int a = counted(n), b = seen(n), c = counted(n), d = seen(n);
    return a + b * 3 + c * 5 + d * 7;
}
static OUT_OF_LINE double reals(double x) { return real(x, 4) + real(x, 4) * 2; }

static OUT_OF_LINE int fib(int n) { return n < 2 ? n : fib(n - 1) + fib(n - 2); }
static OUT_OF_LINE unsigned char byte(unsigned char n) { if (n < 2) return n; return byte(n - 1) + byte(n - 2); }
static OUT_OF_LINE long long three(long long n) { if (n < 3) return n; return three(n - 1) + three(n - 2) + three(n - 3); }
static OUT_OF_LINE unsigned turned(unsigned n, unsigned k) { unsigned r = k; if (n > 1) r = turned(n - 2, k + 2) * 3 - turned(n - 1, k + 1); return r; }
static OUT_OF_LINE long long choose(int n, int k) { return k == 0 || k == n ? 1 : choose(n - 1, k - 1) + choose(n - 1, k); }

int main(void)
{
    if (listed(6) != 26166 || twice(6) != 0 || state != 6) return 1;
    if (in_a_loop(3, 4) != 209 * -5 || on_one_way(3, 1) != 418 || on_one_way(3, 0) != 209) return 2;
    state = 0;
    if (with_effects(2) != 684 || state != 2) return 3;
    if (reals(1.5) != 3 * real(1.5, 4)) return 4;
    if (fib(0) != 0 || fib(1) != 1 || fib(2) != 1 || fib(3) != 2 || fib(9) != 34 || fib(20) != 6765) return 5;
    if (byte(13) != 233 || byte(14) != 121 || three(12) != 778 || choose(10, 4) != 210) return 6;
    if (turned(0, 7) != 7 || turned(2, 7) != 19 || turned(9, 1) != 4294965358u) return 7;
    return 0;
}
