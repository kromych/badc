// <strings.h>'s index and rindex, which msvcrt and the WASI library lack.

#if defined(_WIN32) || defined(__wasi__)

#include <string.h>

char *__c5_index(const char *s, int c) {
    return strchr(s, c);
}

char *__c5_rindex(const char *s, int c) {
    return strrchr(s, c);
}

extern __typeof__(__c5_index) index __attribute__((weak, alias("__c5_index")));
extern __typeof__(__c5_rindex) rindex __attribute__((weak, alias("__c5_rindex")));

#endif
