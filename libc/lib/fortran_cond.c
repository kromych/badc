// The I/O conditions of the Fortran frontend (F2018 12.11).
#include <stdio.h>
#include <stdlib.h>
typedef long long i64;

// The message of condition `status`: `msg`, or the default for it.
const char *__badc_f90_io_text(i64 status, const char *msg) {
    return msg ? msg : status < 0 ? "end of file" : "input/output error";
}

// Error termination (F2018 12.11.2, 12.11.3) for condition `status`, which the
// statement does not handle. fputs, not fprintf: the printf family formats through
// ucrtbase.dll on Windows.
void __badc_f90_io_fail(i64 status, const char *msg) {
    fputs("Fortran runtime error: ", stderr);
    fputs(__badc_f90_io_text(status, msg), stderr);
    fputs("\n", stderr);
    exit(2);
}
