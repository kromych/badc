// A call whose arguments become constant only after its value is already
// unknown stays a call, so interprocedural constant propagation passes its
// arguments to the callee: `f(x, 1)` is reached before `h` settles `x` to 0,
// and `f`'s first parameter is then not the 17188 the other call passes.
//
// Returns 0 on success, otherwise the number of the failing check.

static volatile long vol = 3;

__attribute__((noinline)) static long f(long a, long b) { return a * b; }

__attribute__((noinline)) static long h(long p) { return p & 0; }

int main(void) {
    long x = h(vol);
    long r1 = f(17188, vol);
    long r2 = f(x, 1);
    if (r1 != 51564)
        return 1;
    if (r2 != 0)
        return 2;
    return 0;
}
