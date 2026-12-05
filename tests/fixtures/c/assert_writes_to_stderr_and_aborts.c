// A failed assertion writes to stderr and calls abort, which raises
// SIGABRT (C17 7.2.1.1p2), and each inclusion of <assert.h> defines assert
// after the state of NDEBUG at that point (C17 7.2p1). Exits 0 when the
// SIGABRT handler runs.
#include <assert.h>
#include <signal.h>
#include <stdlib.h>

static void on_abort(int sig) {
    _Exit(sig == SIGABRT ? 0 : 3);
}

static int checked(int x) {
    assert(x > 0);
    return x;
}

#define NDEBUG
#include <assert.h>

static int unchecked(int x) {
    assert(x > 0);
    return x;
}

int main(void) {
    if (signal(SIGABRT, on_abort) == SIG_ERR) {
        return 1;
    }
    if (unchecked(-1) != -1) {
        return 2;
    }
    checked(-1);
    return 4;
}
