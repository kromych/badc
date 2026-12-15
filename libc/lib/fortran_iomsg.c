// IOMSG= of the Fortran frontend (F2018 12.11.6), apart from fortran_cond.c: a program
// without it links none of this.
#include <string.h>
typedef long long i64;

const char *__badc_f90_io_text(i64 status, const char *msg);

// The message `msg` of condition `status`, or the default for it, assigned to the `len`
// characters at `dst` as by intrinsic assignment.
void __badc_f90_iomsg(char *dst, i64 len, i64 status, const char *msg) {
    const char *t = __badc_f90_io_text(status, msg);
    i64 n = (i64)strlen(t);
    if (n > len) n = len;
    memcpy(dst, t, (size_t)n);
    memset(dst + n, ' ', (size_t)(len - n));
}
