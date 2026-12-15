// Errors the operating system reports on the units of the Fortran frontend (F2018 12.11.2).
#include <errno.h>
#include <stdio.h>
#include <string.h>
typedef long long i64;
#ifdef _WIN32
// msvcrt.dll's own fflush and fclose, as the frontend's calls bind them: no unit's stream
// is one of memstream.c, whose wrappers in libc/lib/stdio_flush.c look msvcrt.dll up.
#pragma dylib(msvcrt, "msvcrt.dll")
#pragma binding(msvcrt::__badc_f90_fflush, "fflush")
#pragma binding(msvcrt::__badc_f90_fclose, "fclose")
int __badc_f90_fflush(FILE *fp);
int __badc_f90_fclose(FILE *fp);
#define fflush __badc_f90_fflush
#define fclose __badc_f90_fclose
#endif

// Give the status `st` the condition `status` with `msg`, unless it holds an error or both
// are ends: an error replaces an end-of-file or end-of-record condition (F2018 12.11.3 p1).
static void put(i64 *st, i64 status, const char *msg) {
    if (status && (!st[0] || (st[0] < 0 && status > 0))) st[0] = status, st[1] = (i64)msg;
}

// Complete the status `st` = {status, message, stream, connection} of a statement on a
// unit with the `status` and `msg` of its transfer. `op` 0 ends output, 1 a FLUSH, which
// delivers the output of the stream, 2 a CLOSE, which closes it, and 3 input. With no
// stream, input is from standard input, and output to standard error for a nonzero
// connection, else to standard output. A connection for reading only takes no output and
// one for writing only no input (F2018 12.5.6.4); an error of the stream gives errno.
void __badc_f90_io_check(i64 *st, i64 status, const char *msg, i64 op) {
    FILE *fp = st[2] ? (FILE *)st[2] : op == 3 ? stdin : st[3] ? stderr : stdout;
    int bad = ferror(fp);
    clearerr(fp);
    if (op == 1) bad |= fflush(fp) != 0;
    if (op == 2) bad |= fclose(fp) != 0;
    put(st, status, msg);
    i64 action = st[2] && st[3] ? *(i64 *)st[3] >> 4 & 3 : 0;
    if (op == 0 && action == 1) put(st, 5007, "unit connected for reading only");
    if (op == 3 && action == 2) put(st, 5007, "unit connected for writing only");
    if (bad) {
        int e = errno ? errno : EIO;
        put(st, e, strerror(e));
    }
}
