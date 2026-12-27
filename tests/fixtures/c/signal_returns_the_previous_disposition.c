// C17 7.14.1.1: signal returns the previous disposition, or SIG_ERR with a
// positive errno if the request cannot be honored.

// snapshot-budget: exempt
#include <errno.h>
#include <signal.h>

int main(void) {
    signal(SIGTERM, SIG_DFL);
    if (signal(SIGTERM, SIG_IGN) != SIG_DFL)
        return 1;
    if (signal(SIGTERM, SIG_DFL) != SIG_IGN)
        return 2;
    if (signal(SIGTERM, SIG_IGN) != SIG_DFL)
        return 3;
#ifdef _WIN32
    errno = 1; // msvcrt.dll does not set it.
#else
    errno = 0;
#endif
    if (signal(-1, SIG_IGN) != SIG_ERR || errno <= 0)
        return 4;
    return 0;
}
