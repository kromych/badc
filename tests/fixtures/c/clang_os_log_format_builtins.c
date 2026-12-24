// clang's `__builtin_os_log_format(buf, fmt, ...)` fills `buf` with a summary
// byte (1: a private item, 2: an item other than a scalar), the item count,
// and per item a descriptor byte (kind << 4 | privacy), a size byte, and the
// argument as the default argument promotions leave it.
// `__builtin_os_log_format_buffer_size` is that size, an integer constant
// expression. The expected bytes are Apple clang 21's.
#include <string.h>

static unsigned char sized[__builtin_os_log_format_buffer_size("%d %s", 1, "x")];
_Static_assert(sizeof sized == 2 + 6 + 10, "a constant size");

static int same(const unsigned char *got, unsigned n, const unsigned char *want, unsigned m) {
    return n == m && memcmp(got, want, n) == 0;
}

#define CHECK(id, want, ...)                                                    \
    do {                                                                        \
        static const unsigned char w[] = {want};                                \
        unsigned char buf[__builtin_os_log_format_buffer_size(__VA_ARGS__)];    \
        memset(buf, 0xee, sizeof buf);                                          \
        if (__builtin_os_log_format(buf, __VA_ARGS__) != buf ||                 \
            !same(buf, sizeof buf, w, sizeof w))                                \
            return id;                                                          \
    } while (0)
#define B(...) __VA_ARGS__

static int calls;
static int next(void) { return ++calls; }

int main(void) {
    void *p = (void *)0x99;
    const char *s = (const char *)0x1234;
    signed char c = -2;
    float f = 2.0f;
    long long ll = 0x0102030405060708;
    CHECK(1, B(0, 0), "plain %%");
    CHECK(2, B(0, 1, 0, 4, 0x44, 0x33, 0x22, 0x11), "%d", 0x11223344);
    CHECK(3, B(0, 1, 0, 4, 0xfe, 0xff, 0xff, 0xff), "%hhd", c);
    CHECK(4, B(0, 1, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0x40), "%f", f);
    CHECK(5, B(0, 1, 0, 8, 8, 7, 6, 5, 4, 3, 2, 1), "%lld", ll);
    CHECK(6, B(2, 1, 0x20, 8, 0x34, 0x12, 0, 0, 0, 0, 0, 0), "%s", s);
    CHECK(7, B(2, 1, 0x22, 8, 0x34, 0x12, 0, 0, 0, 0, 0, 0), "%{ public }s", s);
    CHECK(8, B(1, 1, 0x01, 4, 7, 0, 0, 0), "%{private,public}d", 7);
    CHECK(9, B(3, 1, 0x25, 8, 0x34, 0x12, 0, 0, 0, 0, 0, 0), "%{sensitive}s", s);
    CHECK(10, B(2, 2, 0x10, 4, 5, 0, 0, 0, 0x20, 8, 0x34, 0x12, 0, 0, 0, 0, 0, 0), "%.*s", 5, s);
    CHECK(11, B(3, 2, 0x11, 4, 16, 0, 0, 0, 0x21, 8, 0x34, 0x12, 0, 0, 0, 0, 0, 0),
          "%{private}.16s", s);
    CHECK(12, B(2, 2, 0x10, 4, 3, 0, 0, 0, 0x30, 8, 0x99, 0, 0, 0, 0, 0, 0, 0), "%.*P", 3, p);
    CHECK(13, B(2, 1, 0x62, 0), "%{public}m");
    CHECK(14, B(2, 2, 0x70, 8, 'a', 'b', 0, 0, 0, 0, 0, 0, 0x02, 4, 1, 0, 0, 0),
          "%{public, mask.ab}d", 1);
    CHECK(15, B(1, 3, 0, 4, 4, 0, 0, 0, 0, 4, 5, 0, 0, 0, 1, 4, 6, 0, 0, 0), "%{private}*.*d", 4,
          5, 6);
    CHECK(16, B(0, 2, 0, 4, 8, 0, 0, 0, 0, 4, 9, 0, 0, 0), "%2$*1$d", 8, 9);
    // A `%P` with no precision, or a conversion past the arguments, ends the
    // layout; an unknown conversion takes no argument.
    CHECK(17, B(2, 1, 0x30, 8, 0x99, 0, 0, 0, 0, 0, 0, 0), "%{public}P %d", p, 3);
    CHECK(18, B(0, 1, 0, 4, 1, 0, 0, 0), "%d %d %d", 1);
    CHECK(19, B(0, 1, 0, 4, 1, 0, 0, 0), "%y %d", 1, 2);
    // Each item evaluates its argument where it is stored, after the buffer;
    // an argument no item names is not evaluated.
    unsigned char buf[32];
    __builtin_os_log_format(buf, "%1$d %1$d", next());
    if (calls != 2 || buf[4] != 1 || buf[10] != 2)
        return 20;
    calls = 0;
    __builtin_os_log_format(buf, "%d", 1, next());
    if (calls != 0)
        return 21;
    __builtin_os_log_format((calls++, buf), "%d", calls);
    if (buf[4] != 1)
        return 22;
    return sizeof sized == __builtin_os_log_format_buffer_size("%d %s", 1, s) ? 0 : 23;
}
