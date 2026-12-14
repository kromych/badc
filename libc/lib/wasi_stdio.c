// Buffered FILE I/O, C99/C17 printf family, and C99 strtod family for
// `--target=wasm32-wasi`.

#ifdef __wasi__

#define _GNU_SOURCE 1
#include <ctype.h>
#include <errno.h>
#include <fcntl.h>
#include <float.h>
#include <limits.h>
#include <math.h>
#include <stdarg.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <wchar.h>

#define WFILE_BUF_SIZE 4096U
#define WFILE_READ     1
#define WFILE_WRITE    2
#define WFILE_EOF      4
#define WFILE_ERR      8
#define WFILE_OWN_BUF  16
#define WFILE_STATIC   32
#define WFILE_DIRTY_W  64
#define WFILE_APPEND   128

struct wasi_file {
    int fd;
    int flags;
    int buf_mode;
    int unget_ch;
    int has_unget;
    int orient;
    unsigned char *buf;
    size_t buf_cap;
    size_t rpos;
    size_t rlen;
    size_t wlen;
    struct wasi_file *next;
    struct wasi_file *prev;
};

_Static_assert(sizeof(struct wasi_file) <= sizeof(FILE), "wasi_file fits in FILE");

static unsigned char g_stdin_buf[WFILE_BUF_SIZE];
static unsigned char g_stdout_buf[WFILE_BUF_SIZE];

static struct wasi_file g_stdin = {
    0, WFILE_READ | WFILE_STATIC, _IOFBF, 0, 0, 0, g_stdin_buf, WFILE_BUF_SIZE, 0, 0, 0, 0, 0
};
static struct wasi_file g_stdout = {
    1, WFILE_WRITE | WFILE_STATIC, _IOLBF, 0, 0, 0, g_stdout_buf, WFILE_BUF_SIZE, 0, 0, 0, 0, 0
};
static struct wasi_file g_stderr = {
    2, WFILE_WRITE | WFILE_STATIC, _IONBF, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
};

FILE *stdin = (FILE *)&g_stdin;
FILE *stdout = (FILE *)&g_stdout;
FILE *stderr = (FILE *)&g_stderr;

static struct wasi_file *g_open_head;

static void list_add(struct wasi_file *f) {
    f->prev = 0;
    f->next = g_open_head;
    if (g_open_head) g_open_head->prev = f;
    g_open_head = f;
}

static void list_remove(struct wasi_file *f) {
    if (f->prev) f->prev->next = f->next;
    else if (g_open_head == f) g_open_head = f->next;
    if (f->next) f->next->prev = f->prev;
    f->prev = 0;
    f->next = 0;
}

static int write_all_fd(int fd, const unsigned char *p, size_t n) {
    while (n > 0) {
        ssize_t w = write(fd, p, n);
        if (w < 0) {
            if (errno == EINTR) continue;
            return -1;
        }
        if (w == 0) {
            errno = EIO;
            return -1;
        }
        p += (size_t)w;
        n -= (size_t)w;
    }
    return 0;
}

static int flush_one(struct wasi_file *f) {
    if (!f) return 0;
    if (f->wlen > 0) {
        size_t n = f->wlen;
        f->wlen = 0;
        if (write_all_fd(f->fd, f->buf, n) != 0) {
            f->flags |= WFILE_ERR;
            return EOF;
        }
    }
    f->flags &= ~WFILE_DIRTY_W;
    return 0;
}

void __wasi_stdio_flush_all(void) {
    flush_one(&g_stdout);
    flush_one(&g_stderr);
    for (struct wasi_file *f = g_open_head; f; f = f->next) {
        flush_one(f);
    }
}

int fflush(FILE *stream) {
    if (!stream) {
        int rc = 0;
        if (flush_one(&g_stdout) == EOF) rc = EOF;
        if (flush_one(&g_stderr) == EOF) rc = EOF;
        for (struct wasi_file *f = g_open_head; f; f = f->next) {
            if (flush_one(f) == EOF) rc = EOF;
        }
        return rc;
    }
    struct wasi_file *f = (struct wasi_file *)stream;
    if (f->wlen > 0) {
        return flush_one(f);
    }
    if (f->rpos < f->rlen || f->has_unget) {
        off_t delta = (off_t)(f->rlen - f->rpos) + (off_t)f->has_unget;
        f->rpos = 0;
        f->rlen = 0;
        f->has_unget = 0;
        if (delta > 0) {
            (void)lseek(f->fd, -delta, SEEK_CUR);
        }
    }
    return 0;
}

static int parse_fopen_mode(const char *mode, int *oflags, int *fflags) {
    if (!mode || !*mode) return -1;
    int r = 0, w = 0, a = 0, plus = 0, excl = 0;
    switch (mode[0]) {
        case 'r': r = 1; break;
        case 'w': w = 1; break;
        case 'a': a = 1; break;
        default: return -1;
    }
    for (const char *p = mode + 1; *p; p++) {
        if (*p == '+') plus = 1;
        else if (*p == 'x') excl = 1;
        else if (*p == 'b' || *p == 'e') {}
    }
    if (plus) {
        *oflags = O_RDWR;
        *fflags = WFILE_READ | WFILE_WRITE;
    } else if (r) {
        *oflags = O_RDONLY;
        *fflags = WFILE_READ;
    } else {
        *oflags = O_WRONLY;
        *fflags = WFILE_WRITE;
    }
    if (w) *oflags |= O_CREAT | O_TRUNC;
    if (a) {
        *oflags |= O_CREAT | O_APPEND;
        *fflags |= WFILE_APPEND;
    }
    if (excl) *oflags |= O_EXCL;
    return 0;
}

static FILE *make_file(int fd, int fflags) {
    struct wasi_file *f = (struct wasi_file *)calloc(1, sizeof(*f));
    if (!f) return 0;
    f->fd = fd;
    f->flags = fflags | WFILE_OWN_BUF;
    f->buf_mode = _IOFBF;
    f->buf = (unsigned char *)malloc(WFILE_BUF_SIZE);
    if (!f->buf) {
        free(f);
        return 0;
    }
    f->buf_cap = WFILE_BUF_SIZE;
    list_add(f);
    return (FILE *)f;
}

FILE *fopen(const char *restrict path, const char *restrict mode) {
    int oflags = 0, fflags = 0;
    if (parse_fopen_mode(mode, &oflags, &fflags) != 0) {
        errno = EINVAL;
        return 0;
    }
    int fd = open(path, oflags, 0666);
    if (fd < 0) return 0;
    FILE *f = make_file(fd, fflags);
    if (!f) close(fd);
    return f;
}

FILE *fdopen(int fd, const char *mode) {
    int oflags = 0, fflags = 0;
    if (parse_fopen_mode(mode, &oflags, &fflags) != 0) {
        errno = EINVAL;
        return 0;
    }
    return make_file(fd, fflags);
}

FILE *freopen(const char *restrict path, const char *restrict mode, FILE *restrict stream) {
    struct wasi_file *f = (struct wasi_file *)stream;
    if (!f) {
        errno = EINVAL;
        return 0;
    }
    flush_one(f);
    if (!path) {
        return stream;
    }
    int oflags = 0, fflags = 0;
    if (parse_fopen_mode(mode, &oflags, &fflags) != 0) {
        errno = EINVAL;
        return 0;
    }
    if (f->fd >= 0) {
        close(f->fd);
        f->fd = -1;
    }
    int fd = open(path, oflags, 0666);
    if (fd < 0) return 0;
    f->fd = fd;
    f->flags = (f->flags & (WFILE_OWN_BUF | WFILE_STATIC)) | fflags;
    f->rpos = 0;
    f->rlen = 0;
    f->wlen = 0;
    f->has_unget = 0;
    f->orient = 0;
    return stream;
}

int fclose(FILE *stream) {
    struct wasi_file *f = (struct wasi_file *)stream;
    if (!f) {
        errno = EBADF;
        return EOF;
    }
    int rc = flush_one(f);
    if (f->fd >= 0 && close(f->fd) != 0) {
        rc = EOF;
    }
    f->fd = -1;
    if (f->flags & WFILE_OWN_BUF) {
        free(f->buf);
        f->buf = 0;
        f->buf_cap = 0;
    }
    if (!(f->flags & WFILE_STATIC)) {
        list_remove(f);
        free(f);
    }
    return rc;
}

int setvbuf(FILE *restrict stream, char *restrict buf, int mode, size_t size) {
    struct wasi_file *f = (struct wasi_file *)stream;
    if (!f || (mode != _IOFBF && mode != _IOLBF && mode != _IONBF)) {
        errno = EINVAL;
        return -1;
    }
    flush_one(f);
    if (f->flags & WFILE_OWN_BUF) {
        free(f->buf);
        f->flags &= ~WFILE_OWN_BUF;
    }
    f->buf_mode = mode;
    f->rpos = 0;
    f->rlen = 0;
    f->wlen = 0;
    if (mode == _IONBF) {
        f->buf = 0;
        f->buf_cap = 0;
    } else if (buf && size > 0) {
        f->buf = (unsigned char *)buf;
        f->buf_cap = size;
    } else {
        size_t cap = size > 0 ? size : WFILE_BUF_SIZE;
        f->buf = (unsigned char *)malloc(cap);
        if (!f->buf) return -1;
        f->buf_cap = cap;
        f->flags |= WFILE_OWN_BUF;
    }
    return 0;
}

void setbuf(FILE *restrict stream, char *restrict buf) {
    setvbuf(stream, buf, buf ? _IOFBF : _IONBF, BUFSIZ);
}

void setbuffer(FILE *stream, char *buf, int size) {
    setvbuf(stream, buf, buf ? _IOFBF : _IONBF, size > 0 ? (size_t)size : 0);
}

void setlinebuf(FILE *stream) { setvbuf(stream, 0, _IOLBF, 0); }

int fileno(FILE *stream) {
    struct wasi_file *f = (struct wasi_file *)stream;
    if (!f || f->fd < 0) {
        errno = EBADF;
        return -1;
    }
    return f->fd;
}

int feof(FILE *stream) { return (((struct wasi_file *)stream)->flags & WFILE_EOF) != 0; }
int ferror(FILE *stream) { return (((struct wasi_file *)stream)->flags & WFILE_ERR) != 0; }
void clearerr(FILE *stream) { ((struct wasi_file *)stream)->flags &= ~(WFILE_EOF | WFILE_ERR); }

static int refill(struct wasi_file *f) {
    if (f->wlen > 0 && flush_one(f) == EOF) return EOF;
    if (f->buf && f->buf_cap > 0) {
        ssize_t n;
        do {
            n = read(f->fd, f->buf, f->buf_cap);
        } while (n < 0 && errno == EINTR);
        if (n < 0) {
            f->flags |= WFILE_ERR;
            return EOF;
        }
        if (n == 0) {
            f->flags |= WFILE_EOF;
            return EOF;
        }
        f->rpos = 0;
        f->rlen = (size_t)n;
        return (int)f->buf[f->rpos++];
    }
    unsigned char ch = 0;
    ssize_t n;
    do {
        n = read(f->fd, &ch, 1);
    } while (n < 0 && errno == EINTR);
    if (n < 0) {
        f->flags |= WFILE_ERR;
        return EOF;
    }
    if (n == 0) {
        f->flags |= WFILE_EOF;
        return EOF;
    }
    return (int)ch;
}

int fgetc(FILE *stream) {
    struct wasi_file *f = (struct wasi_file *)stream;
    if (!f || !(f->flags & WFILE_READ)) {
        if (f) f->flags |= WFILE_ERR;
        return EOF;
    }
    if (f->has_unget) {
        f->has_unget = 0;
        return f->unget_ch;
    }
    if (f->rpos < f->rlen) {
        return (int)f->buf[f->rpos++];
    }
    return refill(f);
}

int getc(FILE *stream) { return fgetc(stream); }
int getchar(void) { return fgetc(stdin); }

int ungetc(int c, FILE *stream) {
    struct wasi_file *f = (struct wasi_file *)stream;
    if (c == EOF || !f) return EOF;
    f->unget_ch = (unsigned char)c;
    f->has_unget = 1;
    f->flags &= ~WFILE_EOF;
    return (unsigned char)c;
}

size_t fread(void *restrict ptr, size_t size, size_t nmemb, FILE *restrict stream) {
    struct wasi_file *f = (struct wasi_file *)stream;
    if (size == 0 || nmemb == 0) return 0;
    size_t total = size * nmemb;
    unsigned char *dst = (unsigned char *)ptr;
    size_t got = 0;
    if (f->has_unget && got < total) {
        dst[got++] = (unsigned char)f->unget_ch;
        f->has_unget = 0;
    }
    while (got < total) {
        if (f->rpos < f->rlen) {
            size_t avail = f->rlen - f->rpos;
            size_t take = (total - got) < avail ? (total - got) : avail;
            memcpy(dst + got, f->buf + f->rpos, take);
            f->rpos += take;
            got += take;
        } else if (!f->buf || (total - got) >= f->buf_cap) {
            if (f->wlen > 0 && flush_one(f) == EOF) break;
            ssize_t n;
            do {
                n = read(f->fd, dst + got, total - got);
            } while (n < 0 && errno == EINTR);
            if (n < 0) {
                f->flags |= WFILE_ERR;
                break;
            }
            if (n == 0) {
                f->flags |= WFILE_EOF;
                break;
            }
            got += (size_t)n;
        } else {
            int ch = refill(f);
            if (ch == EOF) break;
            dst[got++] = (unsigned char)ch;
        }
    }
    return got / size;
}

int fputc(int c, FILE *stream) {
    struct wasi_file *f = (struct wasi_file *)stream;
    if (!f || !(f->flags & WFILE_WRITE)) {
        if (f) f->flags |= WFILE_ERR;
        return EOF;
    }
    unsigned char b = (unsigned char)c;
    if (f->buf_mode == _IONBF || !f->buf || f->buf_cap == 0) {
        if (write_all_fd(f->fd, &b, 1) != 0) {
            f->flags |= WFILE_ERR;
            return EOF;
        }
        return (int)b;
    }
    if (f->rpos < f->rlen) {
        fflush(stream);
    }
    f->buf[f->wlen++] = b;
    f->flags |= WFILE_DIRTY_W;
    if (f->wlen >= f->buf_cap || (f->buf_mode == _IOLBF && b == '\n')) {
        if (flush_one(f) == EOF) return EOF;
    }
    return (int)b;
}

int putc(int c, FILE *stream) { return fputc(c, stream); }
int putchar(int c) { return fputc(c, stdout); }

size_t fwrite(const void *restrict ptr, size_t size, size_t nmemb, FILE *restrict stream) {
    struct wasi_file *f = (struct wasi_file *)stream;
    if (size == 0 || nmemb == 0) return 0;
    if (!f || !(f->flags & WFILE_WRITE)) {
        if (f) f->flags |= WFILE_ERR;
        return 0;
    }
    size_t total = size * nmemb;
    const unsigned char *src = (const unsigned char *)ptr;
    if (f->buf_mode == _IONBF || !f->buf || f->buf_cap == 0) {
        if (write_all_fd(f->fd, src, total) != 0) {
            f->flags |= WFILE_ERR;
            return 0;
        }
        return nmemb;
    }
    if (f->rpos < f->rlen) {
        fflush(stream);
    }
    if (f->buf_mode == _IOLBF) {
        for (size_t i = 0; i < total; i++) {
            if (fputc(src[i], stream) == EOF) return i / size;
        }
        return nmemb;
    }
    size_t sent = 0;
    while (sent < total) {
        size_t rem = total - sent;
        if (f->wlen == 0 && rem >= f->buf_cap) {
            if (write_all_fd(f->fd, src + sent, rem) != 0) {
                f->flags |= WFILE_ERR;
                return sent / size;
            }
            sent += rem;
            break;
        }
        size_t space = f->buf_cap - f->wlen;
        size_t take = rem < space ? rem : space;
        memcpy(f->buf + f->wlen, src + sent, take);
        f->wlen += take;
        f->flags |= WFILE_DIRTY_W;
        sent += take;
        if (f->wlen >= f->buf_cap && flush_one(f) == EOF) {
            return sent / size;
        }
    }
    return nmemb;
}

char *fgets(char *restrict s, int n, FILE *restrict stream) {
    if (n <= 0) return 0;
    int i = 0;
    while (i < n - 1) {
        int c = fgetc(stream);
        if (c == EOF) {
            if (i == 0) return 0;
            break;
        }
        s[i++] = (char)c;
        if (c == '\n') break;
    }
    s[i] = '\0';
    return s;
}

int fputs(const char *restrict s, FILE *restrict stream) {
    size_t len = strlen(s);
    if (len == 0) return 0;
    return fwrite(s, 1, len, stream) == len ? 0 : EOF;
}

int puts(const char *s) {
    if (fputs(s, stdout) == EOF) return EOF;
    return fputc('\n', stdout) == EOF ? EOF : 0;
}

int fseeko(FILE *stream, off_t offset, int whence) {
    struct wasi_file *f = (struct wasi_file *)stream;
    if (!f) {
        errno = EBADF;
        return -1;
    }
    if (f->wlen > 0 && flush_one(f) == EOF) return -1;
    if (whence == SEEK_CUR) {
        off_t unread = (off_t)(f->rlen - f->rpos) + (off_t)f->has_unget;
        offset -= unread;
    }
    f->rpos = 0;
    f->rlen = 0;
    f->has_unget = 0;
    if (lseek(f->fd, offset, whence) == (off_t)-1) {
        return -1;
    }
    f->flags &= ~WFILE_EOF;
    return 0;
}

int fseek(FILE *stream, long offset, int whence) { return fseeko(stream, (off_t)offset, whence); }

off_t ftello(FILE *stream) {
    struct wasi_file *f = (struct wasi_file *)stream;
    if (!f) {
        errno = EBADF;
        return (off_t)-1;
    }
    off_t pos = lseek(f->fd, 0, SEEK_CUR);
    if (pos == (off_t)-1) return (off_t)-1;
    if (f->wlen > 0) return pos + (off_t)f->wlen;
    off_t unread = (off_t)(f->rlen - f->rpos) + (off_t)f->has_unget;
    return pos - unread;
}

long ftell(FILE *stream) { return (long)ftello(stream); }

void rewind(FILE *stream) {
    (void)fseeko(stream, 0, SEEK_SET);
    clearerr(stream);
}

int fgetpos(FILE *restrict stream, fpos_t *restrict pos) {
    off_t p = ftello(stream);
    if (p == (off_t)-1) return -1;
    memset(pos, 0, sizeof(*pos));
    memcpy(pos, &p, sizeof(p));
    return 0;
}

int fsetpos(FILE *stream, const fpos_t *pos) {
    off_t p = 0;
    memcpy(&p, pos, sizeof(p));
    return fseeko(stream, p, SEEK_SET);
}

int remove(const char *path) {
    if (unlink(path) == 0) return 0;
    if (errno == EISDIR || errno == EPERM) {
        return rmdir(path);
    }
    return -1;
}

void perror(const char *s) {
    int err = errno;
    if (s && *s) {
        fputs(s, stderr);
        fputs(": ", stderr);
    }
    fputs(strerror(err), stderr);
    fputc('\n', stderr);
}

FILE *tmpfile(void) {
    char name[] = "/tmp/badc_tmp_XXXXXX";
    int fd = mkstemp(name);
    if (fd < 0) {
        char rel[] = "badc_tmp_XXXXXX";
        fd = mkstemp(rel);
        if (fd < 0) return 0;
        unlink(rel);
        return fdopen(fd, "w+b");
    }
    unlink(name);
    return fdopen(fd, "w+b");
}

char *tmpnam(char *s) {
    static char buf[L_tmpnam];
    static unsigned int seq;
    char *dst = s ? s : buf;
    snprintf(dst, L_tmpnam, "tmp_%06u", ++seq);
    return dst;
}

// ---- Wide stream helpers ----

int fwide(FILE *stream, int mode) {
    struct wasi_file *f = (struct wasi_file *)stream;
    if (f->orient == 0 && mode != 0) f->orient = mode > 0 ? 1 : -1;
    return f->orient;
}

wint_t fgetwc(FILE *stream) {
    int c = fgetc(stream);
    if (c == EOF) return WEOF;
    if (c < 0x80) return (wint_t)c;
    char buf[4];
    buf[0] = (char)c;
    size_t need = ((c & 0xE0) == 0xC0) ? 2 : ((c & 0xF0) == 0xE0) ? 3 : 4;
    for (size_t i = 1; i < need; i++) {
        int b = fgetc(stream);
        if (b == EOF) {
            errno = EILSEQ;
            return WEOF;
        }
        buf[i] = (char)b;
    }
    wchar_t wc = 0;
    mbstate_t st = {0};
    if (mbrtowc(&wc, buf, need, &st) == (size_t)-1) return WEOF;
    return (wint_t)wc;
}

wint_t getwc(FILE *stream) { return fgetwc(stream); }
wint_t getwchar(void) { return fgetwc(stdin); }

wint_t ungetwc(wint_t wc, FILE *stream) {
    if (wc == WEOF) return WEOF;
    if (wc < 0x80) {
        return ungetc((int)wc, stream) == EOF ? WEOF : wc;
    }
    return WEOF;
}

wint_t fputwc(wchar_t wc, FILE *stream) {
    char buf[4];
    mbstate_t st = {0};
    size_t n = wcrtomb(buf, wc, &st);
    if (n == (size_t)-1) return WEOF;
    return fwrite(buf, 1, n, stream) == n ? (wint_t)wc : WEOF;
}

wint_t putwc(wchar_t wc, FILE *stream) { return fputwc(wc, stream); }
wint_t putwchar(wchar_t wc) { return fputwc(wc, stdout); }

wchar_t *fgetws(wchar_t *restrict ws, int n, FILE *restrict stream) {
    if (n <= 0) return 0;
    int i = 0;
    while (i < n - 1) {
        wint_t c = fgetwc(stream);
        if (c == WEOF) {
            if (i == 0) return 0;
            break;
        }
        ws[i++] = (wchar_t)c;
        if (c == '\n') break;
    }
    ws[i] = 0;
    return ws;
}

int fputws(const wchar_t *restrict ws, FILE *restrict stream) {
    for (; *ws; ws++) {
        if (fputwc(*ws, stream) == WEOF) return -1;
    }
    return 0;
}

// ---- Complete C99/C17 printf engine ----

struct fmt_sink {
    FILE *file;
    char *buf;
    size_t cap;
    size_t pos;
    size_t total;
    int err;
};

static void sink_putc(struct fmt_sink *sk, char c) {
    if (sk->file) {
        if (fputc((unsigned char)c, sk->file) == EOF) sk->err = 1;
    } else if (sk->buf && sk->pos + 1U < sk->cap) {
        sk->buf[sk->pos++] = c;
    }
    sk->total++;
}

static void sink_puts(struct fmt_sink *sk, const char *s, size_t n) {
    if (sk->file) {
        if (n > 0 && fwrite(s, 1, n, sk->file) != n) sk->err = 1;
        sk->total += n;
        return;
    }
    if (sk->buf && sk->pos + 1U < sk->cap) {
        size_t avail = sk->cap - 1U - sk->pos;
        size_t take = n < avail ? n : avail;
        memcpy(sk->buf + sk->pos, s, take);
        sk->pos += take;
    }
    sk->total += n;
}

static void sink_pad(struct fmt_sink *sk, char ch, int count) {
    char block[32];
    if (count <= 0) return;
    memset(block, ch, sizeof(block));
    while (count > 0) {
        int chunk = count > (int)sizeof(block) ? (int)sizeof(block) : count;
        sink_puts(sk, block, (size_t)chunk);
        count -= chunk;
    }
}

#define FL_LEFT   1
#define FL_PLUS   2
#define FL_SPACE  4
#define FL_ALT    8
#define FL_ZERO   16

static unsigned long long dbl_bits(double x) {
    unsigned long long u;
    __builtin_memcpy(&u, &x, 8);
    return u;
}

extern double __wasi_ldbl_to_f64(long double ld);
extern long double __wasi_f64_to_ldbl(double d);

static void fmt_padded(struct fmt_sink *sk, int flags, int width, const char *prefix,
                       size_t plen, const char *body, size_t blen, int zero_pad_body) {
    int total = (int)plen + zero_pad_body + (int)blen;
    int pad = width > total ? width - total : 0;
    if (!(flags & FL_LEFT) && !(flags & FL_ZERO)) sink_pad(sk, ' ', pad);
    if (plen) sink_puts(sk, prefix, plen);
    if (!(flags & FL_LEFT) && (flags & FL_ZERO)) sink_pad(sk, '0', pad);
    if (zero_pad_body > 0) sink_pad(sk, '0', zero_pad_body);
    if (blen) sink_puts(sk, body, blen);
    if (flags & FL_LEFT) sink_pad(sk, ' ', pad);
}

static void fmt_hexfloat(struct fmt_sink *sk, double val, int spec, int flags, int width,
                         int prec) {
    unsigned long long bits = dbl_bits(val);
    int neg = (int)(bits >> 63);
    int exp = (int)((bits >> 52) & 0x7FFU);
    unsigned long long frac = bits & ((1ULL << 52) - 1ULL);
    int upper = (spec == 'A');
    const char *digits = upper ? "0123456789ABCDEF" : "0123456789abcdef";
    char prefix[4];
    size_t plen = 0;
    if (neg) prefix[plen++] = '-';
    else if (flags & FL_PLUS) prefix[plen++] = '+';
    else if (flags & FL_SPACE) prefix[plen++] = ' ';
    prefix[plen++] = '0';
    prefix[plen++] = upper ? 'X' : 'x';

    int lead;
    int bexp;
    if (exp == 0 && frac == 0) {
        lead = 0;
        bexp = 0;
    } else if (exp == 0) {
        lead = 0;
        bexp = -1022;
        while ((frac & (1ULL << 52)) == 0) {
            frac <<= 1;
            bexp--;
        }
        lead = 1;
        frac &= (1ULL << 52) - 1ULL;
    } else {
        lead = 1;
        bexp = exp - 1023;
    }

    int ndig;
    if (prec >= 0) {
        ndig = prec;
    } else {
        ndig = 13;
        while (ndig > 0 && ((frac >> ((13 - ndig) * 4)) & 0xFU) == 0) {
            ndig--;
        }
    }
    if (prec >= 0 && prec < 13) {
        int shift = (13 - prec) * 4;
        unsigned long long half = 1ULL << (shift - 1);
        unsigned long long rem = frac & ((1ULL << shift) - 1ULL);
        unsigned long long kept = frac >> shift;
        unsigned long long lsb = (prec == 0) ? (unsigned long long)lead : kept;
        if (rem > half || (rem == half && (lsb & 1ULL))) {
            kept++;
            if (kept >= (1ULL << (prec * 4))) {
                kept = 0;
                lead++;
                if (lead == 2) {
                    lead = 1;
                    bexp++;
                }
            }
        }
        frac = kept << shift;
    }

    char out[128];
    size_t n = 0;
    out[n++] = (char)('0' + lead);
    if (ndig > 0 || (flags & FL_ALT)) {
        out[n++] = '.';
        int emitted = ndig < 13 ? ndig : 13;
        for (int i = 0; i < emitted; i++) {
            out[n++] = digits[(frac >> ((12 - i) * 4)) & 0xFU];
        }
        for (int i = emitted; i < ndig && n + 12 < sizeof(out); i++) {
            out[n++] = '0';
        }
    }
    out[n++] = upper ? 'P' : 'p';
    out[n++] = bexp < 0 ? '-' : '+';
    int ae = bexp < 0 ? -bexp : bexp;
    char ebuf[16];
    int el = 0;
    do {
        ebuf[el++] = (char)('0' + (ae % 10));
        ae /= 10;
    } while (ae > 0);
    while (el > 0) out[n++] = ebuf[--el];
    fmt_padded(sk, flags, width, prefix, plen, out, n, 0);
}

// Multiprecision decimal digit generator (Dragonbox-free exact base-10^9).
static void fmt_decfloat(struct fmt_sink *sk, double val, int spec, int flags, int width,
                         int prec) {
    unsigned long long bits = dbl_bits(val);
    int neg = (int)(bits >> 63);
    int exp = (int)((bits >> 52) & 0x7FFU);
    unsigned long long frac = bits & ((1ULL << 52) - 1ULL);
    int upper = (spec == 'F' || spec == 'E' || spec == 'G');

    char prefix[2];
    size_t plen = 0;
    if (neg) prefix[plen++] = '-';
    else if (flags & FL_PLUS) prefix[plen++] = '+';
    else if (flags & FL_SPACE) prefix[plen++] = ' ';

    if (exp == 0x7FF) {
        flags &= ~FL_ZERO;
        if (frac != 0) {
            const char *s = upper ? "NAN" : "nan";
            fmt_padded(sk, flags, width, prefix, plen, s, 3, 0);
        } else {
            const char *s = upper ? "INF" : "inf";
            fmt_padded(sk, flags, width, prefix, plen, s, 3, 0);
        }
        return;
    }

    if (prec < 0) prec = 6;
    int orig_spec = spec | 32;
    if (orig_spec == 'g' && prec == 0) prec = 1;

    // Extract exact integer mantissa m * 2^e2.
    unsigned long long mant;
    int e2;
    if (exp == 0 && frac == 0) {
        mant = 0;
        e2 = 0;
    } else if (exp == 0) {
        mant = frac;
        e2 = -1074;
    } else {
        mant = (1ULL << 52) | frac;
        e2 = exp - 1075;
    }

    // Represent exact value in base 10^9 limbs `big[lo..hi]` around radix point `base`.
    // 10^9 per limb: max 1024 bits above (~35 limbs) + max 1074 bits below (~120 limbs).
    uint32_t big[180];
    int mid = 45;
    int lo = mid, hi = mid;
    big[mid] = (uint32_t)(mant % 1000000000ULL);
    unsigned long long carry = mant / 1000000000ULL;
    while (carry > 0) {
        lo--;
        big[lo] = (uint32_t)(carry % 1000000000ULL);
        carry /= 1000000000ULL;
    }
    if (e2 > 0) {
        int rem = e2;
        while (rem > 0) {
            int sh = rem > 29 ? 29 : rem;
            unsigned long long c = 0;
            for (int i = hi; i >= lo; i--) {
                unsigned long long v = ((unsigned long long)big[i] << sh) + c;
                big[i] = (uint32_t)(v % 1000000000ULL);
                c = v / 1000000000ULL;
            }
            while (c > 0 && lo > 0) {
                lo--;
                big[lo] = (uint32_t)(c % 1000000000ULL);
                c /= 1000000000ULL;
            }
            rem -= sh;
        }
    } else if (e2 < 0) {
        int rem = -e2;
        while (rem > 0) {
            int sh = rem > 9 ? 9 : rem;
            unsigned long long mask = (1ULL << sh) - 1ULL;
            unsigned long long mul = 1000000000ULL >> sh;
            unsigned long long r = 0;
            for (int i = lo; i <= hi; i++) {
                unsigned long long v = big[i];
                big[i] = (uint32_t)((v >> sh) + r * mul);
                r = v & mask;
            }
            if (r > 0 && hi + 1 < 180) {
                hi++;
                big[hi] = (uint32_t)(r * mul);
            }
            while (lo < hi && big[lo] == 0) lo++;
            rem -= sh;
        }
    }
    while (lo < mid && big[lo] == 0) lo++;
    while (hi > mid && big[hi] == 0) hi--;

    // Extract decimal digits into `digs[]` with decimal exponent `dec_exp`
    // such that value = 0.d[0]d[1]... * 10^(dec_exp + 1) (so d[0] is at 10^dec_exp).
    char digs[1200];
    int ndigs = 0;
    int dec_exp = 0;
    if (mant == 0) {
        digs[0] = '0';
        ndigs = 1;
        dec_exp = 0;
    } else {
        int first = 1;
        for (int i = lo; i <= hi && ndigs < 1150; i++) {
            uint32_t v = big[i];
            char tmp[9];
            for (int k = 8; k >= 0; k--) {
                tmp[k] = (char)('0' + (v % 10U));
                v /= 10U;
            }
            int limb_top_exp = (mid - i) * 9 + 8;
            for (int k = 0; k < 9; k++) {
                if (first) {
                    if (tmp[k] == '0') continue;
                    first = 0;
                    dec_exp = limb_top_exp - k;
                }
                if (ndigs < 1150) digs[ndigs++] = tmp[k];
            }
        }
        if (ndigs == 0) {
            digs[0] = '0';
            ndigs = 1;
            dec_exp = 0;
        }
    }

    int use_e = (orig_spec == 'e');
    int keep_sig;
    if (orig_spec == 'g') {
        keep_sig = prec;
    } else if (orig_spec == 'e') {
        keep_sig = prec + 1;
    } else {
        keep_sig = dec_exp + 1 + prec;
    }

    // Round `digs[0..ndigs]` to `keep_sig` digits using round-half-to-even.
    if (keep_sig < 0) {
        digs[0] = '0';
        ndigs = 1;
        dec_exp = -prec - 1;
    } else if (keep_sig == 0) {
        int round_up = 0;
        if (ndigs > 0 && digs[0] > '5') round_up = 1;
        else if (ndigs > 0 && digs[0] == '5') {
            for (int i = 1; i < ndigs; i++) {
                if (digs[i] != '0') { round_up = 1; break; }
            }
        }
        if (round_up) {
            digs[0] = '1';
            ndigs = 1;
            dec_exp++;
        } else {
            digs[0] = '0';
            ndigs = 1;
        }
    } else if (keep_sig < ndigs) {
        int next = digs[keep_sig] - '0';
        int round_up = 0;
        if (next > 5) round_up = 1;
        else if (next == 5) {
            int gt_half = 0;
            for (int i = keep_sig + 1; i < ndigs; i++) {
                if (digs[i] != '0') { gt_half = 1; break; }
            }
            if (gt_half || ((digs[keep_sig - 1] - '0') & 1)) round_up = 1;
        }
        ndigs = keep_sig;
        if (round_up) {
            int i = ndigs - 1;
            while (i >= 0 && digs[i] == '9') {
                digs[i] = '0';
                i--;
            }
            if (i < 0) {
                digs[0] = '1';
                dec_exp++;
                if (orig_spec == 'f' && ndigs < (int)sizeof(digs)) {
                    digs[ndigs++] = '0';
                }
            } else {
                digs[i]++;
            }
        }
    }

    if (orig_spec == 'g') {
        if (dec_exp < -4 || dec_exp >= prec) {
            use_e = 1;
            prec = prec - 1;
        } else {
            use_e = 0;
            prec = prec - 1 - dec_exp;
            if (prec < 0) prec = 0;
        }
        if (!(flags & FL_ALT)) {
            while (ndigs > 1 && digs[ndigs - 1] == '0') ndigs--;
            if (use_e) {
                if (prec > ndigs - 1) prec = ndigs - 1;
            } else {
                int needed_frac = ndigs - (dec_exp + 1);
                if (needed_frac < 0) needed_frac = 0;
                if (prec > needed_frac) prec = needed_frac;
            }
        }
    }

    char out[512];
    char *heap_out = 0;
    size_t est = (size_t)(dec_exp > 0 ? dec_exp : 0) + (size_t)prec + 32U;
    char *buf = out;
    if (est >= sizeof(out)) {
        heap_out = (char *)malloc(est);
        if (!heap_out) return;
        buf = heap_out;
    }
    size_t n = 0;

    if (use_e) {
        buf[n++] = digs[0];
        if (prec > 0 || (flags & FL_ALT)) {
            buf[n++] = '.';
            for (int i = 0; i < prec; i++) {
                buf[n++] = (i + 1 < ndigs) ? digs[i + 1] : '0';
            }
        }
        buf[n++] = upper ? 'E' : 'e';
        int e = (mant == 0) ? 0 : dec_exp;
        buf[n++] = e < 0 ? '-' : '+';
        int ae = e < 0 ? -e : e;
        if (ae >= 100) buf[n++] = (char)('0' + (ae / 100));
        buf[n++] = (char)('0' + ((ae / 10) % 10));
        buf[n++] = (char)('0' + (ae % 10));
    } else {
        if (mant == 0 || dec_exp < 0) {
            buf[n++] = '0';
            if (prec > 0 || (flags & FL_ALT)) {
                buf[n++] = '.';
                int lead_z = (mant == 0) ? prec : (-dec_exp - 1);
                if (lead_z > prec) lead_z = prec;
                for (int i = 0; i < lead_z; i++) buf[n++] = '0';
                int rem = prec - lead_z;
                for (int i = 0; i < rem; i++) {
                    buf[n++] = (mant != 0 && i < ndigs) ? digs[i] : '0';
                }
            }
        } else {
            int int_cnt = dec_exp + 1;
            for (int i = 0; i < int_cnt; i++) {
                buf[n++] = (i < ndigs) ? digs[i] : '0';
            }
            if (prec > 0 || (flags & FL_ALT)) {
                buf[n++] = '.';
                for (int i = 0; i < prec; i++) {
                    int idx = int_cnt + i;
                    buf[n++] = (idx < ndigs) ? digs[idx] : '0';
                }
            }
        }
    }

    fmt_padded(sk, flags, width, prefix, plen, buf, n, 0);
    if (heap_out) free(heap_out);
}

static int fmt_core(struct fmt_sink *sk, const char *fmt, va_list ap) {
    while (*fmt) {
        if (*fmt != '%') {
            const char *start = fmt;
            while (*fmt && *fmt != '%') fmt++;
            sink_puts(sk, start, (size_t)(fmt - start));
            continue;
        }
        fmt++;
        if (*fmt == '%') {
            sink_putc(sk, '%');
            fmt++;
            continue;
        }
        int flags = 0;
        for (;;) {
            if (*fmt == '-') flags |= FL_LEFT;
            else if (*fmt == '+') flags |= FL_PLUS;
            else if (*fmt == ' ') flags |= FL_SPACE;
            else if (*fmt == '#') flags |= FL_ALT;
            else if (*fmt == '0') flags |= FL_ZERO;
            else break;
            fmt++;
        }
        int width = 0;
        if (*fmt == '*') {
            fmt++;
            width = va_arg(ap, int);
            if (width < 0) {
                flags |= FL_LEFT;
                width = -width;
            }
        } else {
            while (*fmt >= '0' && *fmt <= '9') {
                width = width * 10 + (*fmt++ - '0');
            }
        }
        int prec = -1;
        if (*fmt == '.') {
            fmt++;
            if (*fmt == '*') {
                fmt++;
                prec = va_arg(ap, int);
                if (prec < 0) prec = -1;
            } else {
                prec = 0;
                while (*fmt >= '0' && *fmt <= '9') {
                    prec = prec * 10 + (*fmt++ - '0');
                }
            }
        }
        int len_mod = 0; // -2=hh, -1=h, 0=none, 1=l, 2=ll, 3=j, 4=z, 5=t, 6=L
        if (*fmt == 'h') {
            fmt++;
            if (*fmt == 'h') { len_mod = -2; fmt++; }
            else len_mod = -1;
        } else if (*fmt == 'l') {
            fmt++;
            if (*fmt == 'l') { len_mod = 2; fmt++; }
            else len_mod = 1;
        } else if (*fmt == 'j') { len_mod = 3; fmt++; }
        else if (*fmt == 'z') { len_mod = 4; fmt++; }
        else if (*fmt == 't') { len_mod = 5; fmt++; }
        else if (*fmt == 'L') { len_mod = 6; fmt++; }

        if (flags & FL_LEFT) flags &= ~FL_ZERO;
        char spec = *fmt;
        if (!spec) break;
        fmt++;

        if (spec == 'd' || spec == 'i') {
            long long v;
            if (len_mod == 2 || len_mod == 3) v = va_arg(ap, long long);
            else if (len_mod == 1) v = va_arg(ap, long);
            else if (len_mod == 4) v = (long long)(ssize_t)va_arg(ap, size_t);
            else if (len_mod == 5) v = (long long)va_arg(ap, ptrdiff_t);
            else if (len_mod == -1) v = (short)va_arg(ap, int);
            else if (len_mod == -2) v = (signed char)va_arg(ap, int);
            else v = va_arg(ap, int);

            char prefix[2];
            size_t plen = 0;
            unsigned long long u;
            if (v < 0) {
                prefix[plen++] = '-';
                u = 0ULL - (unsigned long long)v;
            } else {
                if (flags & FL_PLUS) prefix[plen++] = '+';
                else if (flags & FL_SPACE) prefix[plen++] = ' ';
                u = (unsigned long long)v;
            }
            char buf[32];
            size_t blen = 0;
            if (u == 0 && prec == 0) {
                blen = 0;
            } else {
                char rev[32];
                int r = 0;
                do { rev[r++] = (char)('0' + (u % 10ULL)); u /= 10ULL; } while (u > 0);
                while (r > 0) buf[blen++] = rev[--r];
            }
            if (prec >= 0) flags &= ~FL_ZERO;
            int zp = prec > (int)blen ? prec - (int)blen : 0;
            fmt_padded(sk, flags, width, prefix, plen, buf, blen, zp);
        } else if (spec == 'u' || spec == 'o' || spec == 'x' || spec == 'X' || spec == 'p') {
            unsigned long long u;
            if (spec == 'p') {
                u = (unsigned long long)(uintptr_t)va_arg(ap, void *);
            } else if (len_mod == 2 || len_mod == 3) u = va_arg(ap, unsigned long long);
            else if (len_mod == 1) u = va_arg(ap, unsigned long);
            else if (len_mod == 4) u = va_arg(ap, size_t);
            else if (len_mod == 5) u = (unsigned long long)(size_t)va_arg(ap, ptrdiff_t);
            else if (len_mod == -1) u = (unsigned short)va_arg(ap, unsigned int);
            else if (len_mod == -2) u = (unsigned char)va_arg(ap, unsigned int);
            else u = va_arg(ap, unsigned int);

            if (spec == 'p' && u == 0) {
                flags &= ~FL_ZERO;
                fmt_padded(sk, flags, width, "", 0, "(nil)", 5, 0);
                continue;
            }
            unsigned int base = (spec == 'u') ? 10U : (spec == 'o') ? 8U : 16U;
            const char *digs = (spec == 'X') ? "0123456789ABCDEF" : "0123456789abcdef";
            char prefix[3];
            size_t plen = 0;
            if (spec == 'p') {
                prefix[plen++] = '0';
                prefix[plen++] = 'x';
            } else if ((flags & FL_ALT) && u != 0) {
                if (spec == 'x') { prefix[plen++] = '0'; prefix[plen++] = 'x'; }
                else if (spec == 'X') { prefix[plen++] = '0'; prefix[plen++] = 'X'; }
                else if (spec == 'o') { prefix[plen++] = '0'; }
            }
            char buf[32];
            size_t blen = 0;
            if (u == 0 && prec == 0) {
                if (spec == 'o' && (flags & FL_ALT)) buf[blen++] = '0';
            } else {
                char rev[32];
                int r = 0;
                do { rev[r++] = digs[u % base]; u /= base; } while (u > 0);
                while (r > 0) buf[blen++] = rev[--r];
            }
            if (prec >= 0) flags &= ~FL_ZERO;
            int zp = prec > (int)blen ? prec - (int)blen : 0;
            if (spec == 'o' && (flags & FL_ALT) && plen > 0 && zp > 0) zp--;
            fmt_padded(sk, flags, width, prefix, plen, buf, blen, zp);
        } else if (spec == 'c') {
            flags &= ~FL_ZERO;
            if (len_mod == 1) {
                wchar_t wc = (wchar_t)va_arg(ap, wint_t);
                char mb[4];
                mbstate_t st = {0};
                size_t n = wcrtomb(mb, wc, &st);
                if (n == (size_t)-1) { sk->err = 1; return -1; }
                fmt_padded(sk, flags, width, "", 0, mb, n, 0);
            } else {
                char ch = (char)va_arg(ap, int);
                fmt_padded(sk, flags, width, "", 0, &ch, 1, 0);
            }
        } else if (spec == 's') {
            flags &= ~FL_ZERO;
            if (len_mod == 1) {
                const wchar_t *ws = va_arg(ap, const wchar_t *);
                if (!ws) ws = L"(null)";
                size_t cap = wcslen(ws) * 4U + 1U;
                char *tmp = (char *)malloc(cap);
                if (!tmp) { sk->err = 1; return -1; }
                mbstate_t st = {0};
                size_t out_n = 0;
                for (; *ws; ws++) {
                    char mb[4];
                    size_t r = wcrtomb(mb, *ws, &st);
                    if (r == (size_t)-1) { free(tmp); sk->err = 1; return -1; }
                    if (prec >= 0 && out_n + r > (size_t)prec) break;
                    memcpy(tmp + out_n, mb, r);
                    out_n += r;
                }
                fmt_padded(sk, flags, width, "", 0, tmp, out_n, 0);
                free(tmp);
            } else {
                const char *s = va_arg(ap, const char *);
                if (!s) s = "(null)";
                size_t slen = (prec >= 0) ? strnlen(s, (size_t)prec) : strlen(s);
                fmt_padded(sk, flags, width, "", 0, s, slen, 0);
            }
        } else if (spec == 'f' || spec == 'F' || spec == 'e' || spec == 'E' ||
                   spec == 'g' || spec == 'G') {
            double v = (len_mod == 6) ? __wasi_ldbl_to_f64(va_arg(ap, long double)) : va_arg(ap, double);
            fmt_decfloat(sk, v, spec, flags, width, prec);
        } else if (spec == 'a' || spec == 'A') {
            double v = (len_mod == 6) ? __wasi_ldbl_to_f64(va_arg(ap, long double)) : va_arg(ap, double);
            unsigned long long bits = dbl_bits(v);
            if (((bits >> 52) & 0x7FFU) == 0x7FFU) {
                fmt_decfloat(sk, v, spec == 'A' ? 'F' : 'f', flags, width, prec);
            } else {
                fmt_hexfloat(sk, v, spec, flags, width, prec);
            }
        } else if (spec == 'n') {
            if (len_mod == -2) *va_arg(ap, signed char *) = (signed char)sk->total;
            else if (len_mod == -1) *va_arg(ap, short *) = (short)sk->total;
            else if (len_mod == 1) *va_arg(ap, long *) = (long)sk->total;
            else if (len_mod == 2 || len_mod == 3) *va_arg(ap, long long *) = (long long)sk->total;
            else if (len_mod == 4) *va_arg(ap, ssize_t *) = (ssize_t)sk->total;
            else if (len_mod == 5) *va_arg(ap, ptrdiff_t *) = (ptrdiff_t)sk->total;
            else *va_arg(ap, int *) = (int)sk->total;
        } else {
            sink_putc(sk, '%');
            sink_putc(sk, spec);
        }
    }
    if (!sk->file && sk->buf && sk->cap > 0) {
        sk->buf[sk->pos] = '\0';
    }
    return sk->err ? -1 : (int)sk->total;
}

int vsnprintf(char *restrict buf, size_t n, const char *restrict fmt, va_list ap) {
    struct fmt_sink sk = {0, buf, n, 0, 0, 0};
    return fmt_core(&sk, fmt, ap);
}

int snprintf(char *restrict buf, size_t n, const char *restrict fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int r = vsnprintf(buf, n, fmt, ap);
    va_end(ap);
    return r;
}

int vsprintf(char *restrict buf, const char *restrict fmt, va_list ap) {
    return vsnprintf(buf, (size_t)0x7FFFFFFFU, fmt, ap);
}

int sprintf(char *restrict buf, const char *restrict fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int r = vsprintf(buf, fmt, ap);
    va_end(ap);
    return r;
}

int vfprintf(FILE *restrict stream, const char *restrict fmt, va_list ap) {
    struct fmt_sink sk = {stream, 0, 0, 0, 0, 0};
    return fmt_core(&sk, fmt, ap);
}

int fprintf(FILE *restrict stream, const char *restrict fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int r = vfprintf(stream, fmt, ap);
    va_end(ap);
    return r;
}

int vprintf(const char *restrict fmt, va_list ap) { return vfprintf(stdout, fmt, ap); }

int printf(const char *restrict fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int r = vfprintf(stdout, fmt, ap);
    va_end(ap);
    return r;
}

int vasprintf(char **strp, const char *fmt, va_list ap) {
    va_list ap2;
    va_copy(ap2, ap);
    int len = vsnprintf(0, 0, fmt, ap2);
    va_end(ap2);
    if (len < 0) return -1;
    char *buf = (char *)malloc((size_t)len + 1U);
    if (!buf) return -1;
    vsnprintf(buf, (size_t)len + 1U, fmt, ap);
    *strp = buf;
    return len;
}

int asprintf(char **strp, const char *fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int r = vasprintf(strp, fmt, ap);
    va_end(ap);
    return r;
}

int vswprintf(wchar_t *restrict ws, size_t maxlen, const wchar_t *restrict fmt, va_list ap) {
    size_t flen = wcslen(fmt);
    char *nfmt = (char *)malloc(flen * 4U + 1U);
    if (!nfmt) return -1;
    size_t nlen = wcstombs(nfmt, fmt, flen * 4U + 1U);
    if (nlen == (size_t)-1) { free(nfmt); return -1; }
    char *out = 0;
    int r = vasprintf(&out, nfmt, ap);
    free(nfmt);
    if (r < 0) return -1;
    size_t wlen = mbstowcs(ws, out, maxlen);
    free(out);
    if (wlen == (size_t)-1 || wlen >= maxlen) {
        if (maxlen > 0) ws[maxlen - 1U] = 0;
        return -1;
    }
    return (int)wlen;
}

int swprintf(wchar_t *restrict ws, size_t maxlen, const wchar_t *restrict fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int r = vswprintf(ws, maxlen, fmt, ap);
    va_end(ap);
    return r;
}

int vfwprintf(FILE *restrict stream, const wchar_t *restrict fmt, va_list ap) {
    size_t flen = wcslen(fmt);
    char *nfmt = (char *)malloc(flen * 4U + 1U);
    if (!nfmt) return -1;
    if (wcstombs(nfmt, fmt, flen * 4U + 1U) == (size_t)-1) { free(nfmt); return -1; }
    int r = vfprintf(stream, nfmt, ap);
    free(nfmt);
    return r;
}

int fwprintf(FILE *restrict stream, const wchar_t *restrict fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int r = vfwprintf(stream, fmt, ap);
    va_end(ap);
    return r;
}

int vwprintf(const wchar_t *restrict fmt, va_list ap) { return vfwprintf(stdout, fmt, ap); }

int wprintf(const wchar_t *restrict fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    int r = vfwprintf(stdout, fmt, ap);
    va_end(ap);
    return r;
}

// ---- Exact C99 strtod / strtof / strtold / wcstod / wcstof / wcstold ----

static double bits_to_dbl(unsigned long long u) {
    double d;
    __builtin_memcpy(&d, &u, 8);
    return d;
}

static int hex_val(int c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

// Assemble exact IEEE-754 double from rounded significand `q` and LSB exponent `e`.
static double assemble_scaled(unsigned long long q, long e) {
    if (q == 0) return 0.0;
    int t = 63;
    while (((q >> t) & 1ULL) == 0) t--;
    if (e + t >= -1022) {
        unsigned long long b =
            ((unsigned long long)(e + t + 1023) << 52) | ((q << (52 - t)) & ((1ULL << 52) - 1ULL));
        return bits_to_dbl(b);
    }
    int shift = -1074 - (int)e;
    unsigned long long b = (shift >= 0) ? (q << shift) : (q >> -shift);
    return bits_to_dbl(b);
}

static double parse_hex_fp(const char *p, char **endp, int neg, int bits, long lsb_min, long emax) {
    unsigned long long m = 0;
    long e = 0;
    int sticky = 0;
    int frac = 0;
    while (*p) {
        if (*p == '.' && !frac) {
            frac = 1;
            p++;
            continue;
        }
        int d = hex_val((unsigned char)*p);
        if (d < 0) break;
        p++;
        if (m >> 60) {
            if (d != 0) sticky = 1;
            if (!frac) e += 4;
        } else {
            m = (m << 4) | (unsigned long long)d;
            if (frac) e -= 4;
        }
    }
    if (*p == 'p' || *p == 'P') {
        const char *es = p + 1;
        int eneg = 0;
        if (*es == '-') { eneg = 1; es++; }
        else if (*es == '+') { es++; }
        if (isdigit((unsigned char)*es)) {
            long pe = 0;
            while (isdigit((unsigned char)*es)) {
                if (pe < 100000L) pe = pe * 10L + (*es - '0');
                es++;
            }
            e += eneg ? -pe : pe;
            p = es;
        }
    }
    if (endp) *endp = (char *)p;
    if (m == 0) return neg ? -0.0 : 0.0;
    int top = 63;
    while (((m >> top) & 1ULL) == 0) top--;
    long lsb = e + top - (bits - 1);
    if (lsb < lsb_min) lsb = lsb_min;
    long shift = lsb - e;
    int inexact = sticky;
    unsigned long long q;
    if (shift <= 0) {
        q = m << (-shift);
    } else if (shift >= 64) {
        q = (shift == 64 && (m > (1ULL << 63) || (m == (1ULL << 63) && sticky))) ? 1ULL : 0ULL;
        inexact = 1;
    } else {
        unsigned long long rem = m & ((1ULL << shift) - 1ULL);
        unsigned long long half = 1ULL << (shift - 1);
        q = m >> shift;
        if (rem > half || (rem == half && (sticky || (q & 1ULL)))) q++;
        if (rem != 0) inexact = 1;
    }
    if (q >> bits) {
        q >>= 1;
        lsb++;
    }
    if (lsb + bits - 1 > emax) {
        errno = ERANGE;
        return neg ? -HUGE_VAL : HUGE_VAL;
    }
    if (inexact && ((q >> (bits - 1)) == 0)) {
        errno = ERANGE;
    }
    double v = assemble_scaled(q, lsb);
    return neg ? -v : v;
}

// Multiprecision unsigned integer (base 2^32, little-endian limbs) for exact
// decimal-to-binary conversion (`strtod` / `strtof`).
#define FP_BIG_MAX 120

struct fp_big {
    uint32_t w[FP_BIG_MAX];
    int n;
};

static void bi_norm(struct fp_big *a) {
    while (a->n > 0 && a->w[a->n - 1] == 0) a->n--;
}

static void bi_set_u32(struct fp_big *a, uint32_t v) {
    a->w[0] = v;
    a->n = v ? 1 : 0;
}

static void bi_mul_add(struct fp_big *a, uint32_t mul, uint32_t add) {
    unsigned long long carry = add;
    for (int i = 0; i < a->n; i++) {
        unsigned long long v = (unsigned long long)a->w[i] * mul + carry;
        a->w[i] = (uint32_t)v;
        carry = v >> 32;
    }
    if (carry && a->n < FP_BIG_MAX) {
        a->w[a->n++] = (uint32_t)carry;
    }
}

static void bi_mul_pow5(struct fp_big *a, int p) {
    static const uint32_t p5[] = {1U, 5U, 25U, 125U, 625U, 3125U, 15625U, 78125U, 390625U,
                                  1953125U, 9765625U, 48828125U, 244140625U, 1220703125U};
    while (p > 0) {
        int step = p > 13 ? 13 : p;
        bi_mul_add(a, p5[step], 0);
        p -= step;
    }
}

static void bi_shl(struct fp_big *a, int s) {
    if (a->n == 0 || s <= 0) return;
    int ws = s / 32;
    int bs = s % 32;
    int old_n = a->n;
    int new_n = old_n + ws + (bs > 0 ? 1 : 0);
    if (new_n > FP_BIG_MAX) new_n = FP_BIG_MAX;
    for (int i = new_n - 1; i >= 0; i--) {
        uint32_t v = 0;
        int src = i - ws;
        if (src >= 0 && src < old_n) v = a->w[src] << bs;
        if (bs > 0 && src - 1 >= 0 && src - 1 < old_n) v |= a->w[src - 1] >> (32 - bs);
        a->w[i] = v;
    }
    a->n = new_n;
    bi_norm(a);
}

static int bi_bitlen(const struct fp_big *a) {
    if (a->n == 0) return 0;
    uint32_t top = a->w[a->n - 1];
    int b = 0;
    while (top) { b++; top >>= 1; }
    return (a->n - 1) * 32 + b;
}

static int bi_cmp(const struct fp_big *a, const struct fp_big *b) {
    if (a->n != b->n) return a->n < b->n ? -1 : 1;
    for (int i = a->n - 1; i >= 0; i--) {
        if (a->w[i] != b->w[i]) return a->w[i] < b->w[i] ? -1 : 1;
    }
    return 0;
}

static void bi_sub(struct fp_big *a, const struct fp_big *b) {
    long long borrow = 0;
    for (int i = 0; i < a->n; i++) {
        long long av = (long long)a->w[i];
        long long bv = i < b->n ? (long long)b->w[i] : 0;
        long long d = av - bv - borrow;
        if (d < 0) {
            d += (1LL << 32);
            borrow = 1;
        } else {
            borrow = 0;
        }
        a->w[i] = (uint32_t)d;
    }
    bi_norm(a);
}

static double dec_to_fp(const char *digs, int ndig, int exp10, int sticky, int neg, int bits,
                        long lsb_min, long emax) {
    if (ndig == 0) return neg ? -0.0 : 0.0;
    long top_dec = (long)exp10 + (long)ndig;
    if (top_dec > 315) {
        errno = ERANGE;
        return neg ? -HUGE_VAL : HUGE_VAL;
    }
    if (top_dec < -330) {
        errno = ERANGE;
        return neg ? -0.0 : 0.0;
    }
    struct fp_big num, den;
    bi_set_u32(&num, 0);
    bi_set_u32(&den, 1);
    int i = 0;
    while (i < ndig) {
        int chunk = ndig - i;
        if (chunk > 9) chunk = 9;
        uint32_t val = 0, mul = 1;
        for (int k = 0; k < chunk; k++) {
            val = val * 10U + (uint32_t)(digs[i + k] - '0');
            mul *= 10U;
        }
        bi_mul_add(&num, mul, val);
        i += chunk;
    }
    if (exp10 > 0) bi_mul_pow5(&num, exp10);
    else if (exp10 < 0) bi_mul_pow5(&den, -exp10);
    long e2 = (long)exp10;

    // Choose LSB binary exponent `lsb` so floor(num * 2^(e2 - lsb) / den) has `bits` bits
    // (or fewer if clamped at `lsb_min` for subnormals).
    int bl_num = bi_bitlen(&num);
    int bl_den = bi_bitlen(&den);
    long est_top = e2 + (long)(bl_num - bl_den);
    long lsb = est_top - (bits - 1);
    if (lsb < lsb_min) lsb = lsb_min;

    long sh = e2 - lsb;
    if (sh > 0) bi_shl(&num, (int)sh);
    else if (sh < 0) bi_shl(&den, (int)(-sh));

    // Adjust `lsb` by +-1 if `num / den` sits just outside `[2^(bits-1), 2^bits)`.
    // First compute `q = floor(num / den)` via binary restoring division.
    int qbits = bi_bitlen(&num) - bi_bitlen(&den);
    if (qbits >= bits && lsb >= lsb_min) {
        // Might be >= 2^bits; shift den left once if needed.
        int extra = qbits - (bits - 1);
        if (extra > 0) {
            bi_shl(&den, extra);
            lsb += extra;
        }
    }
    while (lsb > lsb_min) {
        struct fp_big scaled_den = den;
        bi_shl(&scaled_den, bits - 1);
        if (bi_cmp(&num, &scaled_den) >= 0) break;
        bi_shl(&num, 1);
        lsb--;
    }

    unsigned long long q = 0;
    int top_shift = bi_bitlen(&num) - bi_bitlen(&den);
    if (top_shift >= 0) {
        struct fp_big cur = den;
        bi_shl(&cur, top_shift);
        for (int b = top_shift; b >= 0; b--) {
            q <<= 1;
            if (bi_cmp(&num, &cur) >= 0) {
                bi_sub(&num, &cur);
                q |= 1ULL;
            }
            // Shift `cur` right by 1.
            for (int k = 0; k < cur.n; k++) {
                uint32_t next_lo = (k + 1 < cur.n) ? (cur.w[k + 1] << 31) : 0;
                cur.w[k] = (cur.w[k] >> 1) | next_lo;
            }
            bi_norm(&cur);
        }
    }
    int inexact = (num.n > 0) || sticky;
    bi_shl(&num, 1);
    int cmp = bi_cmp(&num, &den);
    if (cmp > 0 || (cmp == 0 && (sticky || (q & 1ULL)))) {
        q++;
    }
    if (q >> bits) {
        q >>= 1;
        lsb++;
    }
    if (lsb + bits - 1 > emax) {
        errno = ERANGE;
        return neg ? -HUGE_VAL : HUGE_VAL;
    }
    if (inexact && ((q >> (bits - 1)) == 0)) {
        errno = ERANGE;
    }
    double v = assemble_scaled(q, lsb);
    return neg ? -v : v;
}

static double parse_fp_common(const char *s, char **endp, int bits, long lsb_min, long emax) {
    const char *p = s;
    while (isspace((unsigned char)*p)) p++;
    int neg = 0;
    if (*p == '-') { neg = 1; p++; }
    else if (*p == '+') { p++; }

    if (strncasecmp(p, "inf", 3) == 0) {
        p += 3;
        if (strncasecmp(p, "inity", 5) == 0) p += 5;
        if (endp) *endp = (char *)p;
        return neg ? -INFINITY : INFINITY;
    }
    if (strncasecmp(p, "nan", 3) == 0) {
        p += 3;
        if (*p == '(') {
            const char *q = p + 1;
            while (isalnum((unsigned char)*q) || *q == '_') q++;
            if (*q == ')') p = q + 1;
        }
        if (endp) *endp = (char *)p;
        unsigned long long nb = 0x7FF8000000000000ULL | (neg ? (1ULL << 63) : 0ULL);
        return bits_to_dbl(nb);
    }
    if (p[0] == '0' && (p[1] == 'x' || p[1] == 'X') &&
        (isxdigit((unsigned char)p[2]) || (p[2] == '.' && isxdigit((unsigned char)p[3])))) {
        return parse_hex_fp(p + 2, endp, neg, bits, lsb_min, emax);
    }

    char digs[780];
    int ndig = 0;
    int sticky = 0;
    int saw_dot = 0;
    int saw_digit = 0;
    int exp10 = 0;
    while (*p) {
        if (*p == '.' && !saw_dot) {
            saw_dot = 1;
            p++;
            continue;
        }
        if (!isdigit((unsigned char)*p)) break;
        saw_digit = 1;
        char ch = *p++;
        if (ndig == 0 && ch == '0') {
            if (saw_dot) exp10--;
            continue;
        }
        if (ndig < 768) {
            digs[ndig++] = ch;
            if (saw_dot) exp10--;
        } else {
            if (ch != '0') sticky = 1;
            if (!saw_dot) exp10++;
        }
    }
    if (!saw_digit) {
        if (endp) *endp = (char *)s;
        return 0.0;
    }
    if (*p == 'e' || *p == 'E') {
        const char *es = p + 1;
        int eneg = 0;
        if (*es == '-') { eneg = 1; es++; }
        else if (*es == '+') { es++; }
        if (isdigit((unsigned char)*es)) {
            long pe = 0;
            while (isdigit((unsigned char)*es)) {
                if (pe < 1000000L) pe = pe * 10L + (*es - '0');
                es++;
            }
            exp10 += (int)(eneg ? -pe : pe);
            p = es;
        }
    }
    if (endp) *endp = (char *)p;
    while (ndig > 0 && digs[ndig - 1] == '0') {
        ndig--;
        exp10++;
    }
    return dec_to_fp(digs, ndig, exp10, sticky, neg, bits, lsb_min, emax);
}

double strtod(const char *restrict s, char **restrict endp) {
    return parse_fp_common(s, endp, 53, -1074, 1023);
}

float strtof(const char *restrict s, char **restrict endp) {
    return (float)parse_fp_common(s, endp, 24, -149, 127);
}

long double strtold(const char *restrict s, char **restrict endp) {
    return __wasi_f64_to_ldbl(strtod(s, endp));
}

double atof(const char *s) { return strtod(s, 0); }

static char *narrow_wc_copy(const wchar_t *s, size_t *out_len) {
    size_t len = wcslen(s);
    char *buf = (char *)malloc(len + 1U);
    if (!buf) return 0;
    for (size_t i = 0; i < len; i++) {
        buf[i] = (s[i] >= 0 && s[i] < 0x80) ? (char)s[i] : '?';
    }
    buf[len] = '\0';
    *out_len = len;
    return buf;
}

double wcstod(const wchar_t *restrict s, wchar_t **restrict endp) {
    size_t len = 0;
    char *buf = narrow_wc_copy(s, &len);
    if (!buf) {
        if (endp) *endp = (wchar_t *)s;
        return 0.0;
    }
    char *ep = buf;
    double v = strtod(buf, &ep);
    if (endp) *endp = (wchar_t *)(s + (size_t)(ep - buf));
    free(buf);
    return v;
}

float wcstof(const wchar_t *restrict s, wchar_t **restrict endp) {
    size_t len = 0;
    char *buf = narrow_wc_copy(s, &len);
    if (!buf) {
        if (endp) *endp = (wchar_t *)s;
        return 0.0f;
    }
    char *ep = buf;
    float v = strtof(buf, &ep);
    if (endp) *endp = (wchar_t *)(s + (size_t)(ep - buf));
    free(buf);
    return v;
}

long double wcstold(const wchar_t *restrict s, wchar_t **restrict endp) {
    return __wasi_f64_to_ldbl(wcstod(s, endp));
}

#endif /* __wasi__ */
