//! Tests for the alignment that an access records, with the check of the
//! interpreter for `Program::strict_align`: an access of its full width at an
//! address that is less aligned is a `Runtime` error.

use super::compile_str;
use crate::Vm;

/// The interpreter of `src` that checks each access.
fn checked(src: &str) -> Vm<crate::StdHost> {
    let mut program = compile_str(src);
    program.strict_align = true;
    Vm::new(program)
}

/// Reads and writes the parts of a packed object at each address from an
/// aligned one on, and objects of types whose names lower the alignment (GCC,
/// Common Type Attributes). It returns 42, or the number of the check that
/// fails.
pub(super) const UNDER_ALIGNED: &str = r#"
struct T { int x, y; };
struct L { long long a, b, c; };
typedef int v4 __attribute__((vector_size(16)));
struct __attribute__((packed)) P {
    char c; int a[4]; struct T t, ts[3]; int m[3][2]; struct { short s; int i; } in;
    union { int i; long long g; } u; v4 v; long long l[2]; double d; float f[2]; __int128 w;
    struct L big; long double ld; unsigned b1 : 5, b2 : 20; int *q; struct T *tp;
};
typedef int i1 __attribute__((aligned(1)));
typedef long long l2 __attribute__((aligned(2)));
typedef struct T t1 __attribute__((aligned(1)));
typedef v4 v1 __attribute__((aligned(1)));
struct Held { i1 *p; };

static _Alignas(16) unsigned char room[512];
static int whole[4] = {1, 2, 3, 4};
static struct T pairs[2] = {{5, 6}, {7, 8}};

static int bytes(const unsigned char *at) {
    unsigned v = 0;
    for (int i = 0; i < 4; i++) v |= (unsigned)at[i] << 8 * i;
    return (int)v;
}
static struct T same(struct T v) { return v; }
static struct L same_l(struct L v) { return v; }
static long double same_ld(long double v) { return v; }

#define PLACE(m) (raw + __builtin_offsetof(struct P, m))
/* An `int` that is written, stepped, and read, and what is at its address. */
#define INT(n, lvalue, at) do { \
    (lvalue) = (n) * 65537; if (bytes(at) != (n) * 65537) return (n); \
    (lvalue) += 3; (lvalue)++; if ((lvalue) != (n) * 65537 + 4) return (n); \
} while (0)
#define PAIR(n, value, a, b) do { struct T got = (value); if (got.x != (a) || got.y != (b)) return (n); } while (0)

static int parts(unsigned char *raw, int i, int j) {
    struct P *p = (struct P *)raw;
    INT(1, p->a[i], PLACE(a) + 4 * i);
    INT(2, *p->a, PLACE(a));
    INT(3, i[p->a], PLACE(a) + 4 * i);
    INT(4, p->t.y, PLACE(t) + 4);
    INT(5, (&p->t)->y, PLACE(t) + 4);
    INT(6, *&p->t.x, PLACE(t));
    INT(7, p->ts[i].y, PLACE(ts) + 8 * i + 4);
    INT(8, p->m[i][j], PLACE(m) + 8 * i + 4 * j);
    INT(9, (*p->m)[j], PLACE(m) + 4 * j);
    INT(10, p->in.i, PLACE(in) + 4);
    INT(11, p->u.i, PLACE(u));
    INT(12, p->v[i], PLACE(v) + 4 * i);
    p->q = whole; p->tp = pairs;
    INT(13, p->q[i], (unsigned char *)(whole + i));
    INT(14, p->tp[j].y, (unsigned char *)&pairs[j].y);

    struct T t = {i, 9};
    p->t = t; PAIR(15, p->t, i, 9);
    p->ts[j] = (struct T){j, 4}; PAIR(16, p->ts[j], j, 4);
    p->ts[2] = p->t; PAIR(17, same(p->ts[2]), i, 9);
    p->t = same((struct T){2, 3}); PAIR(18, ({ p->t; }), 2, 3);
    if ((i ? p->t : t).y != (i ? 3 : 9) || (p->t = t).y != 9) return 19;
    __builtin_memcpy(&p->ts[i], &t, sizeof t); __builtin_memmove(&p->t, &p->ts[i], sizeof t);
    PAIR(20, p->t, i, 9);
    __builtin_memset(&p->t, 0, sizeof t); PAIR(21, p->t, 0, 0);
    struct L big = {1, 2, 3}; p->big = big; big = same_l(p->big);
    if (big.a != 1 || big.c != 3 || p->big.b != 2) return 22;

    p->l[j] = 1LL << 40; p->l[j] |= 5; if (p->l[j] != (1LL << 40) + 5) return 23;
    p->d = 1.5; p->d += 1; if (p->d != 2.5) return 24;
    p->f[j] = 0.5f; p->f[j] += 1; if (p->f[j] != 1.5f) return 25;
    p->w = i; p->w += 5; p->w++; if ((long long)p->w != i + 6 || !p->w) return 26;
    if (__builtin_add_overflow((__int128)i, 3, &p->w) || p->w != i + 3) return 27;
    if (__builtin_add_overflow(i, 3, &p->a[i]) || p->a[i] != i + 3) return 28;
    v4 v = {1, 2, 3, 4}; p->v = v; p->v += v; v = p->v * p->v; if (v[i] != 4 * (i + 1) * (i + 1)) return 29;
    p->ld = i; p->ld += 1; p->ld++; if ((int)p->ld != i + 2 || p->ld > 9 || -p->ld != -(i + 2)) return 30;
    p->ld = same_ld(p->ld); if (p->ld != i + 2) return 31;
    p->b1 = 9; p->b2 = 1000; p->b2++; if (p->b1 != 9 || p->b2 != 1001) return 32;
    for (int k = 0; k < 4; k++) p->a[k] = whole[k];
    for (int k = 0; k < 4; k++) if (p->a[k] != whole[k]) return 33;
    struct P copy = *p; if (copy.a[i] != whole[i] || copy.b2 != 1001) return 34;
    return 0;
}

static int names(unsigned char *raw, int i) {
    i1 *p = (i1 *)raw, (*row)[4] = (i1 (*)[4])raw;
    struct Held held = {p};
    INT(41, *p, raw);
    INT(42, p[i], raw + 4 * i);
    INT(43, *(p + i), raw + 4 * i);
    INT(44, (*row)[i], raw + 4 * i);
    INT(45, held.p[i], raw + 4 * i);
    INT(46, *(i ? p : p + 1), raw + (i ? 0 : 4));
    INT(47, *(__typeof__(*p) *)(raw + 4), raw + 4);
    t1 *t = (t1 *)raw;
    INT(48, t->y, raw + 4);
    INT(49, t[i].x, raw + 8 * i);
    *t = (struct T){i, 1}; PAIR(50, *t, i, 1);
    t[1] = *t; PAIR(51, same(t[1]), i, 1);
    v1 *v = (v1 *)raw; *v = (v4){1, 2, 3, i}; v4 two = *v + *v; if (two[3] != 2 * i) return 52;
    return 0;
}

int main(void) {
    for (int k = 0; k < 9; k++)
        for (int i = 0; i < 3; i++) {
            int failed = parts(room + k, i, i & 1);
            if (!failed) failed = names(room + k, i);
            if (failed) return failed;
        }
    for (int k = 0; k < 8; k += 2) {
        l2 *p = (l2 *)(room + k);
        *p = 1LL << 40; ++*p; p[1] = *p;
        if (p[1] != (1LL << 40) + 1) return 60;
    }
    return 42;
}
"#;

#[test]
fn an_access_is_as_wide_as_its_place_is_aligned_for() {
    assert_eq!(checked(UNDER_ALIGNED).run().expect("run"), 42);
}

/// Types that differ only in the alignment of a name are compatible, so an object, a
/// function, and a pointer can be declared with either.
#[test]
fn an_alignment_of_a_name_leaves_types_compatible() {
    let src = "typedef int i1 __attribute__((aligned(1)));\n\
        typedef int row1[3] __attribute__((aligned(1)));\n\
        typedef struct T { int x; } t1 __attribute__((aligned(1)));\n\
        extern int whole; extern i1 whole; int whole = 1;\n\
        i1 *at(int *p, i1 *q); int *at(i1 *p, int *q) { return *p > *q ? p : q; }\n\
        extern int (*rows)[3]; extern row1 *rows; int (*rows)[3];\n\
        extern int held[2]; extern i1 held[]; i1 held[2] = {2, 3};\n\
        extern struct T one; extern t1 one; t1 one = {4};\n\
        _Static_assert(__builtin_types_compatible_p(i1 *, int *), \"\");\n\
        _Static_assert(__builtin_types_compatible_p(i1 (*)[3], int (*)[3]), \"\");\n\
        _Static_assert(_Generic((i1 *)0, int *: 1, default: 0), \"\");\n\
        _Static_assert(_Alignof(i1) == 1 && _Alignof(int) == 4 && _Alignof(i1 *) == _Alignof(int *), \"\");\n\
        int main(void) { rows = &(int[1][3]){{5, 6, 7}}[0];\n\
            i1 *p = &whole; int *q = p; int (*f)(int *) = (int (*)(i1 *))0;\n\
            return *at(p, q) + held[1] + one.x + (*rows)[2] + (f == 0) - 16; }\n";
    assert_eq!(Vm::new(compile_str(src)).run().expect("run"), 0);
}

/// An access to an x87 value has ten bytes, and the alignment of its object of sixteen.
#[test]
fn an_x87_value_is_as_aligned_as_its_object() {
    let src = "long double x = 2.5L;\n\
        int main(void) { long double y = x; x = y + y; return x != 5; }\n";
    let mut program = crate::Compiler::with_target(src.to_string(), crate::Target::LinuxX64)
        .compile()
        .expect("compile");
    program.strict_align = true;
    assert_eq!(Vm::new(program).run().expect("run"), 0);
}

/// The type of a pointer says how its target is aligned (C17 6.3.2.3p7), so
/// the check is of the program, too.
#[test]
fn a_pointer_to_a_less_aligned_object_is_caught() {
    let src = "static _Alignas(8) char room[16];\n\
        struct T { int x, y; };\n\
        int main(int argc, char **argv) {\n\
            int *p = (int *)(room + argc);\n\
            struct T *t = (struct T *)(room + 2 * argc);\n\
            return argv[1] ? t[0].x = 1, *t = (struct T){1, 2}, 0 : *p;\n\
        }\n";
    let run = |args: &[&str]| {
        (checked(src).with_args(args.iter().copied()))
            .run()
            .map_err(|e| e.to_string())
    };
    let read = run(&["program"]).expect_err("a misaligned read");
    assert!(
        read.contains("misaligned access: read of 4 bytes"),
        "{read}"
    );
    assert_eq!(run(&["program", "a", "b", "c"]), Ok(0));
    assert_eq!(Vm::new(compile_str(src)).run().expect("run"), 0);
}
