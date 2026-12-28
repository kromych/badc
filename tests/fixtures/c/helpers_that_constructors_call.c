// The startup code calls a constructor and the exit code a destructor (GNU
// function attributes), so the calls these make count among the calls of the
// helpers they share with the rest of the unit. Returns 0 when each call was
// made with its own argument.
static int total, marks, sum;

__attribute__((noinline)) static void add(int n) {
    if (n == 10) marks |= 1;
    total += n;
}

__attribute__((noinline)) static int scaled(int n, int by) { return n * by; }

__attribute__((constructor)) static void first(void) { add(10); }

// Called by the startup code and by `main`.
__attribute__((constructor)) static void again(void) { sum += scaled(7, 3); }

int main(void) {
    add(20);
    sum += scaled(100, 2);
    again();
    if (marks != 1) return 1;
    if (total != 30) return 2;
    if (sum != 242) return 3;
    return 0;
}
