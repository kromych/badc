/* Tables of constants whose function only reads them, and ones that have to be objects. */
#include <stddef.h>
#include <string.h>

#define OUT_OF_LINE __attribute__((noinline))

struct entry { short key; int value; double weight; const char *name; };

static OUT_OF_LINE int by_index(int i) { const int t[] = { 1, 20, 3, 44, 5, 66, 7, 88 }; return t[i]; }
static OUT_OF_LINE int by_pointer(int k)
{
    const unsigned char t[17] = "0123456789abcdef";
    const unsigned char *p = t, *end = t + 16;
    while (p != end && *p != k) p++;
    return p == end ? -1 : (int)(p - t);
}
static OUT_OF_LINE double in_a_structure(int k)
{
    const struct entry t[3] = { { 1, 10, 0.5, "one" }, { 2, 20, 1.5, "two" }, { 3, 30, 2.5, "three" } };
    for (int i = 0; i < 3; i++)
        if (t[i].key == k) return t[i].value * t[i].weight + strlen(t[i].name);
    return -1;
}
static OUT_OF_LINE long of_a_copy(int i, int j)
{
    const struct { long a[6]; } k = { { 1, 2, 3, 4, 5, 6 } };
    typeof(k) copy = k;
    return copy.a[i] * 100 + copy.a[j];
}
static OUT_OF_LINE int with_a_choice(int which, int i)
{
    const int a[4] = { 1, 2, 3, 4 }, b[4] = { 10, 20, 30, 40 };
    const int *t = which ? a : b;
    return t[i];
}
static int sum_of(const int *t, int n) { int s = 0; for (int i = 0; i < n; i++) s = s * 3 + t[i]; return s; }
static OUT_OF_LINE int in_a_helper(int n) { const int t[] = { 5, 4, 3, 2, 1, 0, -1, -2 }; return sum_of(t, n); }

/* Written: at one place, on one way, and before a later call of the recursion. */
static OUT_OF_LINE int written(int i, int j) { int t[] = { 1, 2, 3, 4, 5, 6 }; t[i] += 100; return t[j]; }
static OUT_OF_LINE int on_one_way(int i, int j) { int t[] = { 1, 2, 3, 4, 5, 6 }; if (i > 2) t[j] = 9; return t[i] + t[j]; }
static OUT_OF_LINE int filled_again(int n)
{
    int sum = 0;
    for (int i = 0; i < n; i++) {
        int t[] = { 1, 2, 3, 4 };
        sum = sum * 5 + t[i & 3];
        t[i & 3] = 50;
        sum += t[(i + 1) & 3];
    }
    return sum;
}

/* The tables of two calls exist at once and are apart. */
static OUT_OF_LINE int apart(const int *outer, int n)
{
    const int t[] = { 7, 8, 9, 10 };
    if (outer == t) return -1000;
    return n == 0 ? t[1] : t[n & 3] + apart(t, n - 1);
}
static const int *left;
static OUT_OF_LINE int kept_for_later(int n)
{
    const int t[] = { 7, 8, 9, 10 };
    int same = left == t;
    left = t;
    int r = n == 0 ? 0 : kept_for_later(n - 1);
    return r + same * 100 + t[n & 3];
}
static OUT_OF_LINE int two_at_once(int i) { const int a[4] = { 1, 2, 3, 4 }, b[4] = { 1, 2, 3, 4 }; return (const void *)a == (const void *)b ? -1 : a[i] + b[i]; }

int main(void)
{
    volatile int one = 1, two = 2, three = 3;
    if (by_index(three) != 44 || by_index(one * 7) != 88) return 1;
    if (by_pointer('b') != 11 || by_pointer('0') != 0 || by_pointer('z') != -1) return 2;
    if (in_a_structure(two) != 33 || in_a_structure(three) != 80 || in_a_structure(9) != -1) return 3;
    if (of_a_copy(one, 5) != 206) return 4;
    if (with_a_choice(one, two) != 3 || with_a_choice(0, two) != 30) return 5;
    if (in_a_helper(three) != 60 || in_a_helper(8) != 14764) return 6;
    if (written(two, two) != 103 || written(two, three) != 4) return 7;
    if (on_one_way(one, two) != 5 || on_one_way(three, three) != 18 || on_one_way(4, one) != 14) return 8;
    if (filled_again(5) != 2703) return 9;
    if (apart(NULL, three) != 35) return 10;
    if (kept_for_later(three) != 34) return 11;
    if (two_at_once(two) != 6) return 12;
    return 0;
}
