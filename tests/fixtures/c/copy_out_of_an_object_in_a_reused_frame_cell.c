// C17 6.2.4p2: an object exists for its lifetime only, so -O may give the
// storage of a local whose value is never read again to a later object. Here
// p's store is dead once q, never read, drops out, and p's cell may become
// that of l[1]. l's initialization writes the cell; the copy out of l[1]
// reads l's bytes, not the value last stored to p.
struct pair {
    unsigned lo;
    unsigned hi;
};

struct pair out;
int target;

__attribute__((noinline)) static void copy_second(void) {
    int *p = &target;
    int **q[2];
    q[1] = &p;
    struct pair l[2] = {{0, 0x66050866u}, {0, 0x66050866u}};
    out = l[1];
}

int main(void) {
    copy_second();
    return out.lo != 0 || out.hi != 0x66050866u;
}
