// The I/O conditions of the Fortran frontend (F2018 12.11).
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef long long i64;

// The message of condition `status`: `msg`, or the default for it.
const char *__badc_f90_io_text(i64 status, const char *msg) {
    return msg ? msg : status < 0 ? "end of file" : "input/output error";
}

// fputs, not fprintf: the printf family formats through ucrtbase.dll on Windows.
static void report(i64 status, const char *msg) {
    fputs("Fortran runtime error: ", stderr);
    fputs(__badc_f90_io_text(status, msg), stderr);
    fputs("\n", stderr);
}

// Error termination (F2018 12.11.2, 12.11.3) for condition `status`, which the
// statement does not handle.
void __badc_f90_io_fail(i64 status, const char *msg) {
    report(status, msg);
    exit(2);
}

// Close the stream `fp` of a unit at termination, or deliver standard output when it is
// 0 (F2018 12.5.7.1 p6). An error of the stream, recorded earlier or met now, is an error
// condition (12.11.1 p1) and an error termination (12.11.2 p2); during an error
// termination (`error`) it is only reported, and the status of that termination stays.
// The first error is reported.
void __badc_f90_end_unit(FILE *fp, i64 error) {
    static int reported;
    int bad = ferror(fp ? fp : stdout);
    if (fp ? fclose(fp) : fflush(stdout)) bad = 1;
    if (bad && !reported) {
        int e = errno ? errno : EIO;
        reported = 1;
        report(e, strerror(e));
        if (!error) exit(2);
    }
}
