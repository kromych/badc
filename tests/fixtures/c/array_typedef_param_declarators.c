// C17 6.7.6.3p7 adjusts a parameter declared as an array to a pointer to
// its element, an array typedef with no derivation included. A declarator
// whose outermost derivation is a pointer, leading or inside parentheses,
// declares a pointer to the typedef's array, which the rule leaves as is.

typedef int row3[3];
typedef int row[];

int grouped(row3 (*r)[2]);
int grouped_abstract(row3 (*)[2]);
int lone(row3(*));
int open_leading(row *);
int open_grouped(row(*p));
int plain(row3 r);
int parenthesized(row3(r));
int bounded(row3[2]);
int leading(row3 *r);
int pointers(row3(*r[2]));

int main(void) {
    row3 a[2] = {{1, 2, 3}, {4, 5, 6}};
    row3 *b[2] = {&a[0], &a[1]};
    int o[2] = {7, 8};
    if (grouped(&a) != 6) {
        return 1;
    }
    if (grouped_abstract(&a) != 6) {
        return 2;
    }
    if (lone(&a[1]) != 6) {
        return 3;
    }
    if (open_leading(&o) != 8 || open_grouped(&o) != 8) {
        return 4;
    }
    if (plain(a[0]) != 3 || parenthesized(a[0]) != 3) {
        return 5;
    }
    if (bounded(a) != 6 || leading(&a[1]) != 6) {
        return 6;
    }
    if (pointers(b) != 6) {
        return 7;
    }
    return 0;
}

int grouped(row3 (*r)[2]) { return sizeof(*r) == sizeof(row3[2]) ? (*r)[1][2] : -1; }
int grouped_abstract(row3 (*r)[2]) { return sizeof(*r) == sizeof(row3[2]) ? (*r)[1][2] : -1; }
int lone(row3(*r)) { return sizeof(*r) == sizeof(row3) ? (*r)[2] : -1; }
int open_leading(row *p) { return (*p)[1]; }
int open_grouped(row(*p)) { return (*p)[1]; }
int plain(row3 r) { return sizeof(r) == sizeof(int *) ? r[2] : -1; }
int parenthesized(row3(r)) { return sizeof(r) == sizeof(int *) ? r[2] : -1; }
int bounded(row3 r[2]) { return sizeof(*r) == sizeof(row3) ? r[1][2] : -1; }
int leading(row3 *r) { return sizeof(*r) == sizeof(row3) ? (*r)[2] : -1; }
int pointers(row3(*r[2])) { return sizeof(**r) == sizeof(row3) ? (*r[1])[2] : -1; }
