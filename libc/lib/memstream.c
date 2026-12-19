// POSIX.1-2008 open_memstream and fmemopen on Windows: a C runtime FILE over
// a temporary file the system deletes at close, whose bytes fflush and fclose
// (stdio_flush.c) copy to the caller's buffer. An fmemopen stream keeps only
// `size` bytes of what it is written; a stream holds less than 2 GiB.
// Elsewhere the file is empty; the link offers it like an archive member.

#ifdef _WIN32

#include <errno.h>
#include <fcntl.h>
#include <io.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <__badc_windows.h>

__declspec(dllimport) int __c5_crt_fflush(FILE *f) __asm__("fflush");
extern int (*__c5_memstream_sync)(FILE *f, int closing);
void __c5_lock_stream(FILE *f);
void __c5_unlock_stream(FILE *f);

struct memstream {
    FILE *f;
    char **bufp; // open_memstream's: the caller's buffer and size
    size_t *sizep;
    char *buf; // fmemopen's: the caller's buffer, or the one it allocated
    size_t size;
    int owned;
    struct memstream *next;
};

static struct memstream *streams;
static SRWLOCK streams_lock = SRWLOCK_INIT;

// A FILE of `mode` over a new temporary file holding `n` bytes of `init`.
static FILE *temp_stream(const char *mode, const char *init, size_t n, size_t pos) {
    wchar_t dir[MAX_PATH + 1], name[MAX_PATH];
    char how[4] = {mode[0], 0, 0, 0};
    DWORD wrote;
    strcat(how, strchr(mode, '+') ? "+b" : "b");
    if (n > INT_MAX || !GetTempPathW(MAX_PATH + 1, dir) || !GetTempFileNameW(dir, L"ms", 0, name))
        return NULL;
    HANDLE h = CreateFileW(name, GENERIC_READ | GENERIC_WRITE, 0, NULL, CREATE_ALWAYS,
                           FILE_ATTRIBUTE_TEMPORARY | FILE_FLAG_DELETE_ON_CLOSE, NULL);
    if (h == INVALID_HANDLE_VALUE) {
        DeleteFileW(name);
        return NULL;
    }
    int fd = -1;
    if ((!n || WriteFile(h, init, (DWORD)n, &wrote, NULL)) &&
        SetFilePointer(h, (LONG)pos, NULL, FILE_BEGIN) != INVALID_SET_FILE_POINTER)
        fd = _open_osfhandle((intptr_t)h, _O_BINARY | (mode[0] == 'a' ? _O_APPEND : 0));
    FILE *f = fd < 0 ? NULL : _fdopen(fd, how);
    if (!f)
        fd < 0 ? CloseHandle(h) : _close(fd);
    return f;
}

// Copies the bytes of `s` to the caller's buffer and sets its size.
static int copy_out(struct memstream *s) {
    int fd = _fileno(s->f);
    if (__c5_crt_fflush(s->f))
        return EOF;
    long long pos = _lseeki64(fd, 0, SEEK_CUR), len = _lseeki64(fd, 0, SEEK_END);
    if (pos < 0 || len < 0 || len >= INT_MAX)
        return EOF;
    size_t n = s->bufp || (size_t)len < s->size ? (size_t)len : s->size;
    char *b = s->bufp ? realloc(*s->bufp, n + 1) : s->buf;
    int got = -1;
    if (b && s->bufp)
        *s->bufp = b;
    if (b && _lseeki64(fd, 0, SEEK_SET) == 0)
        got = _read(fd, b, (unsigned)n);
    _lseeki64(fd, pos, SEEK_SET);
    if (got < 0)
        return EOF;
    if (s->bufp || (size_t)got < s->size)
        b[got] = 0;
    if (s->sizep)
        *s->sizep = pos < got ? (size_t)pos : (size_t)got;
    return 0;
}

// Brings `f`, or each stream for a null `f`, up to date; `closing` drops `f`.
static int sync_streams(FILE *f, int closing) {
    int r = 0;
    AcquireSRWLockExclusive(&streams_lock);
    for (struct memstream **p = &streams, *s; (s = *p);) {
        if (f && s->f != f) {
            p = &s->next;
            continue;
        }
        __c5_lock_stream(s->f);
        r |= copy_out(s);
        __c5_unlock_stream(s->f);
        if (!closing) {
            p = &s->next;
            continue;
        }
        *p = s->next;
        if (s->owned)
            free(s->buf);
        free(s);
    }
    ReleaseSRWLockExclusive(&streams_lock);
    return r;
}

static FILE *track(FILE *f, struct memstream s) {
    struct memstream *p = f ? malloc(sizeof *p) : NULL;
    if (!p) {
        if (f)
            fclose(f);
        if (s.owned)
            free(s.buf);
        errno = ENOMEM;
        return NULL;
    }
    *p = s;
    p->f = f;
    AcquireSRWLockExclusive(&streams_lock);
    p->next = streams;
    streams = p;
    __c5_memstream_sync = sync_streams;
    ReleaseSRWLockExclusive(&streams_lock);
    return f;
}

FILE *open_memstream(char **bufp, size_t *sizep) {
    if (!bufp || !sizep) {
        errno = EINVAL;
        return NULL;
    }
    char *b = calloc(1, 1);
    FILE *f = NULL;
    if (b)
        f = track(temp_stream("w+", NULL, 0, 0), (struct memstream){.bufp = bufp, .sizep = sizep});
    if (!f) {
        free(b);
        return NULL;
    }
    *bufp = b;
    *sizep = 0;
    return f;
}

FILE *fmemopen(void *restrict buf, size_t size, const char *restrict mode) {
    if (!size || !mode[0] || !strchr("rwa", mode[0])) {
        errno = EINVAL;
        return NULL;
    }
    struct memstream s = {.buf = buf, .size = size, .owned = !buf};
    if (!buf && !(s.buf = calloc(1, size)))
        return NULL;
    size_t n = mode[0] == 'w' ? 0 : mode[0] == 'a' ? strnlen(s.buf, size) : size;
    if (mode[0] == 'w')
        s.buf[0] = 0;
    FILE *f = temp_stream(mode, s.buf, n, mode[0] == 'a' ? n : 0);
    if (f && mode[0] == 'r' && !strchr(mode, '+') && !s.owned)
        return f;
    return track(f, s);
}

#endif
