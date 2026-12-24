/* Structures passed by value between C and BIND(C) Fortran procedures: each
   side sums the structure the other passes and spoils its own copy. */
#include <stdio.h>
#include <string.h>

struct t_i { int a; };
struct t_ii { int a, b; };
struct t_iid { int a, b; double d; };
struct t_ff { float x, y; };
struct t_f4 { float x[4]; };
struct t_ddd { double x, y, z; };
struct t_d5 { double x[5]; };
struct t_ia { int a[10]; };
struct t_nest { struct t_ii p; double w; };
struct t_ch { char s[6]; short n; };
struct t_pad { double d; char c; };
struct t_i4 { int a, b, c, d; };

static double s_i(struct t_i s) { return s.a; }
static double s_ii(struct t_ii s) { return s.a + 10.0 * s.b; }
static double s_iid(struct t_iid s) { return s.a + 10.0 * s.b + 100.0 * s.d; }
static double s_ff(struct t_ff s) { return s.x + 10.0 * s.y; }
static double s_f4(struct t_f4 s)
{
    return s.x[0] + 10.0 * s.x[1] + 100.0 * s.x[2] + 1000.0 * s.x[3];
}
static double s_ddd(struct t_ddd s) { return s.x + 10.0 * s.y + 100.0 * s.z; }
static double s_d5(struct t_d5 s)
{
    double r = 0, w = 1;
    for (int i = 0; i < 5; i++, w *= 10)
        r += w * s.x[i];
    return r;
}
static double s_ia(struct t_ia s)
{
    double r = 0;
    for (int i = 0; i < 10; i++)
        r += (i + 1) * s.a[i];
    return r;
}
static double s_nest(struct t_nest s) { return s_ii(s.p) + 100.0 * s.w; }
static double s_ch(struct t_ch s)
{
    double r = 1000.0 * s.n;
    for (int i = 0; i < 6; i++)
        r += (i + 1) * s.s[i];
    return r;
}
static double s_pad(struct t_pad s) { return s.d + 10.0 * s.c; }
static double s_i4(struct t_i4 s) { return s.a + 10.0 * s.b + 100.0 * s.c + 1000.0 * s.d; }

#define CALLEE(T)                                                                  \
    double c_##T(int k, struct t_##T s, double z)                                  \
    {                                                                              \
        double r = 1000.0 * k + s_##T(s) + z;                                      \
        struct t_##T *volatile p = &s;                                             \
        memset(p, 0x5a, sizeof s);                                                 \
        return r;                                                                  \
    }                                                                              \
    double f_##T(int k, struct t_##T s, double z);
CALLEE(i)
CALLEE(ii)
CALLEE(iid)
CALLEE(ff)
CALLEE(f4)
CALLEE(ddd)
CALLEE(d5)
CALLEE(ia)
CALLEE(nest)
CALLEE(ch)
CALLEE(pad)
CALLEE(i4)

double c_many5(int a1, int a2, int a3, int a4, int a5, struct t_i4 s, int t)
{
    double r = a1 + 2 * a2 + 3 * a3 + 4 * a4 + 5 * a5 + 100.0 * s_i4(s) + 1e6 * t;
    struct t_i4 *volatile p = &s;
    memset(p, 0x5a, sizeof s);
    return r;
}

double c_many7(int a1, int a2, int a3, int a4, int a5, int a6, int a7, struct t_i4 s, int t)
{
    double r = a1 + 2 * a2 + 3 * a3 + 4 * a4 + 5 * a5 + 6 * a6 + 7 * a7 + 100.0 * s_i4(s)
        + 1e6 * t;
    struct t_i4 *volatile p = &s;
    memset(p, 0x5a, sizeof s);
    return r;
}

double c_manyd7(double d1, double d2, double d3, double d4, double d5, double d6, double d7,
                struct t_f4 s, double t)
{
    double r = d1 + 2 * d2 + 3 * d3 + 4 * d4 + 5 * d5 + 6 * d6 + 7 * d7 + 100.0 * s_f4(s)
        + 1e6 * t;
    struct t_f4 *volatile p = &s;
    memset(p, 0x5a, sizeof s);
    return r;
}

static const struct t_i v_i = {5};
static const struct t_ii v_ii = {1, 2};
static const struct t_iid v_iid = {1, 2, 3.5};
static const struct t_ff v_ff = {1.5f, 2.5f};
static const struct t_f4 v_f4 = {{1, 2, 3, 4}};
static const struct t_ddd v_ddd = {1.5, 2.5, 3.5};
static const struct t_d5 v_d5 = {{1, 2, 3, 4, 5}};
static const struct t_ia v_ia = {{1, 2, 3, 4, 5, 6, 7, 8, 9, 10}};
static const struct t_nest v_nest = {{1, 2}, 3.5};
static const struct t_ch v_ch = {{'a', 'b', 'c', 'd', 'e', 'f'}, 7};
static const struct t_pad v_pad = {2.5, 'z'};
static const struct t_i4 v_i4 = {1, 2, 3, 4};
static int wrong_k;

#define RESULT(T)                                                                  \
    struct t_##T c_mk_##T(int k)                                                   \
    {                                                                              \
        wrong_k += k != 7;                                                         \
        return v_##T;                                                              \
    }                                                                              \
    struct t_##T g_##T(int k);
RESULT(i)
RESULT(ii)
RESULT(iid)
RESULT(ff)
RESULT(f4)
RESULT(ddd)
RESULT(d5)
RESULT(ia)
RESULT(nest)
RESULT(ch)
RESULT(pad)
RESULT(i4)

double f_many5(int, int, int, int, int, struct t_i4, int);
double f_many7(int, int, int, int, int, int, int, struct t_i4, int);
double f_manyd7(double, double, double, double, double, double, double, struct t_f4, double);

static int wrong;

static void expect(int id, double got, double want)
{
    if (got != want) {
        printf("C: wrong %d: %g, not %g\n", id, got, want);
        wrong++;
    }
}

#define CHECK(id, T, v)                                                             \
    do {                                                                            \
        double before = s_##T(v);                                                   \
        expect(id, f_##T(3, v, 0.5), 3000.0 + before + 0.5);                        \
        expect(100 + id, s_##T(v), before);                                         \
    } while (0)

int c_drive(void)
{
    struct t_i i = {5};
    struct t_ii ii = {1, 2};
    struct t_iid iid = {1, 2, 3.5};
    struct t_ff ff = {1.5f, 2.5f};
    struct t_f4 f4 = {{1, 2, 3, 4}};
    struct t_ddd ddd = {1.5, 2.5, 3.5};
    struct t_d5 d5 = {{1, 2, 3, 4, 5}};
    struct t_ia ia = {{1, 2, 3, 4, 5, 6, 7, 8, 9, 10}};
    struct t_nest nest = {{1, 2}, 3.5};
    struct t_ch ch = {{'a', 'b', 'c', 'd', 'e', 'f'}, 7};
    struct t_pad pad = {2.5, 'z'};
    struct t_i4 i4 = {1, 2, 3, 4};
    CHECK(1, i, i);
    CHECK(2, ii, ii);
    CHECK(3, iid, iid);
    CHECK(4, ff, ff);
    CHECK(5, f4, f4);
    CHECK(6, ddd, ddd);
    CHECK(7, d5, d5);
    CHECK(8, ia, ia);
    CHECK(9, nest, nest);
    CHECK(10, ch, ch);
    CHECK(11, pad, pad);
    CHECK(12, i4, i4);
    expect(13, f_many5(1, 2, 3, 4, 5, i4, 6), 6432155.0);
    expect(14, f_many7(1, 2, 3, 4, 5, 6, 7, i4, 8), 8432240.0);
    expect(15, f_manyd7(1, 2, 3, 4, 5, 6, 7, f4, 8), 8432240.0);
    expect(16, s_i4(i4) + s_f4(f4), 8642.0);
    expect(200, s_i(g_i(7)), s_i(v_i));
    expect(201, s_ii(g_ii(7)), s_ii(v_ii));
    expect(202, s_iid(g_iid(7)), s_iid(v_iid));
    expect(203, s_ff(g_ff(7)), s_ff(v_ff));
    expect(204, s_f4(g_f4(7)), s_f4(v_f4));
    expect(205, s_ddd(g_ddd(7)), s_ddd(v_ddd));
    expect(206, s_d5(g_d5(7)), s_d5(v_d5));
    expect(207, s_ia(g_ia(7)), s_ia(v_ia));
    expect(208, s_nest(g_nest(7)), s_nest(v_nest));
    expect(209, s_ch(g_ch(7)), s_ch(v_ch));
    expect(210, s_pad(g_pad(7)), s_pad(v_pad));
    expect(211, s_i4(g_i4(7)), s_i4(v_i4));
    expect(212, wrong_k, 0);
    return wrong;
}
