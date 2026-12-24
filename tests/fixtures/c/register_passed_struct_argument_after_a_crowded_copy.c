// System V x86-64 ABI 3.2.3: a 16-byte structure of two INTEGER eightbytes
// is passed in the next two general registers; a 24-byte one is of class
// MEMORY and copied to the argument area. The call to `join` below copies
// `d` to that area after its slice argument's two values are formed, while
// k0..k3 and the copy's values occupy the registers. The slice must still
// arrive as {paths, 1}.
struct str {
    const char *ptr;
    unsigned long len;
};
struct slice {
    const struct str *ptr;
    unsigned long len;
};
struct handle {
    int fd;
};
struct dir {
    struct str path;
    struct handle h;
};
struct pair {
    void *ctx;
    const void *vtable;
};
struct ret {
    unsigned long len;
    const void *ptr;
    unsigned long sum;
};
struct opts {
    unsigned long pad[4];
    struct dir local;
};
struct cache {
    struct dir root;
};

const struct str paths[1] = {{"a", 1}};
unsigned long seen;

static struct ret join_dirs(struct dir e, struct dir d, struct pair a, struct slice s) {
    struct ret r = {s.len, s.ptr, e.path.len + d.path.len + (a.ctx != 0)};
    return r;
}
static void sink_dir(struct dir d) { seen += (unsigned long)d.h.fd; }
static void keep_cache(struct cache *c) { seen += c->root.path.len; }

// Calls through these stay opaque to the interprocedural passes, which
// would otherwise change how the arguments are passed.
struct ret (*volatile join)(struct dir, struct dir, struct pair, struct slice) = join_dirs;
void (*volatile sink)(struct dir) = sink_dir;
void (*volatile keep)(struct cache *) = keep_cache;

struct ret f(struct pair a, struct opts o, struct handle h, const unsigned long *p) {
    unsigned long k0 = p[0] * 3, k1 = p[1] * 5, k2 = p[2] * 7, k3 = p[3] * 9;
    struct opts copy = o;
    const struct dir *src = &copy.local;
    struct dir d = *src;
    struct cache c;
    c.root = d;
    keep(&c);
    d.h = h;
    sink(d);
    d = *src;
    struct ret r = join(*src, d, a, (struct slice){paths, 1});
    r.sum += k0 ^ k1 ^ k2 ^ k3;
    return r;
}

int main(void) {
    static const unsigned long p[4] = {1, 2, 3, 4};
    struct opts o = {{0, 0, 0, 0}, {{"x", 7}, {3}}};
    struct pair a = {0, 0};
    struct ret r = f(a, o, (struct handle){5}, p);
    unsigned long k = 3 ^ 10 ^ 21 ^ 36;
    return !(r.len == 1 && r.ptr == paths && r.sum == 14 + k && seen == 12);
}
