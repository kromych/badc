// Core WASI Preview 1 C library for `--target=wasm32-wasi`.
// Provides WASI syscall wrappers, preopen path resolution, 16-byte-aligned
// coalescing allocator, errno, process exit/atexit, POSIX fd/fs/dir I/O,
// string/ctype/stdlib/locale/signal/wchar/wctype routines.

#ifdef __wasi__

#define _GNU_SOURCE 1
#include <ctype.h>
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <libgen.h>
#include <limits.h>
#include <locale.h>
#include <sched.h>
#include <signal.h>
#include <stdarg.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <sys/uio.h>
#include <unistd.h>
#include <wchar.h>
#include <wctype.h>

// ---- WASI Preview 1 imports ----

struct __wasi_iovec {
    uint32_t buf;
    uint32_t buf_len;
};

struct __wasi_ciovec {
    uint32_t buf;
    uint32_t buf_len;
};

#define __WASI_P(p) ((uint32_t)(uintptr_t)(p))

struct __wasi_fdstat {
    unsigned char fs_filetype;
    unsigned char __pad0;
    unsigned short fs_flags;
    unsigned int __pad1;
    unsigned long long fs_rights_base;
    unsigned long long fs_rights_inheriting;
};

struct __wasi_filestat {
    unsigned long long dev;
    unsigned long long ino;
    unsigned char filetype;
    unsigned char __pad[7];
    unsigned long long nlink;
    unsigned long long size;
    unsigned long long atim;
    unsigned long long mtim;
    unsigned long long ctim;
};

struct __wasi_prestat {
    unsigned char tag;
    unsigned char __pad[3];
    uint32_t pr_name_len;
};

struct __wasi_dirent_hdr {
    unsigned long long d_next;
    unsigned long long d_ino;
    unsigned int d_namlen;
    unsigned char d_type;
    unsigned char __pad[3];
};

#define WASI_IMPORT(name) \
    __attribute__((import_module("wasi_snapshot_preview1"), import_name(name)))

extern _Noreturn void __wasi_proc_exit(unsigned int rval) WASI_IMPORT("proc_exit");
extern int __wasi_fd_close(int fd) WASI_IMPORT("fd_close");
extern int __wasi_fd_datasync(int fd) WASI_IMPORT("fd_datasync");
extern int __wasi_fd_filestat_set_size(int fd, unsigned long long size) WASI_IMPORT("fd_filestat_set_size");
extern int __wasi_fd_sync(int fd) WASI_IMPORT("fd_sync");
extern int __wasi_sched_yield(void) WASI_IMPORT("sched_yield");

#ifdef __wasm64__
extern int __wasi_raw_fd_fdstat_get(int fd, uint32_t stat) WASI_IMPORT("fd_fdstat_get");
extern int __wasi_raw_fd_filestat_get(int fd, uint32_t buf) WASI_IMPORT("fd_filestat_get");
extern int __wasi_raw_fd_pread(int fd, uint32_t iovs, uint32_t iovs_len,
                               unsigned long long offset, uint32_t nread) WASI_IMPORT("fd_pread");
extern int __wasi_raw_fd_prestat_get(int fd, uint32_t buf) WASI_IMPORT("fd_prestat_get");
extern int __wasi_raw_fd_prestat_dir_name(int fd, uint32_t path, uint32_t path_len)
    WASI_IMPORT("fd_prestat_dir_name");
extern int __wasi_raw_fd_pwrite(int fd, uint32_t iovs, uint32_t iovs_len,
                                unsigned long long offset, uint32_t nwritten) WASI_IMPORT("fd_pwrite");
extern int __wasi_raw_fd_read(int fd, uint32_t iovs, uint32_t iovs_len, uint32_t nread)
    WASI_IMPORT("fd_read");
extern int __wasi_raw_fd_readdir(int fd, uint32_t buf, uint32_t buf_len, unsigned long long cookie,
                                 uint32_t bufused) WASI_IMPORT("fd_readdir");
extern int __wasi_raw_fd_seek(int fd, long long offset, int whence, uint32_t newoffset)
    WASI_IMPORT("fd_seek");
extern int __wasi_raw_fd_write(int fd, uint32_t iovs, uint32_t iovs_len, uint32_t nwritten)
    WASI_IMPORT("fd_write");
extern int __wasi_raw_path_create_directory(int fd, uint32_t path, uint32_t path_len)
    WASI_IMPORT("path_create_directory");
extern int __wasi_raw_path_filestat_get(int fd, unsigned int flags, uint32_t path, uint32_t path_len,
                                        uint32_t buf) WASI_IMPORT("path_filestat_get");
extern int __wasi_raw_path_open(int dirfd, unsigned int dirflags, uint32_t path, uint32_t path_len,
                                unsigned int oflags, unsigned long long fs_rights_base,
                                unsigned long long fs_rights_inheriting, unsigned int fdflags,
                                uint32_t opened_fd) WASI_IMPORT("path_open");
extern int __wasi_raw_path_remove_directory(int fd, uint32_t path, uint32_t path_len)
    WASI_IMPORT("path_remove_directory");
extern int __wasi_raw_path_rename(int old_fd, uint32_t old_path, uint32_t old_len, int new_fd,
                                  uint32_t new_path, uint32_t new_len) WASI_IMPORT("path_rename");
extern int __wasi_raw_path_unlink_file(int fd, uint32_t path, uint32_t path_len)
    WASI_IMPORT("path_unlink_file");
extern int __wasi_raw_random_get(uint32_t buf, uint32_t buf_len) WASI_IMPORT("random_get");

static int __wasi_fd_fdstat_get(int fd, struct __wasi_fdstat *stat) {
    return __wasi_raw_fd_fdstat_get(fd, __WASI_P(stat));
}
static int __wasi_fd_filestat_get(int fd, struct __wasi_filestat *buf) {
    return __wasi_raw_fd_filestat_get(fd, __WASI_P(buf));
}
static int __wasi_fd_pread(int fd, const struct __wasi_iovec *iovs, size_t iovs_len,
                           unsigned long long offset, size_t *nread) {
    uint32_t n = 0;
    int rc = __wasi_raw_fd_pread(fd, __WASI_P(iovs), (uint32_t)iovs_len, offset, __WASI_P(&n));
    *nread = n;
    return rc;
}
static int __wasi_fd_prestat_get(int fd, struct __wasi_prestat *buf) {
    return __wasi_raw_fd_prestat_get(fd, __WASI_P(buf));
}
static int __wasi_fd_prestat_dir_name(int fd, char *path, size_t path_len) {
    return __wasi_raw_fd_prestat_dir_name(fd, __WASI_P(path), (uint32_t)path_len);
}
static int __wasi_fd_pwrite(int fd, const struct __wasi_ciovec *iovs, size_t iovs_len,
                            unsigned long long offset, size_t *nwritten) {
    uint32_t n = 0;
    int rc = __wasi_raw_fd_pwrite(fd, __WASI_P(iovs), (uint32_t)iovs_len, offset, __WASI_P(&n));
    *nwritten = n;
    return rc;
}
static int __wasi_fd_read(int fd, const struct __wasi_iovec *iovs, size_t iovs_len, size_t *nread) {
    uint32_t n = 0;
    int rc = __wasi_raw_fd_read(fd, __WASI_P(iovs), (uint32_t)iovs_len, __WASI_P(&n));
    *nread = n;
    return rc;
}
static int __wasi_fd_readdir(int fd, void *buf, size_t buf_len, unsigned long long cookie,
                             size_t *bufused) {
    uint32_t n = 0;
    int rc = __wasi_raw_fd_readdir(fd, __WASI_P(buf), (uint32_t)buf_len, cookie, __WASI_P(&n));
    *bufused = n;
    return rc;
}
static int __wasi_fd_seek(int fd, long long offset, int whence, unsigned long long *newoffset) {
    return __wasi_raw_fd_seek(fd, offset, whence, __WASI_P(newoffset));
}
static int __wasi_fd_write(int fd, const struct __wasi_ciovec *iovs, size_t iovs_len,
                           size_t *nwritten) {
    uint32_t n = 0;
    int rc = __wasi_raw_fd_write(fd, __WASI_P(iovs), (uint32_t)iovs_len, __WASI_P(&n));
    *nwritten = n;
    return rc;
}
static int __wasi_path_create_directory(int fd, const char *path, size_t path_len) {
    return __wasi_raw_path_create_directory(fd, __WASI_P(path), (uint32_t)path_len);
}
static int __wasi_path_filestat_get(int fd, unsigned int flags, const char *path, size_t path_len,
                                    struct __wasi_filestat *buf) {
    return __wasi_raw_path_filestat_get(fd, flags, __WASI_P(path), (uint32_t)path_len, __WASI_P(buf));
}
static int __wasi_path_open(int dirfd, unsigned int dirflags, const char *path, size_t path_len,
                            unsigned int oflags, unsigned long long fs_rights_base,
                            unsigned long long fs_rights_inheriting, unsigned int fdflags,
                            int *opened_fd) {
    return __wasi_raw_path_open(dirfd, dirflags, __WASI_P(path), (uint32_t)path_len, oflags,
                                fs_rights_base, fs_rights_inheriting, fdflags, __WASI_P(opened_fd));
}
static int __wasi_path_remove_directory(int fd, const char *path, size_t path_len) {
    return __wasi_raw_path_remove_directory(fd, __WASI_P(path), (uint32_t)path_len);
}
static int __wasi_path_rename(int old_fd, const char *old_path, size_t old_len, int new_fd,
                              const char *new_path, size_t new_len) {
    return __wasi_raw_path_rename(old_fd, __WASI_P(old_path), (uint32_t)old_len, new_fd,
                                  __WASI_P(new_path), (uint32_t)new_len);
}
static int __wasi_path_unlink_file(int fd, const char *path, size_t path_len) {
    return __wasi_raw_path_unlink_file(fd, __WASI_P(path), (uint32_t)path_len);
}
static int __wasi_random_get(void *buf, size_t buf_len) {
    return __wasi_raw_random_get(__WASI_P(buf), (uint32_t)buf_len);
}
#else
extern int __wasi_fd_fdstat_get(int fd, struct __wasi_fdstat *stat) WASI_IMPORT("fd_fdstat_get");
extern int __wasi_fd_filestat_get(int fd, struct __wasi_filestat *buf) WASI_IMPORT("fd_filestat_get");
extern int __wasi_fd_pread(int fd, const struct __wasi_iovec *iovs, size_t iovs_len,
                           unsigned long long offset, size_t *nread) WASI_IMPORT("fd_pread");
extern int __wasi_fd_prestat_get(int fd, struct __wasi_prestat *buf) WASI_IMPORT("fd_prestat_get");
extern int __wasi_fd_prestat_dir_name(int fd, char *path, size_t path_len) WASI_IMPORT("fd_prestat_dir_name");
extern int __wasi_fd_pwrite(int fd, const struct __wasi_ciovec *iovs, size_t iovs_len,
                            unsigned long long offset, size_t *nwritten) WASI_IMPORT("fd_pwrite");
extern int __wasi_fd_read(int fd, const struct __wasi_iovec *iovs, size_t iovs_len,
                          size_t *nread) WASI_IMPORT("fd_read");
extern int __wasi_fd_readdir(int fd, void *buf, size_t buf_len, unsigned long long cookie,
                             size_t *bufused) WASI_IMPORT("fd_readdir");
extern int __wasi_fd_seek(int fd, long long offset, int whence,
                          unsigned long long *newoffset) WASI_IMPORT("fd_seek");
extern int __wasi_fd_write(int fd, const struct __wasi_ciovec *iovs, size_t iovs_len,
                           size_t *nwritten) WASI_IMPORT("fd_write");
extern int __wasi_path_create_directory(int fd, const char *path,
                                        size_t path_len) WASI_IMPORT("path_create_directory");
extern int __wasi_path_filestat_get(int fd, unsigned int flags, const char *path, size_t path_len,
                                    struct __wasi_filestat *buf) WASI_IMPORT("path_filestat_get");
extern int __wasi_path_open(int dirfd, unsigned int dirflags, const char *path, size_t path_len,
                            unsigned int oflags, unsigned long long fs_rights_base,
                            unsigned long long fs_rights_inheriting, unsigned int fdflags,
                            int *opened_fd) WASI_IMPORT("path_open");
extern int __wasi_path_remove_directory(int fd, const char *path,
                                        size_t path_len) WASI_IMPORT("path_remove_directory");
extern int __wasi_path_rename(int old_fd, const char *old_path, size_t old_len, int new_fd,
                              const char *new_path, size_t new_len) WASI_IMPORT("path_rename");
extern int __wasi_path_unlink_file(int fd, const char *path,
                                   size_t path_len) WASI_IMPORT("path_unlink_file");
extern int __wasi_random_get(void *buf, size_t buf_len) WASI_IMPORT("random_get");
#endif

// ---- errno ----

static int g_errno;

int *errno_location(void) { return &g_errno; }
int *__errno_location(void) { return &g_errno; }

int __wasi_errno_to_posix(int w) {
    static const unsigned char map[] = {
        0, E2BIG, EACCES, EADDRINUSE, EADDRNOTAVAIL, EAFNOSUPPORT, EAGAIN, EALREADY,
        EBADF, EBADMSG, EBUSY, ECANCELED, ECHILD, ECONNABORTED, ECONNREFUSED, ECONNRESET,
        EDEADLK, EDESTADDRREQ, EDOM, EDQUOT, EEXIST, EFAULT, EFBIG, EHOSTUNREACH,
        EIDRM, EILSEQ, EINPROGRESS, EINTR, EINVAL, EIO, EISCONN, EISDIR,
        ELOOP, EMFILE, EMLINK, EMSGSIZE, EMULTIHOP, ENAMETOOLONG, ENETDOWN, ENETRESET,
        ENETUNREACH, ENFILE, ENOBUFS, ENODEV, ENOENT, ENOEXEC, ENOLCK, ENOLINK,
        ENOMEM, ENOMSG, ENOPROTOOPT, ENOSPC, ENOSYS, ENOTCONN, ENOTDIR, ENOTEMPTY,
        ENOTRECOVERABLE, ENOTSOCK, ENOTSUP, ENOTTY, ENXIO, EOVERFLOW, EOWNERDEAD, EPERM,
        EPIPE, EPROTO, EPROTONOSUPPORT, EPROTOTYPE, ERANGE, EROFS, ESPIPE, ESRCH,
        ESTALE, ETIMEDOUT, ETXTBSY, EXDEV, EPERM,
    };
    if (w < 0 || (size_t)w >= sizeof(map)) {
        return EIO;
    }
    return map[w];
}

static int wasi_fail(int w) {
    errno = __wasi_errno_to_posix(w);
    return -1;
}

// ---- Linear-memory boundary-tag coalescing allocator ----

extern unsigned char __heap_base[];

#define HEAP_ALIGN 16U
#define HEAP_HDR_SIZE 16U
#define HEAP_MIN_SPLIT 32U
#define HEAP_USED_BIT 1U

struct heap_blk {
    size_t size;
    size_t prev_size;
    struct heap_blk *prev_free;
    struct heap_blk *next_free;
};

static unsigned char *g_heap_start;
static unsigned char *g_heap_end;
static struct heap_blk *g_free_head;

static size_t blk_size(const struct heap_blk *b) { return b->size & ~(size_t)15; }
static int blk_used(const struct heap_blk *b) { return (int)(b->size & HEAP_USED_BIT); }

static struct heap_blk *blk_next(struct heap_blk *b) {
    unsigned char *p = (unsigned char *)b + blk_size(b);
    return p < g_heap_end ? (struct heap_blk *)p : 0;
}

static struct heap_blk *blk_prev(struct heap_blk *b) {
    if (b->prev_size == 0) {
        return 0;
    }
    return (struct heap_blk *)((unsigned char *)b - b->prev_size);
}

static void free_insert(struct heap_blk *b) {
    b->prev_free = 0;
    b->next_free = g_free_head;
    if (g_free_head) {
        g_free_head->prev_free = b;
    }
    g_free_head = b;
}

static void free_remove(struct heap_blk *b) {
    if (b->prev_free) {
        b->prev_free->next_free = b->next_free;
    } else {
        g_free_head = b->next_free;
    }
    if (b->next_free) {
        b->next_free->prev_free = b->prev_free;
    }
    b->prev_free = 0;
    b->next_free = 0;
}

static struct heap_blk *coalesce(struct heap_blk *b) {
    struct heap_blk *nx = blk_next(b);
    if (nx && !blk_used(nx)) {
        free_remove(nx);
        b->size = blk_size(b) + blk_size(nx);
        struct heap_blk *nn = blk_next(b);
        if (nn) {
            nn->prev_size = blk_size(b);
        }
    }
    struct heap_blk *pr = blk_prev(b);
    if (pr && !blk_used(pr)) {
        free_remove(pr);
        pr->size = blk_size(pr) + blk_size(b);
        b = pr;
        struct heap_blk *nn = blk_next(b);
        if (nn) {
            nn->prev_size = blk_size(b);
        }
    }
    return b;
}

static int heap_init_if_needed(void) {
    if (g_heap_start) {
        return 1;
    }
    size_t base = ((size_t)__heap_base + HEAP_ALIGN - 1U) & ~(size_t)(HEAP_ALIGN - 1U);
    size_t limit = __builtin_wasm_memory_size(0) * 65536U;
    if (limit <= base + HEAP_MIN_SPLIT) {
        size_t prev = __builtin_wasm_memory_grow(0, 1);
        if (prev == (size_t)-1) {
            return 0;
        }
        limit = (prev + 1U) * 65536U;
    }
    g_heap_start = (unsigned char *)base;
    g_heap_end = (unsigned char *)limit;
    struct heap_blk *first = (struct heap_blk *)g_heap_start;
    first->size = (size_t)(g_heap_end - g_heap_start);
    first->prev_size = 0;
    free_insert(first);
    return 1;
}

static struct heap_blk *heap_grow(size_t need) {
    size_t pages = (need + 65535U) / 65536U;
    if (pages < 1U) {
        pages = 1U;
    }
    size_t prev = __builtin_wasm_memory_grow(0, pages);
    if (prev == (size_t)-1) {
        return 0;
    }
    unsigned char *old_end = g_heap_end;
    unsigned char *new_start = (unsigned char *)(prev * 65536U);
    unsigned char *new_end = (unsigned char *)((prev + pages) * 65536U);
    size_t prev_sz = 0;
    if (new_start == old_end) {
        struct heap_blk *cur = (struct heap_blk *)g_heap_start;
        while (cur) {
            struct heap_blk *nx = blk_next(cur);
            if (!nx) {
                prev_sz = blk_size(cur);
                break;
            }
            cur = nx;
        }
    }
    g_heap_end = new_end;
    struct heap_blk *b = (struct heap_blk *)new_start;
    b->size = (size_t)(new_end - new_start);
    b->prev_size = (new_start == old_end) ? prev_sz : 0;
    b = coalesce(b);
    free_insert(b);
    return b;
}

void *malloc(size_t size) {
    if (!heap_init_if_needed()) {
        errno = ENOMEM;
        return 0;
    }
    if (size == 0) {
        size = 1;
    }
    if (size > (size_t)0x7FFF0000U) {
        errno = ENOMEM;
        return 0;
    }
    size_t need = (size + HEAP_HDR_SIZE + HEAP_ALIGN - 1U) & ~(size_t)(HEAP_ALIGN - 1U);
    if (need < HEAP_MIN_SPLIT) {
        need = HEAP_MIN_SPLIT;
    }
    struct heap_blk *b = g_free_head;
    while (b && blk_size(b) < need) {
        b = b->next_free;
    }
    if (!b) {
        b = heap_grow(need);
        if (!b || blk_size(b) < need) {
            errno = ENOMEM;
            return 0;
        }
    }
    free_remove(b);
    size_t bsz = blk_size(b);
    if (bsz >= need + HEAP_MIN_SPLIT) {
        struct heap_blk *rem = (struct heap_blk *)((unsigned char *)b + need);
        rem->size = bsz - need;
        rem->prev_size = need;
        struct heap_blk *nx = blk_next(rem);
        if (nx) {
            nx->prev_size = rem->size;
        }
        free_insert(rem);
        b->size = need | HEAP_USED_BIT;
    } else {
        b->size = bsz | HEAP_USED_BIT;
    }
    return (unsigned char *)b + HEAP_HDR_SIZE;
}

void free(void *ptr) {
    if (!ptr) {
        return;
    }
    struct heap_blk *b = (struct heap_blk *)((unsigned char *)ptr - HEAP_HDR_SIZE);
    if (!blk_used(b)) {
        return;
    }
    b->size = blk_size(b);
    b = coalesce(b);
    free_insert(b);
}

void *calloc(size_t nmemb, size_t size) {
    if (nmemb != 0 && size > (size_t)-1 / nmemb) {
        errno = ENOMEM;
        return 0;
    }
    size_t total = nmemb * size;
    void *p = malloc(total);
    if (p) {
        memset(p, 0, total);
    }
    return p;
}

void *realloc(void *ptr, size_t size) {
    if (!ptr) {
        return malloc(size);
    }
    if (size == 0) {
        free(ptr);
        return 0;
    }
    if (size > (size_t)0x7FFF0000U) {
        errno = ENOMEM;
        return 0;
    }
    struct heap_blk *b = (struct heap_blk *)((unsigned char *)ptr - HEAP_HDR_SIZE);
    size_t cur_sz = blk_size(b);
    size_t cur_payload = cur_sz - HEAP_HDR_SIZE;
    size_t need = (size + HEAP_HDR_SIZE + HEAP_ALIGN - 1U) & ~(size_t)(HEAP_ALIGN - 1U);
    if (need < HEAP_MIN_SPLIT) {
        need = HEAP_MIN_SPLIT;
    }
    if (need <= cur_sz) {
        if (cur_sz >= need + HEAP_MIN_SPLIT) {
            struct heap_blk *rem = (struct heap_blk *)((unsigned char *)b + need);
            rem->size = cur_sz - need;
            rem->prev_size = need;
            struct heap_blk *nx = blk_next(rem);
            if (nx) {
                nx->prev_size = rem->size;
            }
            b->size = need | HEAP_USED_BIT;
            rem = coalesce(rem);
            free_insert(rem);
        }
        return ptr;
    }
    struct heap_blk *nx = blk_next(b);
    if (nx && !blk_used(nx) && cur_sz + blk_size(nx) >= need) {
        free_remove(nx);
        size_t tot = cur_sz + blk_size(nx);
        if (tot >= need + HEAP_MIN_SPLIT) {
            struct heap_blk *rem = (struct heap_blk *)((unsigned char *)b + need);
            rem->size = tot - need;
            rem->prev_size = need;
            struct heap_blk *nn = blk_next(rem);
            if (nn) {
                nn->prev_size = rem->size;
            }
            free_insert(rem);
            b->size = need | HEAP_USED_BIT;
        } else {
            b->size = tot | HEAP_USED_BIT;
            struct heap_blk *nn = blk_next(b);
            if (nn) {
                nn->prev_size = tot;
            }
        }
        return ptr;
    }
    void *np = malloc(size);
    if (!np) {
        return 0;
    }
    memcpy(np, ptr, cur_payload);
    free(ptr);
    return np;
}

void *aligned_alloc(size_t alignment, size_t size) {
    if (alignment == 0 || (alignment & (alignment - 1U)) != 0) {
        errno = EINVAL;
        return 0;
    }
    if (alignment <= HEAP_ALIGN) {
        return malloc(size);
    }
    if (alignment > (size_t)0x40000000U || size > (size_t)0x7FFF0000U - alignment - HEAP_MIN_SPLIT) {
        errno = ENOMEM;
        return 0;
    }
    size_t req = size + alignment + HEAP_MIN_SPLIT;
    unsigned char *raw = (unsigned char *)malloc(req);
    if (!raw) {
        return 0;
    }
    struct heap_blk *orig = (struct heap_blk *)(raw - HEAP_HDR_SIZE);
    size_t orig_sz = blk_size(orig);
    size_t addr = ((size_t)(raw + HEAP_MIN_SPLIT) + alignment - 1U) & ~(alignment - 1U);
    unsigned char *aligned = (unsigned char *)addr;
    size_t prefix = (size_t)((aligned - HEAP_HDR_SIZE) - (unsigned char *)orig);
    struct heap_blk *nb = (struct heap_blk *)(aligned - HEAP_HDR_SIZE);
    nb->size = (orig_sz - prefix) | HEAP_USED_BIT;
    nb->prev_size = prefix;
    struct heap_blk *nx = blk_next(nb);
    if (nx) {
        nx->prev_size = blk_size(nb);
    }
    orig->size = prefix;
    orig = coalesce(orig);
    free_insert(orig);
    return aligned;
}

int posix_memalign(void **memptr, size_t alignment, size_t size) {
    if (alignment < sizeof(void *) || (alignment & (alignment - 1U)) != 0) {
        return EINVAL;
    }
    void *p = aligned_alloc(alignment, size);
    if (!p) {
        return ENOMEM;
    }
    *memptr = p;
    return 0;
}

void *memalign(size_t alignment, size_t size) { return aligned_alloc(alignment, size); }
void *valloc(size_t size) { return aligned_alloc(4096U, size); }

// ---- Process exit, atexit, and signals ----

extern void __wasi_stdio_flush_all(void) __attribute__((weak));

struct atexit_entry {
    void (*fn)(void *);
    void *arg;
    int is_cxa;
};

#define ATEXIT_STATIC_CAP 64
static struct atexit_entry g_atexit_static[ATEXIT_STATIC_CAP];
static struct atexit_entry *g_atexit_vec = g_atexit_static;
static size_t g_atexit_len;
static size_t g_atexit_cap = ATEXIT_STATIC_CAP;

static void (*g_quick_exit[32])(void);
static size_t g_quick_exit_len;

static int push_atexit(void (*fn)(void *), void *arg, int is_cxa) {
    if (g_atexit_len == g_atexit_cap) {
        size_t ncap = g_atexit_cap * 2U;
        struct atexit_entry *nv = (struct atexit_entry *)malloc(ncap * sizeof(*nv));
        if (!nv) {
            return -1;
        }
        memcpy(nv, g_atexit_vec, g_atexit_len * sizeof(*nv));
        if (g_atexit_vec != g_atexit_static) {
            free(g_atexit_vec);
        }
        g_atexit_vec = nv;
        g_atexit_cap = ncap;
    }
    g_atexit_vec[g_atexit_len].fn = fn;
    g_atexit_vec[g_atexit_len].arg = arg;
    g_atexit_vec[g_atexit_len].is_cxa = is_cxa;
    g_atexit_len++;
    return 0;
}

int atexit(void (*fn)(void)) {
    if (!fn) {
        return -1;
    }
    return push_atexit((void (*)(void *))fn, 0, 0);
}

int __cxa_atexit(void (*fn)(void *), void *arg, void *dso) {
    (void)dso;
    if (!fn) {
        return -1;
    }
    return push_atexit(fn, arg, 1);
}

int at_quick_exit(void (*fn)(void)) {
    if (!fn || g_quick_exit_len >= 32) {
        return -1;
    }
    g_quick_exit[g_quick_exit_len++] = fn;
    return 0;
}

_Noreturn void _Exit(int status) { __wasi_proc_exit((unsigned int)status); }
_Noreturn void _exit(int status) { __wasi_proc_exit((unsigned int)status); }

_Noreturn void exit(int status) {
    while (g_atexit_len > 0) {
        g_atexit_len--;
        struct atexit_entry e = g_atexit_vec[g_atexit_len];
        if (e.is_cxa) {
            e.fn(e.arg);
        } else {
            ((void (*)(void))e.fn)();
        }
    }
    if (__wasi_stdio_flush_all) {
        __wasi_stdio_flush_all();
    }
    __wasi_proc_exit((unsigned int)status);
}

_Noreturn void quick_exit(int status) {
    while (g_quick_exit_len > 0) {
        g_quick_exit[--g_quick_exit_len]();
    }
    __wasi_proc_exit((unsigned int)status);
}

static void (*g_sig_handlers[NSIG])(int);

void (*signal(int sig, void (*func)(int)))(int) {
    if (sig <= 0 || sig >= NSIG) {
        errno = EINVAL;
        return SIG_ERR;
    }
    void (*prev)(int) = g_sig_handlers[sig];
    g_sig_handlers[sig] = func;
    return prev;
}

int raise(int sig) {
    if (sig <= 0 || sig >= NSIG) {
        errno = EINVAL;
        return -1;
    }
    void (*h)(int) = g_sig_handlers[sig];
    if (h == SIG_IGN) {
        return 0;
    }
    if (h != SIG_DFL && h != 0) {
        g_sig_handlers[sig] = SIG_DFL;
        h(sig);
        return 0;
    }
    if (__wasi_stdio_flush_all) {
        __wasi_stdio_flush_all();
    }
    __wasi_proc_exit((unsigned int)(128 + sig));
}

int kill(int pid, int sig) {
    (void)pid;
    (void)sig;
    errno = ENOSYS;
    return -1;
}

int killpg(int pgrp, int sig) {
    (void)pgrp;
    (void)sig;
    errno = ENOSYS;
    return -1;
}

_Noreturn void abort(void) {
    void (*h)(int) = g_sig_handlers[SIGABRT];
    if (h != SIG_DFL && h != SIG_IGN && h != 0) {
        g_sig_handlers[SIGABRT] = SIG_DFL;
        h(SIGABRT);
    }
    if (__wasi_stdio_flush_all) {
        __wasi_stdio_flush_all();
    }
    __wasi_proc_exit(134U);
}

// ---- Preopen directory table & POSIX path resolution ----

struct wasi_preopen {
    int fd;
    // The name without its leading `/` and `./`, and whether it had a `/`.
    char *prefix;
    size_t prefix_len;
    int is_abs;
    unsigned long long rights_inheriting;
};

// Where a path of the program is: `rel` in the directory `fd`.
struct wasi_place {
    int fd;
    unsigned long long rights;
    const char *rel;
    char full[PATH_MAX];
};

#define MAX_PREOPENS 32
static struct wasi_preopen g_preopens[MAX_PREOPENS];
static int g_preopen_count;
static int g_preopen_inited;
// The working directory, absolute or relative to the initial one.
static char g_cwd[PATH_MAX];

static const char *skip_root(const char *path) {
    while (path[0] == '/' || (path[0] == '.' && (path[1] == '/' || path[1] == '\0'))) {
        path++;
    }
    return path;
}

static void preopen_init(void) {
    if (g_preopen_inited) {
        return;
    }
    g_preopen_inited = 1;
    for (int fd = 3; fd < 3 + MAX_PREOPENS; fd++) {
        struct __wasi_prestat ps;
        int rc = __wasi_fd_prestat_get(fd, &ps);
        if (rc != 0) {
            break;
        }
        if (ps.tag != 0) {
            continue;
        }
        char *buf = (char *)malloc(ps.pr_name_len + 1U);
        if (!buf) {
            break;
        }
        if (__wasi_fd_prestat_dir_name(fd, buf, ps.pr_name_len) != 0) {
            free(buf);
            continue;
        }
        buf[ps.pr_name_len] = '\0';
        int is_abs = buf[0] == '/';
        size_t len = strlen(skip_root(buf));
        memmove(buf, skip_root(buf), len + 1U);
        while (len > 0 && buf[len - 1U] == '/') {
            buf[--len] = '\0';
        }
        struct __wasi_fdstat fst;
        unsigned long long rights = ~0ULL;
        if (__wasi_fd_fdstat_get(fd, &fst) == 0) {
            rights = fst.fs_rights_inheriting;
        }
        g_preopens[g_preopen_count].fd = fd;
        g_preopens[g_preopen_count].prefix = buf;
        g_preopens[g_preopen_count].prefix_len = len;
        g_preopens[g_preopen_count].is_abs = is_abs;
        g_preopens[g_preopen_count].rights_inheriting = rights;
        g_preopen_count++;
    }
}

// The place of an absolute path, or of one from the initial directory: in the
// preopened directory with the longest name that is a prefix. The names of the
// kind of the path come first. The others stand in for them, as the initial
// directory is the root for a program that got no other name for it.
static int locate(const char *path, struct wasi_place *place) {
    preopen_init();
    int is_abs = path[0] == '/';
    path = skip_root(path);
    const struct wasi_preopen *best = 0;
    for (int i = 0; i < g_preopen_count; i++) {
        const struct wasi_preopen *p = &g_preopens[i];
        size_t len = p->prefix_len;
        char end = len > 0 && strncmp(path, p->prefix, len) == 0 ? path[len] : 'x';
        if (len > 0 && end != '\0' && end != '/') {
            continue;
        }
        int same = p->is_abs == is_abs;
        int best_same = best && best->is_abs == is_abs;
        if (!best || same > best_same || (same == best_same && len > best->prefix_len)) {
            best = p;
        }
    }
    if (!best) {
        errno = ENOENT;
        return -1;
    }
    path = skip_root(path + best->prefix_len);
    place->fd = best->fd;
    place->rights = best->rights_inheriting;
    place->rel = *path ? path : ".";
    return 0;
}

static int resolve_path(const char *path, struct wasi_place *place) {
    if (!path || !*path) {
        errno = ENOENT;
        return -1;
    }
    if (path[0] != '/' && g_cwd[0] != '\0') {
        size_t dir = strlen(g_cwd), len = strlen(path);
        if (dir + len + 2U > sizeof(place->full)) {
            errno = ENAMETOOLONG;
            return -1;
        }
        memcpy(place->full, g_cwd, dir);
        place->full[dir] = '/';
        memcpy(place->full + dir + 1U, path, len + 1U);
        path = place->full;
    }
    return locate(path, place);
}

// ---- POSIX low-level I/O, stat, and dirent ----

#define WASI_RIGHT_FD_DATASYNC        (1ULL << 0)
#define WASI_RIGHT_FD_READ            (1ULL << 1)
#define WASI_RIGHT_FD_SEEK            (1ULL << 2)
#define WASI_RIGHT_FD_FDSTAT_SET_FL   (1ULL << 3)
#define WASI_RIGHT_FD_SYNC            (1ULL << 4)
#define WASI_RIGHT_FD_TELL            (1ULL << 5)
#define WASI_RIGHT_FD_WRITE           (1ULL << 6)
#define WASI_RIGHT_FD_ADVISE          (1ULL << 7)
#define WASI_RIGHT_FD_ALLOCATE        (1ULL << 8)
#define WASI_RIGHT_FD_READDIR         (1ULL << 14)
#define WASI_RIGHT_FD_FILESTAT_GET    (1ULL << 21)
#define WASI_RIGHT_FD_FILESTAT_SET_SZ (1ULL << 22)
#define WASI_RIGHT_FD_FILESTAT_SET_TM (1ULL << 23)
#define WASI_RIGHT_POLL_FD_READWRITE  (1ULL << 27)

int open(const char *path, int flags, ...) {
    struct wasi_place at;
    if (resolve_path(path, &at) != 0) {
        return -1;
    }
    unsigned int dirflags = (flags & O_NOFOLLOW) ? 0U : 1U;
    unsigned int oflags = 0;
    if (flags & O_CREAT) oflags |= 1U;
    if (flags & O_DIRECTORY) oflags |= 2U;
    if (flags & O_EXCL) oflags |= 4U;
    if (flags & O_TRUNC) oflags |= 8U;

    unsigned int fdflags = 0;
    if (flags & O_APPEND) fdflags |= 1U;
    if (flags & O_DSYNC) fdflags |= 2U;
    if (flags & O_NONBLOCK) fdflags |= 4U;
    if (flags & O_RSYNC) fdflags |= 8U;
    if (flags & O_SYNC) fdflags |= 16U;

    int acc = flags & O_ACCMODE;
    unsigned long long rights = WASI_RIGHT_FD_SEEK | WASI_RIGHT_FD_TELL |
                                WASI_RIGHT_FD_FILESTAT_GET | WASI_RIGHT_FD_FDSTAT_SET_FL |
                                WASI_RIGHT_FD_ADVISE | WASI_RIGHT_POLL_FD_READWRITE;
    if (acc == O_RDONLY || acc == O_RDWR) {
        rights |= WASI_RIGHT_FD_READ | WASI_RIGHT_FD_READDIR;
    }
    if (acc == O_WRONLY || acc == O_RDWR) {
        rights |= WASI_RIGHT_FD_WRITE | WASI_RIGHT_FD_DATASYNC | WASI_RIGHT_FD_SYNC |
                  WASI_RIGHT_FD_ALLOCATE | WASI_RIGHT_FD_FILESTAT_SET_SZ |
                  WASI_RIGHT_FD_FILESTAT_SET_TM;
    }
    rights &= at.rights;

    int fd = -1;
    int rc = __wasi_path_open(at.fd, dirflags, at.rel, strlen(at.rel), oflags, rights, at.rights,
                              fdflags, &fd);
    if (rc != 0) {
        return wasi_fail(rc);
    }
    return fd;
}

int creat(const char *path, mode_t mode) {
    (void)mode;
    return open(path, O_WRONLY | O_CREAT | O_TRUNC, mode);
}

int close(int fd) {
    int rc = __wasi_fd_close(fd);
    return rc == 0 ? 0 : wasi_fail(rc);
}

ssize_t read(int fd, void *buf, size_t count) {
    struct __wasi_iovec iov = {__WASI_P(buf), (uint32_t)count};
    size_t nread = 0;
    int rc = __wasi_fd_read(fd, &iov, 1, &nread);
    if (rc != 0) {
        return (ssize_t)wasi_fail(rc);
    }
    return (ssize_t)nread;
}

ssize_t write(int fd, const void *buf, size_t count) {
    struct __wasi_ciovec iov = {__WASI_P(buf), (uint32_t)count};
    size_t nwritten = 0;
    int rc = __wasi_fd_write(fd, &iov, 1, &nwritten);
    if (rc != 0) {
        return (ssize_t)wasi_fail(rc);
    }
    return (ssize_t)nwritten;
}

ssize_t pread(int fd, void *buf, size_t count, off_t offset) {
    if (offset < 0) {
        errno = EINVAL;
        return -1;
    }
    struct __wasi_iovec iov = {__WASI_P(buf), (uint32_t)count};
    size_t nread = 0;
    int rc = __wasi_fd_pread(fd, &iov, 1, (unsigned long long)offset, &nread);
    if (rc != 0) {
        return (ssize_t)wasi_fail(rc);
    }
    return (ssize_t)nread;
}

ssize_t pwrite(int fd, const void *buf, size_t count, off_t offset) {
    if (offset < 0) {
        errno = EINVAL;
        return -1;
    }
    struct __wasi_ciovec iov = {__WASI_P(buf), (uint32_t)count};
    size_t nwritten = 0;
    int rc = __wasi_fd_pwrite(fd, &iov, 1, (unsigned long long)offset, &nwritten);
    if (rc != 0) {
        return (ssize_t)wasi_fail(rc);
    }
    return (ssize_t)nwritten;
}

ssize_t readv(int fd, const struct iovec *iov, int iovcnt) {
    if (iovcnt < 0) {
        errno = EINVAL;
        return -1;
    }
    size_t nread = 0;
#ifdef __wasm64__
    struct __wasi_iovec *w = (struct __wasi_iovec *)malloc((size_t)(iovcnt ? iovcnt : 1) * sizeof(*w));
    if (!w) {
        errno = ENOMEM;
        return -1;
    }
    for (int i = 0; i < iovcnt; i++) {
        w[i].buf = __WASI_P(iov[i].iov_base);
        w[i].buf_len = (uint32_t)iov[i].iov_len;
    }
    int rc = __wasi_fd_read(fd, w, (size_t)iovcnt, &nread);
    free(w);
#else
    int rc = __wasi_fd_read(fd, (const struct __wasi_iovec *)iov, (size_t)iovcnt, &nread);
#endif
    if (rc != 0) {
        return (ssize_t)wasi_fail(rc);
    }
    return (ssize_t)nread;
}

ssize_t writev(int fd, const struct iovec *iov, int iovcnt) {
    if (iovcnt < 0) {
        errno = EINVAL;
        return -1;
    }
    size_t nwritten = 0;
#ifdef __wasm64__
    struct __wasi_ciovec *w = (struct __wasi_ciovec *)malloc((size_t)(iovcnt ? iovcnt : 1) * sizeof(*w));
    if (!w) {
        errno = ENOMEM;
        return -1;
    }
    for (int i = 0; i < iovcnt; i++) {
        w[i].buf = __WASI_P(iov[i].iov_base);
        w[i].buf_len = (uint32_t)iov[i].iov_len;
    }
    int rc = __wasi_fd_write(fd, w, (size_t)iovcnt, &nwritten);
    free(w);
#else
    int rc = __wasi_fd_write(fd, (const struct __wasi_ciovec *)iov, (size_t)iovcnt, &nwritten);
#endif
    if (rc != 0) {
        return (ssize_t)wasi_fail(rc);
    }
    return (ssize_t)nwritten;
}

off_t lseek(int fd, off_t offset, int whence) {
    unsigned long long pos = 0;
    int rc = __wasi_fd_seek(fd, (long long)offset, whence, &pos);
    if (rc != 0) {
        errno = __wasi_errno_to_posix(rc);
        return (off_t)-1;
    }
    return (off_t)pos;
}

int fsync(int fd) {
    int rc = __wasi_fd_sync(fd);
    return rc == 0 ? 0 : wasi_fail(rc);
}

int fdatasync(int fd) {
    int rc = __wasi_fd_datasync(fd);
    return rc == 0 ? 0 : wasi_fail(rc);
}

int ftruncate(int fd, off_t length) {
    if (length < 0) {
        errno = EINVAL;
        return -1;
    }
    int rc = __wasi_fd_filestat_set_size(fd, (unsigned long long)length);
    return rc == 0 ? 0 : wasi_fail(rc);
}

int truncate(const char *path, off_t length) {
    int fd = open(path, O_WRONLY);
    if (fd < 0) {
        return -1;
    }
    int rc = ftruncate(fd, length);
    close(fd);
    return rc;
}

int isatty(int fd) {
    struct __wasi_fdstat st;
    int rc = __wasi_fd_fdstat_get(fd, &st);
    if (rc != 0) {
        errno = __wasi_errno_to_posix(rc);
        return 0;
    }
    if (st.fs_filetype == 2 && (st.fs_rights_base & (WASI_RIGHT_FD_SEEK | WASI_RIGHT_FD_TELL)) == 0) {
        return 1;
    }
    errno = ENOTTY;
    return 0;
}

static void filestat_to_stat(const struct __wasi_filestat *ws, struct stat *st) {
    memset(st, 0, sizeof(*st));
    st->st_dev = (dev_t)ws->dev;
    st->st_ino = (ino_t)ws->ino;
    st->st_nlink = (nlink_t)ws->nlink;
    st->st_size = (off_t)ws->size;
    st->st_blksize = 4096;
    st->st_blocks = (blkcnt_t)((ws->size + 511ULL) / 512ULL);
    switch (ws->filetype) {
        case 1: st->st_mode = S_IFBLK | 0666; break;
        case 2: st->st_mode = S_IFCHR | 0666; break;
        case 3: st->st_mode = S_IFDIR | 0777; break;
        case 4: st->st_mode = S_IFREG | 0666; break;
        case 5:
        case 6: st->st_mode = S_IFSOCK | 0666; break;
        case 7: st->st_mode = S_IFLNK | 0777; break;
        default: st->st_mode = 0; break;
    }
    st->st_atim.tv_sec = (time_t)(ws->atim / 1000000000ULL);
    st->st_atim.tv_nsec = (long)(ws->atim % 1000000000ULL);
    st->st_mtim.tv_sec = (time_t)(ws->mtim / 1000000000ULL);
    st->st_mtim.tv_nsec = (long)(ws->mtim % 1000000000ULL);
    st->st_ctim.tv_sec = (time_t)(ws->ctim / 1000000000ULL);
    st->st_ctim.tv_nsec = (long)(ws->ctim % 1000000000ULL);
}

int fstat(int fd, struct stat *buf) {
    struct __wasi_filestat ws;
    int rc = __wasi_fd_filestat_get(fd, &ws);
    if (rc != 0) {
        return wasi_fail(rc);
    }
    filestat_to_stat(&ws, buf);
    return 0;
}

static int stat_at(const struct wasi_place *at, struct stat *buf, unsigned int flags) {
    struct __wasi_filestat ws;
    int rc = __wasi_path_filestat_get(at->fd, flags, at->rel, strlen(at->rel), &ws);
    if (rc != 0) {
        return wasi_fail(rc);
    }
    filestat_to_stat(&ws, buf);
    return 0;
}

int stat(const char *path, struct stat *buf) {
    struct wasi_place at;
    return resolve_path(path, &at) != 0 ? -1 : stat_at(&at, buf, 1U);
}

int lstat(const char *path, struct stat *buf) {
    struct wasi_place at;
    return resolve_path(path, &at) != 0 ? -1 : stat_at(&at, buf, 0U);
}

int access(const char *path, int mode) {
    (void)mode;
    struct stat st;
    return stat(path, &st);
}

int unlink(const char *path) {
    struct wasi_place at;
    if (resolve_path(path, &at) != 0) {
        return -1;
    }
    int rc = __wasi_path_unlink_file(at.fd, at.rel, strlen(at.rel));
    return rc == 0 ? 0 : wasi_fail(rc);
}

int rmdir(const char *path) {
    struct wasi_place at;
    if (resolve_path(path, &at) != 0) {
        return -1;
    }
    int rc = __wasi_path_remove_directory(at.fd, at.rel, strlen(at.rel));
    return rc == 0 ? 0 : wasi_fail(rc);
}

int mkdir(const char *path, mode_t mode) {
    (void)mode;
    struct wasi_place at;
    if (resolve_path(path, &at) != 0) {
        return -1;
    }
    int rc = __wasi_path_create_directory(at.fd, at.rel, strlen(at.rel));
    return rc == 0 ? 0 : wasi_fail(rc);
}

int rename(const char *oldpath, const char *newpath) {
    struct wasi_place from, to;
    if (resolve_path(oldpath, &from) != 0 || resolve_path(newpath, &to) != 0) {
        return -1;
    }
    int rc = __wasi_path_rename(from.fd, from.rel, strlen(from.rel), to.fd, to.rel, strlen(to.rel));
    return rc == 0 ? 0 : wasi_fail(rc);
}

char *getcwd(char *buf, size_t size) {
    int is_abs = g_cwd[0] == '/';
    size_t len = strlen(g_cwd) + (is_abs ? 1U : 2U);
    if (!buf) {
        size_t alloc_sz = size > len ? size : len;
        buf = (char *)malloc(alloc_sz);
        if (!buf) {
            errno = ENOMEM;
            return 0;
        }
    } else if (size < len) {
        errno = ERANGE;
        return 0;
    }
    buf[0] = '/';
    strcpy(buf + !is_abs, g_cwd);
    return buf;
}

// Whether no preopened directory has a name from the initial one.
static int initial_is_root(void) {
    preopen_init();
    int i = 0;
    while (i < g_preopen_count && g_preopens[i].is_abs) {
        i++;
    }
    return i == g_preopen_count;
}

int chdir(const char *path) {
    if (!path || !*path) {
        errno = ENOENT;
        return -1;
    }
    // The name of the directory without `.` and `..`, which `getcwd` must not
    // return. The root and the initial directory are empty here.
    char next[PATH_MAX];
    int is_abs = path[0] == '/' || g_cwd[0] == '/' || initial_is_root();
    strcpy(next, path[0] == '/' || strcmp(g_cwd, "/") == 0 ? "" : g_cwd);
    for (path += strspn(path, "/"); *path; path += strspn(path, "/")) {
        size_t n = strcspn(path, "/"), len = strlen(next);
        char *slash = strrchr(next, '/');
        int above = !is_abs && (len == 0 || strcmp(slash ? slash + 1 : next, "..") == 0);
        if (n == 2U && path[0] == '.' && path[1] == '.' && !above) {
            *(slash ? slash : next) = '\0';
        } else if (n != 1U || path[0] != '.') {
            if (len + n + 2U > sizeof(next)) {
                errno = ENAMETOOLONG;
                return -1;
            }
            if (len > 0 || is_abs) {
                next[len++] = '/';
            }
            memcpy(next + len, path, n);
            next[len + n] = '\0';
        }
        path += n;
    }
    if (next[0] == '\0' && is_abs) {
        strcpy(next, "/");
    }
    struct wasi_place at;
    struct stat st;
    if (locate(next, &at) != 0 || stat_at(&at, &st, 1U) != 0) {
        return -1;
    }
    if (!S_ISDIR(st.st_mode)) {
        errno = ENOTDIR;
        return -1;
    }
    strcpy(g_cwd, next);
    return 0;
}

int chmod(const char *path, mode_t mode) { (void)path; (void)mode; return 0; }
int fchmod(int fd, mode_t mode) { (void)fd; (void)mode; return 0; }
mode_t umask(mode_t cmask) { static mode_t m = 022; mode_t old = m; m = cmask & 0777; return old; }
int getpid(void) { return 1; }
int getppid(void) { return 0; }
uid_t getuid(void) { return 0; }
uid_t geteuid(void) { return 0; }
gid_t getgid(void) { return 0; }
gid_t getegid(void) { return 0; }
int sched_yield(void) { int rc = __wasi_sched_yield(); return rc == 0 ? 0 : wasi_fail(rc); }

long sysconf(int name) {
    switch (name) {
        case _SC_PAGESIZE: return 65536L;
        case _SC_NPROCESSORS_ONLN:
        case _SC_NPROCESSORS_CONF: return 1L;
        case _SC_CLK_TCK: return 100L;
        case _SC_OPEN_MAX: return 1024L;
        default:
            errno = EINVAL;
            return -1L;
    }
}

// ---- Directory iteration (<dirent.h>) ----

struct wasi_dir {
    int fd;
    unsigned long long cookie;
    unsigned char *buf;
    size_t buf_cap;
    size_t buf_used;
    size_t buf_pos;
    int saw_dots;
    int synth_state;
    struct dirent ent;
};

DIR *fdopendir(int fd) {
    struct wasi_dir *d = (struct wasi_dir *)calloc(1, sizeof(*d));
    if (!d) {
        return 0;
    }
    d->buf_cap = 2048U;
    d->buf = (unsigned char *)malloc(d->buf_cap);
    if (!d->buf) {
        free(d);
        return 0;
    }
    d->fd = fd;
    return (DIR *)d;
}

DIR *opendir(const char *path) {
    int fd = open(path, O_RDONLY | O_DIRECTORY);
    if (fd < 0) {
        return 0;
    }
    DIR *d = fdopendir(fd);
    if (!d) {
        close(fd);
    }
    return d;
}

static unsigned char wasi_to_dtype(unsigned char ft) {
    switch (ft) {
        case 1: return DT_BLK;
        case 2: return DT_CHR;
        case 3: return DT_DIR;
        case 4: return DT_REG;
        case 5:
        case 6: return DT_SOCK;
        case 7: return DT_LNK;
        default: return DT_UNKNOWN;
    }
}

struct dirent *readdir(DIR *dir) {
    struct wasi_dir *d = (struct wasi_dir *)dir;
    if (!d) {
        errno = EBADF;
        return 0;
    }
    for (;;) {
        if (d->buf_pos + sizeof(struct __wasi_dirent_hdr) > d->buf_used) {
            size_t used = 0;
            int rc = __wasi_fd_readdir(d->fd, d->buf, d->buf_cap, d->cookie, &used);
            if (rc != 0) {
                errno = __wasi_errno_to_posix(rc);
                return 0;
            }
            if (used == 0) {
                if (d->synth_state == 0 && !(d->saw_dots & 1)) {
                    d->synth_state = 1;
                    d->ent.d_ino = 1;
                    d->ent.d_off = 0x40000001L;
                    d->ent.d_type = DT_DIR;
                    d->ent.d_name[0] = '.';
                    d->ent.d_name[1] = '\0';
                    d->ent.d_reclen = (unsigned short)sizeof(d->ent);
                    return &d->ent;
                }
                if (d->synth_state <= 1 && !(d->saw_dots & 2)) {
                    d->synth_state = 2;
                    d->ent.d_ino = 1;
                    d->ent.d_off = 0x40000002L;
                    d->ent.d_type = DT_DIR;
                    d->ent.d_name[0] = '.';
                    d->ent.d_name[1] = '.';
                    d->ent.d_name[2] = '\0';
                    d->ent.d_reclen = (unsigned short)sizeof(d->ent);
                    return &d->ent;
                }
                d->synth_state = 3;
                return 0;
            }
            d->buf_used = used;
            d->buf_pos = 0;
        }
        struct __wasi_dirent_hdr hdr;
        memcpy(&hdr, d->buf + d->buf_pos, sizeof(hdr));
        size_t rec_len = sizeof(hdr) + (size_t)hdr.d_namlen;
        if (d->buf_pos + rec_len > d->buf_used) {
            if (d->buf_pos == 0) {
                size_t ncap = d->buf_cap * 2U;
                unsigned char *nb = (unsigned char *)realloc(d->buf, ncap);
                if (!nb) {
                    errno = ENOMEM;
                    return 0;
                }
                d->buf = nb;
                d->buf_cap = ncap;
            }
            d->buf_pos = d->buf_used;
            continue;
        }
        const char *name = (const char *)(d->buf + d->buf_pos + sizeof(hdr));
        d->buf_pos += rec_len;
        d->cookie = hdr.d_next;
        d->ent.d_ino = (unsigned long)hdr.d_ino;
        d->ent.d_off = (long)hdr.d_next;
        d->ent.d_type = wasi_to_dtype(hdr.d_type);
        size_t copy = hdr.d_namlen < sizeof(d->ent.d_name) - 1U
                          ? (size_t)hdr.d_namlen
                          : sizeof(d->ent.d_name) - 1U;
        memcpy(d->ent.d_name, name, copy);
        d->ent.d_name[copy] = '\0';
        if (copy == 1 && d->ent.d_name[0] == '.') {
            d->saw_dots |= 1;
        } else if (copy == 2 && d->ent.d_name[0] == '.' && d->ent.d_name[1] == '.') {
            d->saw_dots |= 2;
        }
        d->ent.d_reclen = (unsigned short)sizeof(d->ent);
        return &d->ent;
    }
}

int readdir_r(DIR *restrict dir, struct dirent *restrict entry, struct dirent **restrict result) {
    int saved = errno;
    errno = 0;
    struct dirent *e = readdir(dir);
    if (!e) {
        int err = errno;
        errno = saved;
        *result = 0;
        return err;
    }
    *entry = *e;
    *result = entry;
    errno = saved;
    return 0;
}

int closedir(DIR *dir) {
    struct wasi_dir *d = (struct wasi_dir *)dir;
    if (!d) {
        errno = EBADF;
        return -1;
    }
    int rc = close(d->fd);
    free(d->buf);
    free(d);
    return rc;
}

void rewinddir(DIR *dir) {
    struct wasi_dir *d = (struct wasi_dir *)dir;
    if (d) {
        d->cookie = 0;
        d->buf_used = 0;
        d->buf_pos = 0;
        d->saw_dots = 0;
        d->synth_state = 0;
    }
}

int dirfd(DIR *dir) {
    struct wasi_dir *d = (struct wasi_dir *)dir;
    return d ? d->fd : -1;
}

long telldir(DIR *dir) {
    struct wasi_dir *d = (struct wasi_dir *)dir;
    if (!d) {
        return -1L;
    }
    if (d->synth_state > 0) {
        return 0x40000000L + (long)d->synth_state;
    }
    return (long)d->cookie;
}

void seekdir(DIR *dir, long loc) {
    struct wasi_dir *d = (struct wasi_dir *)dir;
    if (d) {
        if (loc >= 0x40000000L) {
            d->synth_state = (int)(loc - 0x40000000L);
        } else {
            d->cookie = (unsigned long long)loc;
            d->synth_state = 0;
            if (loc == 0) {
                d->saw_dots = 0;
            }
        }
        d->buf_used = 0;
        d->buf_pos = 0;
    }
}

// ---- <libgen.h> ----

char *basename(char *path) {
    static char dot[] = ".";
    static char slash[] = "/";
    if (!path || !*path) {
        return dot;
    }
    size_t end = strlen(path);
    while (end > 1U && path[end - 1U] == '/') {
        path[--end] = '\0';
    }
    if (end == 1U && path[0] == '/') {
        return slash;
    }
    char *p = strrchr(path, '/');
    return p ? p + 1 : path;
}

char *dirname(char *path) {
    static char dot[] = ".";
    static char slash[] = "/";
    if (!path || !*path) {
        return dot;
    }
    size_t end = strlen(path);
    while (end > 1U && path[end - 1U] == '/') {
        end--;
    }
    while (end > 0U && path[end - 1U] != '/') {
        end--;
    }
    if (end == 0U) {
        return dot;
    }
    while (end > 1U && path[end - 1U] == '/') {
        end--;
    }
    if (end == 1U && path[0] == '/') {
        return slash;
    }
    path[end] = '\0';
    return path;
}

// ---- <string.h> & <strings.h> ----

void *memcpy(void *restrict dst, const void *restrict src, size_t n) {
    unsigned char *d = (unsigned char *)dst;
    const unsigned char *s = (const unsigned char *)src;
    while (n >= 8U) {
        unsigned long long v;
        __builtin_memcpy(&v, s, 8);
        __builtin_memcpy(d, &v, 8);
        d += 8;
        s += 8;
        n -= 8;
    }
    while (n--) {
        *d++ = *s++;
    }
    return dst;
}

void *memmove(void *dst, const void *src, size_t n) {
    unsigned char *d = (unsigned char *)dst;
    const unsigned char *s = (const unsigned char *)src;
    if (d == s || n == 0) {
        return dst;
    }
    if (d < s) {
        for (size_t i = 0; i < n; i++) {
            d[i] = s[i];
        }
    } else {
        for (size_t i = n; i > 0; i--) {
            d[i - 1U] = s[i - 1U];
        }
    }
    return dst;
}

void *memset(void *dst, int c, size_t n) {
    unsigned char *d = (unsigned char *)dst;
    unsigned char b = (unsigned char)c;
    while (n--) {
        *d++ = b;
    }
    return dst;
}

int memcmp(const void *s1, const void *s2, size_t n) {
    const unsigned char *a = (const unsigned char *)s1;
    const unsigned char *b = (const unsigned char *)s2;
    for (size_t i = 0; i < n; i++) {
        if (a[i] != b[i]) {
            return (int)a[i] - (int)b[i];
        }
    }
    return 0;
}

void *memchr(const void *s, int c, size_t n) {
    const unsigned char *p = (const unsigned char *)s;
    unsigned char want = (unsigned char)c;
    for (size_t i = 0; i < n; i++) {
        if (p[i] == want) {
            return (void *)(p + i);
        }
    }
    return 0;
}

size_t strlen(const char *s) {
    const char *p = s;
    while (*p) {
        p++;
    }
    return (size_t)(p - s);
}

size_t strnlen(const char *s, size_t maxlen) {
    size_t n = 0;
    while (n < maxlen && s[n]) {
        n++;
    }
    return n;
}

char *strcpy(char *restrict dst, const char *restrict src) {
    char *d = dst;
    while ((*d++ = *src++) != '\0') {}
    return dst;
}

char *strncpy(char *restrict dst, const char *restrict src, size_t n) {
    size_t i = 0;
    while (i < n && src[i]) {
        dst[i] = src[i];
        i++;
    }
    while (i < n) {
        dst[i++] = '\0';
    }
    return dst;
}

char *stpcpy(char *restrict dst, const char *restrict src) {
    while ((*dst = *src) != '\0') {
        dst++;
        src++;
    }
    return dst;
}

char *stpncpy(char *restrict dst, const char *restrict src, size_t n) {
    size_t i = 0;
    while (i < n && src[i]) {
        dst[i] = src[i];
        i++;
    }
    char *ret = dst + i;
    while (i < n) {
        dst[i++] = '\0';
    }
    return ret;
}

char *strcat(char *restrict dst, const char *restrict src) {
    char *d = dst + strlen(dst);
    while ((*d++ = *src++) != '\0') {}
    return dst;
}

char *strncat(char *restrict dst, const char *restrict src, size_t n) {
    char *d = dst + strlen(dst);
    size_t i = 0;
    while (i < n && src[i]) {
        d[i] = src[i];
        i++;
    }
    d[i] = '\0';
    return dst;
}

int strcmp(const char *s1, const char *s2) {
    const unsigned char *a = (const unsigned char *)s1;
    const unsigned char *b = (const unsigned char *)s2;
    while (*a && *a == *b) {
        a++;
        b++;
    }
    return (int)*a - (int)*b;
}

int strncmp(const char *s1, const char *s2, size_t n) {
    const unsigned char *a = (const unsigned char *)s1;
    const unsigned char *b = (const unsigned char *)s2;
    for (size_t i = 0; i < n; i++) {
        if (a[i] != b[i] || a[i] == 0) {
            return (int)a[i] - (int)b[i];
        }
    }
    return 0;
}

int strcoll(const char *s1, const char *s2) { return strcmp(s1, s2); }

size_t strxfrm(char *restrict dst, const char *restrict src, size_t n) {
    size_t len = strlen(src);
    if (n > 0) {
        size_t copy = len < n ? len : n - 1U;
        memcpy(dst, src, copy);
        dst[copy] = '\0';
    }
    return len;
}

char *strchr(const char *s, int c) {
    char want = (char)c;
    for (;; s++) {
        if (*s == want) {
            return (char *)s;
        }
        if (!*s) {
            return 0;
        }
    }
}

char *strrchr(const char *s, int c) {
    char want = (char)c;
    const char *last = 0;
    for (;; s++) {
        if (*s == want) {
            last = s;
        }
        if (!*s) {
            return (char *)last;
        }
    }
}

size_t strspn(const char *s, const char *accept) {
    size_t n = 0;
    while (s[n] && strchr(accept, (unsigned char)s[n])) {
        n++;
    }
    return n;
}

size_t strcspn(const char *s, const char *reject) {
    size_t n = 0;
    while (s[n] && !strchr(reject, (unsigned char)s[n])) {
        n++;
    }
    return n;
}

char *strpbrk(const char *s, const char *accept) {
    s += strcspn(s, accept);
    return *s ? (char *)s : 0;
}

char *strstr(const char *haystack, const char *needle) {
    if (!*needle) {
        return (char *)haystack;
    }
    size_t nlen = strlen(needle);
    for (; *haystack; haystack++) {
        if (*haystack == *needle && strncmp(haystack, needle, nlen) == 0) {
            return (char *)haystack;
        }
    }
    return 0;
}

char *strcasestr(const char *haystack, const char *needle) {
    if (!*needle) {
        return (char *)haystack;
    }
    size_t nlen = strlen(needle);
    for (; *haystack; haystack++) {
        if (strncasecmp(haystack, needle, nlen) == 0) {
            return (char *)haystack;
        }
    }
    return 0;
}

char *strtok_r(char *restrict s, const char *restrict delim, char **restrict saveptr) {
    if (!s) {
        s = *saveptr;
        if (!s) {
            return 0;
        }
    }
    s += strspn(s, delim);
    if (!*s) {
        *saveptr = 0;
        return 0;
    }
    char *end = s + strcspn(s, delim);
    if (*end) {
        *end++ = '\0';
        *saveptr = end;
    } else {
        *saveptr = 0;
    }
    return s;
}

char *strtok(char *restrict s, const char *restrict delim) {
    static char *saved;
    return strtok_r(s, delim, &saved);
}

char *strdup(const char *s) {
    size_t len = strlen(s) + 1U;
    char *p = (char *)malloc(len);
    if (p) {
        memcpy(p, s, len);
    }
    return p;
}

char *strerror(int errnum) {
    switch (errnum) {
        case 0: return "Success";
        case EPERM: return "Operation not permitted";
        case ENOENT: return "No such file or directory";
        case ESRCH: return "No such process";
        case EINTR: return "Interrupted system call";
        case EIO: return "Input/output error";
        case ENXIO: return "No such device or address";
        case E2BIG: return "Argument list too long";
        case ENOEXEC: return "Exec format error";
        case EBADF: return "Bad file descriptor";
        case ECHILD: return "No child processes";
        case EAGAIN: return "Resource temporarily unavailable";
        case ENOMEM: return "Cannot allocate memory";
        case EACCES: return "Permission denied";
        case EFAULT: return "Bad address";
        case EBUSY: return "Device or resource busy";
        case EEXIST: return "File exists";
        case EXDEV: return "Invalid cross-device link";
        case ENODEV: return "No such device";
        case ENOTDIR: return "Not a directory";
        case EISDIR: return "Is a directory";
        case EINVAL: return "Invalid argument";
        case ENFILE: return "Too many open files in system";
        case EMFILE: return "Too many open files";
        case ENOTTY: return "Inappropriate ioctl for device";
        case EFBIG: return "File too large";
        case ENOSPC: return "No space left on device";
        case ESPIPE: return "Illegal seek";
        case EROFS: return "Read-only file system";
        case EMLINK: return "Too many links";
        case EPIPE: return "Broken pipe";
        case EDOM: return "Numerical argument out of domain";
        case ERANGE: return "Numerical result out of range";
        case ENAMETOOLONG: return "File name too long";
        case ENOSYS: return "Function not implemented";
        case ENOTEMPTY: return "Directory not empty";
        case ELOOP: return "Too many levels of symbolic links";
        case EILSEQ: return "Invalid or incomplete multibyte or wide character";
        case EOVERFLOW: return "Value too large for defined data type";
        case ENOTSUP: return "Operation not supported";
        default: return "Unknown error";
    }
}

int strerror_r(int errnum, char *buf, size_t buflen) {
    const char *msg = strerror(errnum);
    size_t len = strlen(msg);
    if (buflen == 0) {
        return ERANGE;
    }
    if (len >= buflen) {
        memcpy(buf, msg, buflen - 1U);
        buf[buflen - 1U] = '\0';
        return ERANGE;
    }
    memcpy(buf, msg, len + 1U);
    return 0;
}

int strcasecmp(const char *s1, const char *s2) {
    const unsigned char *a = (const unsigned char *)s1;
    const unsigned char *b = (const unsigned char *)s2;
    while (*a && tolower(*a) == tolower(*b)) {
        a++;
        b++;
    }
    return tolower(*a) - tolower(*b);
}

int strncasecmp(const char *s1, const char *s2, size_t n) {
    const unsigned char *a = (const unsigned char *)s1;
    const unsigned char *b = (const unsigned char *)s2;
    for (size_t i = 0; i < n; i++) {
        int ca = tolower(a[i]);
        int cb = tolower(b[i]);
        if (ca != cb || ca == 0) {
            return ca - cb;
        }
    }
    return 0;
}

int bcmp(const void *s1, const void *s2, size_t n) { return memcmp(s1, s2, n); }
void bcopy(const void *src, void *dst, size_t n) { memmove(dst, src, n); }
void bzero(void *s, size_t n) { memset(s, 0, n); }
char *index(const char *s, int c) { return strchr(s, c); }
char *rindex(const char *s, int c) { return strrchr(s, c); }
int ffs(int i) { return __builtin_ffs(i); }
int ffsl(long i) { return __builtin_ffsl(i); }
int ffsll(long long i) { return __builtin_ffsll(i); }

// ---- <ctype.h> (C locale; isblank lives in ctype_ext.c) ----

int isdigit(int c) { return c >= '0' && c <= '9'; }
int isupper(int c) { return c >= 'A' && c <= 'Z'; }
int islower(int c) { return c >= 'a' && c <= 'z'; }
int isalpha(int c) { return isupper(c) || islower(c); }
int isalnum(int c) { return isalpha(c) || isdigit(c); }
int isxdigit(int c) { return isdigit(c) || (c >= 'a' && c <= 'f') || (c >= 'A' && c <= 'F'); }
int isspace(int c) { return c == ' ' || (c >= '\t' && c <= '\r'); }
int iscntrl(int c) { return (c >= 0 && c < 0x20) || c == 0x7f; }
int isprint(int c) { return c >= 0x20 && c <= 0x7e; }
int isgraph(int c) { return c > 0x20 && c <= 0x7e; }
int ispunct(int c) { return isgraph(c) && !isalnum(c); }
#undef isascii
#undef toascii
int isascii(int c) { return (c & ~0x7f) == 0; }
int tolower(int c) { return isupper(c) ? c + ('a' - 'A') : c; }
int toupper(int c) { return islower(c) ? c - ('a' - 'A') : c; }
int toascii(int c) { return c & 0x7f; }

// ---- <stdlib.h> & <inttypes.h> integer conversions, sort, rand, env ----

static unsigned long long strtoull_core(const char *s, char **endp, int base, int is_signed,
                                        unsigned long long max_pos, unsigned long long max_neg) {
    const char *p = s;
    while (isspace((unsigned char)*p)) {
        p++;
    }
    int neg = 0;
    if (*p == '-') {
        neg = 1;
        p++;
    } else if (*p == '+') {
        p++;
    }
    if (base != 0 && (base < 2 || base > 36)) {
        errno = EINVAL;
        if (endp) *endp = (char *)s;
        return 0;
    }
    if (base == 0) {
        if (*p == '0') {
            if ((p[1] == 'x' || p[1] == 'X') && isxdigit((unsigned char)p[2])) {
                base = 16;
                p += 2;
            } else {
                base = 8;
            }
        } else {
            base = 10;
        }
    } else if (base == 16 && *p == '0' && (p[1] == 'x' || p[1] == 'X') &&
               isxdigit((unsigned char)p[2])) {
        p += 2;
    }
    const char *digits_start = p;
    unsigned long long limit = is_signed ? (neg ? max_neg : max_pos) : max_pos;
    unsigned long long cutoff = limit / (unsigned long long)base;
    unsigned long long cutlim = limit % (unsigned long long)base;
    unsigned long long acc = 0;
    int overflow = 0;
    while (*p) {
        int d;
        unsigned char c = (unsigned char)*p;
        if (c >= '0' && c <= '9') d = c - '0';
        else if (c >= 'a' && c <= 'z') d = c - 'a' + 10;
        else if (c >= 'A' && c <= 'Z') d = c - 'A' + 10;
        else break;
        if (d >= base) break;
        if (overflow || acc > cutoff || (acc == cutoff && (unsigned long long)d > cutlim)) {
            overflow = 1;
        } else {
            acc = acc * (unsigned long long)base + (unsigned long long)d;
        }
        p++;
    }
    if (p == digits_start) {
        if (endp) *endp = (char *)s;
        return 0;
    }
    if (endp) *endp = (char *)p;
    if (overflow) {
        errno = ERANGE;
        return is_signed ? (neg ? max_neg : max_pos) : max_pos;
    }
    return neg ? (0ULL - acc) : acc;
}

long strtol(const char *s, char **endp, int base) {
    return (long)strtoull_core(s, endp, base, 1, (unsigned long long)LONG_MAX,
                               (unsigned long long)LONG_MAX + 1ULL);
}

unsigned long strtoul(const char *s, char **endp, int base) {
    return (unsigned long)strtoull_core(s, endp, base, 0, (unsigned long long)ULONG_MAX, 0);
}

long long strtoll(const char *s, char **endp, int base) {
    return (long long)strtoull_core(s, endp, base, 1, (unsigned long long)LLONG_MAX,
                                    (unsigned long long)LLONG_MAX + 1ULL);
}

unsigned long long strtoull(const char *s, char **endp, int base) {
    return strtoull_core(s, endp, base, 0, ULLONG_MAX, 0);
}

int atoi(const char *s) { return (int)strtol(s, 0, 10); }
long atol(const char *s) { return strtol(s, 0, 10); }
long long atoll(const char *s) { return strtoll(s, 0, 10); }

int abs(int x) { return x < 0 ? -x : x; }

static void swap_bytes(unsigned char *a, unsigned char *b, size_t size) {
    if (a == b) {
        return;
    }
    for (size_t i = 0; i < size; i++) {
        unsigned char t = a[i];
        a[i] = b[i];
        b[i] = t;
    }
}

static void sift_down(unsigned char *base, size_t root, size_t end, size_t size,
                      int (*cmp)(const void *, const void *)) {
    while (root * 2U + 1U < end) {
        size_t child = root * 2U + 1U;
        if (child + 1U < end && cmp(base + child * size, base + (child + 1U) * size) < 0) {
            child++;
        }
        if (cmp(base + root * size, base + child * size) < 0) {
            swap_bytes(base + root * size, base + child * size, size);
            root = child;
        } else {
            return;
        }
    }
}

void qsort(void *base, size_t n, size_t size, int (*cmp)(const void *, const void *)) {
    if (n < 2U || size == 0) {
        return;
    }
    unsigned char *b = (unsigned char *)base;
    for (size_t i = n / 2U; i > 0U; i--) {
        sift_down(b, i - 1U, n, size, cmp);
    }
    for (size_t end = n - 1U; end > 0U; end--) {
        swap_bytes(b, b + end * size, size);
        sift_down(b, 0, end, size, cmp);
    }
}

void *bsearch(const void *key, const void *base, size_t n, size_t size,
              int (*cmp)(const void *, const void *)) {
    const unsigned char *b = (const unsigned char *)base;
    size_t lo = 0, hi = n;
    while (lo < hi) {
        size_t mid = lo + (hi - lo) / 2U;
        int c = cmp(key, b + mid * size);
        if (c == 0) {
            return (void *)(b + mid * size);
        }
        if (c < 0) {
            hi = mid;
        } else {
            lo = mid + 1U;
        }
    }
    return 0;
}

static unsigned long long g_rand_state = 1ULL;

void srand(unsigned int seed) { g_rand_state = seed ? (unsigned long long)seed : 1ULL; }

int rand(void) {
    g_rand_state = g_rand_state * 6364136223846793005ULL + 1ULL;
    return (int)((g_rand_state >> 33) & 0x7FFFFFFFULL);
}

int rand_r(unsigned int *seed) {
    *seed = *seed * 1103515245U + 12345U;
    return (int)((*seed >> 1) & 0x7FFFFFFFU);
}

long random(void) { return (long)rand(); }
void srandom(unsigned int seed) { srand(seed); }

static unsigned long long g_drand48_x = 0x1234ABCD330EULL;

void srand48(long seed) {
    g_drand48_x = (((unsigned long long)(unsigned int)seed) << 16) | 0x330EULL;
}

static unsigned long long drand48_next(void) {
    g_drand48_x = (g_drand48_x * 0x5DEECE66DULL + 0xBULL) & ((1ULL << 48) - 1ULL);
    return g_drand48_x;
}

double drand48(void) { return (double)drand48_next() * (1.0 / 281474976710656.0); }
long lrand48(void) { return (long)(drand48_next() >> 17); }
long mrand48(void) { return (long)(int)(drand48_next() >> 16); }

// ---- Environment ----

__attribute__((weak)) char **environ;
static int g_env_owned;

static int find_env_slot(const char *name, size_t nlen) {
    if (!environ) {
        return -1;
    }
    for (int i = 0; environ[i]; i++) {
        if (strncmp(environ[i], name, nlen) == 0 && environ[i][nlen] == '=') {
            return i;
        }
    }
    return -1;
}

char *getenv(const char *name) {
    if (!name || !*name || strchr(name, '=')) {
        return 0;
    }
    size_t nlen = strlen(name);
    int idx = find_env_slot(name, nlen);
    return idx >= 0 ? environ[idx] + nlen + 1U : 0;
}

int putenv(char *string) {
    if (!string) {
        errno = EINVAL;
        return -1;
    }
    char *eq = strchr(string, '=');
    if (!eq) {
        return unsetenv(string);
    }
    size_t nlen = (size_t)(eq - string);
    int idx = find_env_slot(string, nlen);
    if (idx >= 0) {
        environ[idx] = string;
        return 0;
    }
    size_t count = 0;
    if (environ) {
        while (environ[count]) count++;
    }
    char **nv = (char **)malloc((count + 2U) * sizeof(char *));
    if (!nv) {
        errno = ENOMEM;
        return -1;
    }
    if (count > 0) {
        memcpy(nv, environ, count * sizeof(char *));
    }
    nv[count] = string;
    nv[count + 1U] = 0;
    if (g_env_owned) {
        free(environ);
    }
    environ = nv;
    g_env_owned = 1;
    return 0;
}

int setenv(const char *name, const char *value, int overwrite) {
    if (!name || !*name || strchr(name, '=')) {
        errno = EINVAL;
        return -1;
    }
    size_t nlen = strlen(name);
    if (!overwrite && find_env_slot(name, nlen) >= 0) {
        return 0;
    }
    size_t vlen = strlen(value);
    char *entry = (char *)malloc(nlen + vlen + 2U);
    if (!entry) {
        errno = ENOMEM;
        return -1;
    }
    memcpy(entry, name, nlen);
    entry[nlen] = '=';
    memcpy(entry + nlen + 1U, value, vlen + 1U);
    return putenv(entry);
}

int unsetenv(const char *name) {
    if (!name || !*name || strchr(name, '=')) {
        errno = EINVAL;
        return -1;
    }
    size_t nlen = strlen(name);
    int idx = find_env_slot(name, nlen);
    while (idx >= 0) {
        for (int i = idx; environ[i]; i++) {
            environ[i] = environ[i + 1];
        }
        idx = find_env_slot(name, nlen);
    }
    return 0;
}

int system(const char *cmd) {
    if (!cmd) {
        return 0;
    }
    errno = ENOSYS;
    return -1;
}

static void fill_temp_xs(char *x, size_t n) {
    static const char alphabet[] =
        "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    unsigned char rnd[32];
    if (__wasi_random_get(rnd, n < sizeof(rnd) ? n : sizeof(rnd)) != 0) {
        for (size_t i = 0; i < n && i < sizeof(rnd); i++) {
            rnd[i] = (unsigned char)rand();
        }
    }
    for (size_t i = 0; i < n; i++) {
        x[i] = alphabet[rnd[i % sizeof(rnd)] % 62U];
    }
}

// POSIX.1-2024 mkostemp's `flags`, O_APPEND, O_CLOEXEC and O_SYNC, join the
// open's.
static int make_temp(char *templ, int suffixlen, int flags) {
    size_t len = templ ? strlen(templ) : 0;
    if (suffixlen < 0 || len < (size_t)suffixlen + 6U ||
        memcmp(templ + len - (size_t)suffixlen - 6U, "XXXXXX", 6) != 0) {
        errno = EINVAL;
        return -1;
    }
    char *xs = templ + len - (size_t)suffixlen - 6U;
    for (int attempt = 0; attempt < 256; attempt++) {
        fill_temp_xs(xs, 6);
        int fd = open(templ, O_RDWR | O_CREAT | O_EXCL | flags, 0600);
        if (fd >= 0) {
            return fd;
        }
        if (errno != EEXIST) {
            return -1;
        }
    }
    errno = EEXIST;
    return -1;
}

int mkstemps(char *templ, int suffixlen) { return make_temp(templ, suffixlen, 0); }

int mkstemp(char *templ) { return make_temp(templ, 0, 0); }

int mkostemp(char *templ, int flags) { return make_temp(templ, 0, flags); }

char *mkdtemp(char *templ) {
    size_t len = templ ? strlen(templ) : 0;
    if (len < 6U || memcmp(templ + len - 6U, "XXXXXX", 6) != 0) {
        errno = EINVAL;
        return 0;
    }
    char *xs = templ + len - 6U;
    for (int attempt = 0; attempt < 256; attempt++) {
        fill_temp_xs(xs, 6);
        if (mkdir(templ, 0700) == 0) {
            return templ;
        }
        if (errno != EEXIST) {
            return 0;
        }
    }
    errno = EEXIST;
    return 0;
}

char *mktemp(char *templ) {
    size_t len = templ ? strlen(templ) : 0;
    if (len < 6U || memcmp(templ + len - 6U, "XXXXXX", 6) != 0) {
        errno = EINVAL;
        if (templ) templ[0] = '\0';
        return templ;
    }
    fill_temp_xs(templ + len - 6U, 6);
    return templ;
}

// ---- <locale.h> ----

static struct lconv g_c_lconv = {
    ".", "", "", "", "", "", "", "", "", "",
    CHAR_MAX, CHAR_MAX, CHAR_MAX, CHAR_MAX, CHAR_MAX, CHAR_MAX,
    CHAR_MAX, CHAR_MAX, CHAR_MAX, CHAR_MAX, CHAR_MAX, CHAR_MAX,
    CHAR_MAX, CHAR_MAX,
};

char *setlocale(int category, const char *locale) {
    (void)category;
    if (!locale || locale[0] == '\0' || strcmp(locale, "C") == 0 ||
        strcmp(locale, "POSIX") == 0 || strcmp(locale, "C.UTF-8") == 0) {
        return "C";
    }
    return 0;
}

struct lconv *localeconv(void) { return &g_c_lconv; }

// ---- Multibyte & wide-character (<stdlib.h>, <wchar.h>, <wctype.h>) ----

int mbsinit(const mbstate_t *ps) {
    return !ps || ps->__state == 0;
}

wint_t btowc(int c) {
    return (c >= 0 && c <= 0x7f) ? (wint_t)c : WEOF;
}

int wctob(wint_t c) {
    return (c <= 0x7f) ? (int)c : -1;
}

size_t mbrtowc(wchar_t *restrict pwc, const char *restrict s, size_t n, mbstate_t *restrict ps) {
    static mbstate_t internal;
    if (!ps) ps = &internal;
    if (!s) {
        ps->__state = 0;
        return 0;
    }
    if (n == 0) {
        return (size_t)-2;
    }
    unsigned char b0 = (unsigned char)s[0];
    if (b0 < 0x80) {
        if (pwc) *pwc = (wchar_t)b0;
        return b0 == 0 ? 0 : 1;
    }
    unsigned int cp = 0;
    size_t need = 0;
    unsigned int min_cp = 0;
    if ((b0 & 0xE0) == 0xC0) { cp = b0 & 0x1F; need = 2; min_cp = 0x80; }
    else if ((b0 & 0xF0) == 0xE0) { cp = b0 & 0x0F; need = 3; min_cp = 0x800; }
    else if ((b0 & 0xF8) == 0xF0) { cp = b0 & 0x07; need = 4; min_cp = 0x10000; }
    else { errno = EILSEQ; return (size_t)-1; }
    if (n < need) {
        return (size_t)-2;
    }
    for (size_t i = 1; i < need; i++) {
        unsigned char bi = (unsigned char)s[i];
        if ((bi & 0xC0) != 0x80) {
            errno = EILSEQ;
            return (size_t)-1;
        }
        cp = (cp << 6) | (bi & 0x3F);
    }
    if (cp < min_cp || cp > 0x10FFFF || (cp >= 0xD800 && cp <= 0xDFFF)) {
        errno = EILSEQ;
        return (size_t)-1;
    }
    if (pwc) *pwc = (wchar_t)cp;
    return need;
}

size_t mbrlen(const char *restrict s, size_t n, mbstate_t *restrict ps) {
    static mbstate_t internal;
    return mbrtowc(0, s, n, ps ? ps : &internal);
}

size_t wcrtomb(char *restrict s, wchar_t wc, mbstate_t *restrict ps) {
    (void)ps;
    char tmp[4];
    if (!s) {
        return 1;
    }
    unsigned int cp = (unsigned int)wc;
    if (cp < 0x80) {
        s[0] = (char)cp;
        return 1;
    }
    if (cp < 0x800) {
        tmp[0] = (char)(0xC0 | (cp >> 6));
        tmp[1] = (char)(0x80 | (cp & 0x3F));
        memcpy(s, tmp, 2);
        return 2;
    }
    if (cp < 0x10000 && !(cp >= 0xD800 && cp <= 0xDFFF)) {
        tmp[0] = (char)(0xE0 | (cp >> 12));
        tmp[1] = (char)(0x80 | ((cp >> 6) & 0x3F));
        tmp[2] = (char)(0x80 | (cp & 0x3F));
        memcpy(s, tmp, 3);
        return 3;
    }
    if (cp <= 0x10FFFF && !(cp >= 0xD800 && cp <= 0xDFFF)) {
        tmp[0] = (char)(0xF0 | (cp >> 18));
        tmp[1] = (char)(0x80 | ((cp >> 12) & 0x3F));
        tmp[2] = (char)(0x80 | ((cp >> 6) & 0x3F));
        tmp[3] = (char)(0x80 | (cp & 0x3F));
        memcpy(s, tmp, 4);
        return 4;
    }
    errno = EILSEQ;
    return (size_t)-1;
}

int mbtowc(wchar_t *pwc, const char *s, size_t n) {
    if (!s) return 0;
    mbstate_t st = {0};
    size_t r = mbrtowc(pwc, s, n, &st);
    if (r == (size_t)-1 || r == (size_t)-2) return -1;
    return (int)r;
}

int mblen(const char *s, size_t n) { return mbtowc(0, s, n); }

int wctomb(char *s, wchar_t wc) {
    if (!s) return 0;
    mbstate_t st = {0};
    size_t r = wcrtomb(s, wc, &st);
    return r == (size_t)-1 ? -1 : (int)r;
}

size_t mbsrtowcs(wchar_t *restrict dst, const char **restrict src, size_t len,
                 mbstate_t *restrict ps) {
    const char *s = *src;
    size_t count = 0;
    while (!dst || count < len) {
        wchar_t wc = 0;
        size_t r = mbrtowc(&wc, s, 4, ps);
        if (r == (size_t)-1 || r == (size_t)-2) {
            errno = EILSEQ;
            *src = s;
            return (size_t)-1;
        }
        if (dst) dst[count] = wc;
        if (r == 0) {
            *src = 0;
            return count;
        }
        s += r;
        count++;
    }
    *src = s;
    return count;
}

size_t wcsrtombs(char *restrict dst, const wchar_t **restrict src, size_t len,
                 mbstate_t *restrict ps) {
    const wchar_t *ws = *src;
    size_t count = 0;
    char tmp[4];
    for (;;) {
        wchar_t wc = *ws;
        size_t r = wcrtomb(tmp, wc, ps);
        if (r == (size_t)-1) {
            *src = ws;
            return (size_t)-1;
        }
        if (wc == 0) {
            if (dst && count < len) dst[count] = '\0';
            *src = 0;
            return count;
        }
        if (dst) {
            if (count + r > len) {
                *src = ws;
                return count;
            }
            memcpy(dst + count, tmp, r);
        }
        count += r;
        ws++;
    }
}

size_t mbstowcs(wchar_t *dest, const char *src, size_t n) {
    mbstate_t st = {0};
    const char *p = src;
    return mbsrtowcs(dest, &p, n, &st);
}

size_t wcstombs(char *dest, const wchar_t *src, size_t n) {
    mbstate_t st = {0};
    const wchar_t *p = src;
    return wcsrtombs(dest, &p, n, &st);
}

size_t wcslen(const wchar_t *s) {
    const wchar_t *p = s;
    while (*p) p++;
    return (size_t)(p - s);
}

size_t wcsnlen(const wchar_t *s, size_t maxlen) {
    size_t n = 0;
    while (n < maxlen && s[n]) n++;
    return n;
}

wchar_t *wcscpy(wchar_t *restrict dst, const wchar_t *restrict src) {
    wchar_t *d = dst;
    while ((*d++ = *src++) != 0) {}
    return dst;
}

wchar_t *wcsncpy(wchar_t *restrict dst, const wchar_t *restrict src, size_t n) {
    size_t i = 0;
    while (i < n && src[i]) { dst[i] = src[i]; i++; }
    while (i < n) { dst[i++] = 0; }
    return dst;
}

wchar_t *wcscat(wchar_t *restrict dst, const wchar_t *restrict src) {
    wcscpy(dst + wcslen(dst), src);
    return dst;
}

wchar_t *wcsncat(wchar_t *restrict dst, const wchar_t *restrict src, size_t n) {
    wchar_t *d = dst + wcslen(dst);
    size_t i = 0;
    while (i < n && src[i]) { d[i] = src[i]; i++; }
    d[i] = 0;
    return dst;
}

int wcscmp(const wchar_t *s1, const wchar_t *s2) {
    while (*s1 && *s1 == *s2) { s1++; s2++; }
    return (*s1 > *s2) - (*s1 < *s2);
}

int wcsncmp(const wchar_t *s1, const wchar_t *s2, size_t n) {
    for (size_t i = 0; i < n; i++) {
        if (s1[i] != s2[i] || s1[i] == 0) {
            return (s1[i] > s2[i]) - (s1[i] < s2[i]);
        }
    }
    return 0;
}

int wcscoll(const wchar_t *s1, const wchar_t *s2) { return wcscmp(s1, s2); }

size_t wcsxfrm(wchar_t *restrict dst, const wchar_t *restrict src, size_t n) {
    size_t len = wcslen(src);
    if (n > 0) {
        size_t c = len < n ? len : n - 1U;
        wmemcpy(dst, src, c);
        dst[c] = 0;
    }
    return len;
}

wchar_t *wcschr(const wchar_t *s, wchar_t c) {
    for (;; s++) {
        if (*s == c) return (wchar_t *)s;
        if (!*s) return 0;
    }
}

wchar_t *wcsrchr(const wchar_t *s, wchar_t c) {
    const wchar_t *last = 0;
    for (;; s++) {
        if (*s == c) last = s;
        if (!*s) return (wchar_t *)last;
    }
}

size_t wcsspn(const wchar_t *s, const wchar_t *accept) {
    size_t n = 0;
    while (s[n] && wcschr(accept, s[n])) n++;
    return n;
}

size_t wcscspn(const wchar_t *s, const wchar_t *reject) {
    size_t n = 0;
    while (s[n] && !wcschr(reject, s[n])) n++;
    return n;
}

wchar_t *wcspbrk(const wchar_t *s, const wchar_t *accept) {
    s += wcscspn(s, accept);
    return *s ? (wchar_t *)s : 0;
}

wchar_t *wcsstr(const wchar_t *haystack, const wchar_t *needle) {
    if (!*needle) return (wchar_t *)haystack;
    size_t nlen = wcslen(needle);
    for (; *haystack; haystack++) {
        if (*haystack == *needle && wcsncmp(haystack, needle, nlen) == 0) {
            return (wchar_t *)haystack;
        }
    }
    return 0;
}

wchar_t *wcstok(wchar_t *restrict s, const wchar_t *restrict delim, wchar_t **restrict ptr) {
    if (!s) {
        s = *ptr;
        if (!s) return 0;
    }
    s += wcsspn(s, delim);
    if (!*s) {
        *ptr = 0;
        return 0;
    }
    wchar_t *end = s + wcscspn(s, delim);
    if (*end) {
        *end++ = 0;
        *ptr = end;
    } else {
        *ptr = 0;
    }
    return s;
}

wchar_t *wmemcpy(wchar_t *restrict d, const wchar_t *restrict s, size_t n) {
    return (wchar_t *)memcpy(d, s, n * sizeof(wchar_t));
}

wchar_t *wmemmove(wchar_t *d, const wchar_t *s, size_t n) {
    return (wchar_t *)memmove(d, s, n * sizeof(wchar_t));
}

wchar_t *wmemset(wchar_t *s, wchar_t c, size_t n) {
    for (size_t i = 0; i < n; i++) s[i] = c;
    return s;
}

int wmemcmp(const wchar_t *s1, const wchar_t *s2, size_t n) {
    for (size_t i = 0; i < n; i++) {
        if (s1[i] != s2[i]) return (s1[i] > s2[i]) - (s1[i] < s2[i]);
    }
    return 0;
}

wchar_t *wmemchr(const wchar_t *s, wchar_t c, size_t n) {
    for (size_t i = 0; i < n; i++) {
        if (s[i] == c) return (wchar_t *)(s + i);
    }
    return 0;
}

static unsigned long long wcstoull_core(const wchar_t *s, wchar_t **endp, int base, int is_signed,
                                        unsigned long long max_pos, unsigned long long max_neg) {
    const wchar_t *p = s;
    while (*p < 0x80 && isspace((int)*p)) p++;
    int neg = 0;
    if (*p == '-') { neg = 1; p++; }
    else if (*p == '+') { p++; }
    if (base != 0 && (base < 2 || base > 36)) {
        errno = EINVAL;
        if (endp) *endp = (wchar_t *)s;
        return 0;
    }
    if (base == 0) {
        if (*p == '0') {
            if ((p[1] == 'x' || p[1] == 'X') && p[2] < 0x80 && isxdigit((int)p[2])) {
                base = 16; p += 2;
            } else {
                base = 8;
            }
        } else {
            base = 10;
        }
    } else if (base == 16 && *p == '0' && (p[1] == 'x' || p[1] == 'X') && p[2] < 0x80 &&
               isxdigit((int)p[2])) {
        p += 2;
    }
    const wchar_t *start = p;
    unsigned long long limit = is_signed ? (neg ? max_neg : max_pos) : max_pos;
    unsigned long long cutoff = limit / (unsigned long long)base;
    unsigned long long cutlim = limit % (unsigned long long)base;
    unsigned long long acc = 0;
    int overflow = 0;
    while (*p) {
        int d;
        if (*p >= '0' && *p <= '9') d = (int)(*p - '0');
        else if (*p >= 'a' && *p <= 'z') d = (int)(*p - 'a' + 10);
        else if (*p >= 'A' && *p <= 'Z') d = (int)(*p - 'A' + 10);
        else break;
        if (d >= base) break;
        if (overflow || acc > cutoff || (acc == cutoff && (unsigned long long)d > cutlim)) {
            overflow = 1;
        } else {
            acc = acc * (unsigned long long)base + (unsigned long long)d;
        }
        p++;
    }
    if (p == start) {
        if (endp) *endp = (wchar_t *)s;
        return 0;
    }
    if (endp) *endp = (wchar_t *)p;
    if (overflow) {
        errno = ERANGE;
        return is_signed ? (neg ? max_neg : max_pos) : max_pos;
    }
    return neg ? (0ULL - acc) : acc;
}

long wcstol(const wchar_t *restrict s, wchar_t **restrict endp, int base) {
    return (long)wcstoull_core(s, endp, base, 1, (unsigned long long)LONG_MAX,
                               (unsigned long long)LONG_MAX + 1ULL);
}

unsigned long wcstoul(const wchar_t *restrict s, wchar_t **restrict endp, int base) {
    return (unsigned long)wcstoull_core(s, endp, base, 0, (unsigned long long)ULONG_MAX, 0);
}

long long wcstoll(const wchar_t *restrict s, wchar_t **restrict endp, int base) {
    return (long long)wcstoull_core(s, endp, base, 1, (unsigned long long)LLONG_MAX,
                                    (unsigned long long)LLONG_MAX + 1ULL);
}

unsigned long long wcstoull(const wchar_t *restrict s, wchar_t **restrict endp, int base) {
    return wcstoull_core(s, endp, base, 0, ULLONG_MAX, 0);
}

int iswalnum(wint_t c) { return c < 0x80 && isalnum((int)c); }
int iswalpha(wint_t c) { return c < 0x80 && isalpha((int)c); }
int iswblank(wint_t c) { return c == ' ' || c == '\t'; }
int iswcntrl(wint_t c) { return c < 0x80 && iscntrl((int)c); }
int iswdigit(wint_t c) { return c < 0x80 && isdigit((int)c); }
int iswgraph(wint_t c) { return c < 0x80 && isgraph((int)c); }
int iswlower(wint_t c) { return c < 0x80 && islower((int)c); }
int iswprint(wint_t c) { return c < 0x80 && isprint((int)c); }
int iswpunct(wint_t c) { return c < 0x80 && ispunct((int)c); }
int iswspace(wint_t c) { return c < 0x80 && isspace((int)c); }
int iswupper(wint_t c) { return c < 0x80 && isupper((int)c); }
int iswxdigit(wint_t c) { return c < 0x80 && isxdigit((int)c); }
wint_t towlower(wint_t c) { return c < 0x80 ? (wint_t)tolower((int)c) : c; }
wint_t towupper(wint_t c) { return c < 0x80 ? (wint_t)toupper((int)c) : c; }

wctype_t wctype(const char *name) {
    if (strcmp(name, "alnum") == 0) return 1;
    if (strcmp(name, "alpha") == 0) return 2;
    if (strcmp(name, "blank") == 0) return 3;
    if (strcmp(name, "cntrl") == 0) return 4;
    if (strcmp(name, "digit") == 0) return 5;
    if (strcmp(name, "graph") == 0) return 6;
    if (strcmp(name, "lower") == 0) return 7;
    if (strcmp(name, "print") == 0) return 8;
    if (strcmp(name, "punct") == 0) return 9;
    if (strcmp(name, "space") == 0) return 10;
    if (strcmp(name, "upper") == 0) return 11;
    if (strcmp(name, "xdigit") == 0) return 12;
    return 0;
}

int iswctype(wint_t c, wctype_t desc) {
    switch (desc) {
        case 1: return iswalnum(c);
        case 2: return iswalpha(c);
        case 3: return iswblank(c);
        case 4: return iswcntrl(c);
        case 5: return iswdigit(c);
        case 6: return iswgraph(c);
        case 7: return iswlower(c);
        case 8: return iswprint(c);
        case 9: return iswpunct(c);
        case 10: return iswspace(c);
        case 11: return iswupper(c);
        case 12: return iswxdigit(c);
        default: return 0;
    }
}

wctrans_t wctrans(const char *name) {
    if (strcmp(name, "tolower") == 0) return (wctrans_t)1;
    if (strcmp(name, "toupper") == 0) return (wctrans_t)2;
    return (wctrans_t)0;
}

wint_t towctrans(wint_t c, wctrans_t desc) {
    if (desc == (wctrans_t)1) return towlower(c);
    if (desc == (wctrans_t)2) return towupper(c);
    return c;
}

int wcwidth(wchar_t c) {
    if (c == 0) return 0;
    if (c < 0x20 || (c >= 0x7f && c < 0xa0)) return -1;
    return 1;
}

int wcswidth(const wchar_t *s, size_t n) {
    int total = 0;
    for (size_t i = 0; i < n && s[i]; i++) {
        int w = wcwidth(s[i]);
        if (w < 0) return -1;
        total += w;
    }
    return total;
}

// IEEE-754 binary128 <-> binary64 conversions used by wasi_math.c
// without bringing in the binary128 arithmetic routines.
_Static_assert(sizeof(long double) == 16, "WASI long double is IEEE binary128");

double __wasi_ldbl_to_f64(long double ld) {
    uint64_t words[2];
    __builtin_memcpy(words, &ld, 16);
    uint64_t lo = words[0];
    uint64_t hi = words[1];
    uint64_t sign = (hi >> 63) << 63;
    int exp128 = (int)((hi >> 48) & 0x7FFFULL);
    uint64_t fhi = hi & 0x0000FFFFFFFFFFFFULL;
    uint64_t bits;
    if (exp128 == 0x7FFF) {
        if ((fhi | lo) == 0) {
            bits = sign | (0x7FFULL << 52);
        } else {
            bits = sign | (0x7FFULL << 52) | (1ULL << 51) | (fhi << 4) | (lo >> 60);
        }
    } else {
        int e64 = exp128 - 15360;
        if (exp128 == 0 || e64 < -53) {
            bits = sign;
        } else if (e64 >= 0x7FF) {
            bits = sign | (0x7FFULL << 52);
        } else if (e64 >= 1) {
            uint64_t frac52 = (fhi << 4) | (lo >> 60);
            uint64_t round_bit = (lo >> 59) & 1ULL;
            uint64_t sticky = (lo & 0x07FFFFFFFFFFFFFFULL) != 0;
            if (round_bit && (sticky || (frac52 & 1ULL))) {
                frac52 += 1ULL;
            }
            bits = sign | (((uint64_t)e64 << 52) + frac52);
        } else {
            uint64_t sig53 = (1ULL << 52) | (fhi << 4) | (lo >> 60);
            int sh = 1 - e64;
            uint64_t lo_sticky = (lo & 0x0FFFFFFFFFFFFFFFULL) != 0;
            if (sh >= 54) {
                bits = sign;
            } else if (sh == 53) {
                uint64_t sticky = ((sig53 & ((1ULL << 52) - 1ULL)) != 0) || lo_sticky;
                bits = sign | (sticky ? 1ULL : 0ULL);
            } else {
                uint64_t q = sig53 >> sh;
                uint64_t round_bit = (sig53 >> (sh - 1)) & 1ULL;
                uint64_t mask = (sh > 1) ? ((1ULL << (sh - 1)) - 1ULL) : 0ULL;
                uint64_t sticky = ((sig53 & mask) != 0) || lo_sticky;
                if (round_bit && (sticky || (q & 1ULL))) {
                    q += 1ULL;
                }
                bits = sign | q;
            }
        }
    }
    double r;
    __builtin_memcpy(&r, &bits, 8);
    return r;
}

long double __wasi_f64_to_ldbl(double d) {
    uint64_t u;
    __builtin_memcpy(&u, &d, 8);
    uint64_t sign = (u >> 63) << 63;
    uint64_t exp = (u >> 52) & 0x7FFULL;
    uint64_t frac = u & 0x000FFFFFFFFFFFFFULL;
    uint64_t hi;
    uint64_t lo;
    if (exp == 0) {
        if (frac == 0) {
            hi = sign;
            lo = 0;
        } else {
            int e128 = 15361;
            while ((frac & (1ULL << 52)) == 0) {
                frac <<= 1;
                e128--;
            }
            frac &= (1ULL << 52) - 1ULL;
            hi = sign | ((uint64_t)e128 << 48) | (frac >> 4);
            lo = frac << 60;
        }
    } else if (exp == 0x7FFULL) {
        if (frac == 0) {
            hi = sign | (0x7FFFULL << 48);
            lo = 0;
        } else {
            hi = sign | (0x7FFFULL << 48) | (1ULL << 47) | (frac >> 4);
            lo = frac << 60;
        }
    } else {
        hi = sign | ((exp + 15360ULL) << 48) | (frac >> 4);
        lo = frac << 60;
    }
    uint64_t words[2] = { lo, hi };
    long double r;
    __builtin_memcpy(&r, words, 16);
    return r;
}

#endif /* __wasi__ */
