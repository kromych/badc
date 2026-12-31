/* C17 6.5.2.2p6: a call without a prototype passes each argument by its own
 * type after the default promotions, also where the caller provides the memory
 * for the result. */
struct pair { int a, b; };
struct big { long v[5]; };
struct floats { float x, y; };
struct doubles { double x, y, z; };
struct mixed { double d; int i; };
struct byte { char c; };

struct pair make();
struct big large();
struct doubles back();
long double wide();
double sum();
long many();

int main(void) {
    struct pair p = {3, 5};
    struct big s = {{1, 2, 3, 4, 5}};
    struct floats f = {1.5f, 2.5f};
    struct doubles d = {1, 2, 3};
    struct mixed m = {1.25, 4};
    struct byte b = {7};
    float half = 0.5f;
    short z = -3;
    char c = 'c';

    if (make(1, 2).b != 2 || make(p.a, p.b).a != 3)
        return 1;
    s = large(1, 2.5, s, p);
    if (s.v[0] != 1 || s.v[1] != 13 || s.v[4] != 5)
        return 2;
    d = back(f, half, c);
    if (d.x != 1.5 || d.y != 3 || d.z != 'c')
        return 3;
    if (wide(p, half, c, s) != 3 + 0.5L + 'c' + 13)
        return 4;
    if (sum(b, m, f, d, z) != 7 + 1.25 + 4 + 1.5 + 2.5 + 1.5 + 3 + 'c' - 3)
        return 5;
    if (many(1, 2, 3, 4, 5, 6, 7, 8.5, p, s, z, m) != 28 + 8 + 3 + 5 + 13 - 3 + 4)
        return 6;
    return 0;
}

struct pair make(a, b) int a, b; {
    struct pair p;
    p.a = a;
    p.b = b;
    return p;
}

struct big large(a, d, s, p) int a; double d; struct big s; struct pair p; {
    s.v[1] = a + (long)d + s.v[4] + p.b;
    return s;
}

struct doubles back(f, half, c) struct floats f; float half; char c; {
    struct doubles d;
    d.x = f.x;
    d.y = f.y + half;
    d.z = c;
    return d;
}

long double wide(p, half, c, s) struct pair p; float half; char c; struct big s; {
    return p.a + half + c + s.v[1];
}

double sum(b, m, f, d, z) struct byte b; struct mixed m; struct floats f; struct doubles d; short z; {
    return b.c + m.d + m.i + f.x + f.y + d.x + d.y + d.z + z;
}

long many(a, b, c, d, e, f, g, h, p, s, z, m) int a, b, c, d, e, f, g; double h; struct pair p; struct big s; short z; struct mixed m; {
    return a + b + c + d + e + f + g + (long)h + p.a + p.b + s.v[1] + z + m.i;
}
