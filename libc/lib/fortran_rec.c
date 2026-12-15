// Unformatted records of the Fortran frontend. A sequential record is held between two
// 4-byte lengths in the target's byte order, as gfortran and ifort write it; stream access
// has no records (F2018 12.2.4). `row` is the unit's connection (libc/lib/fortran_unit.c),
// whose codes give the access in bits 0-1, 0 for sequential.
#include <stdio.h>
typedef long long i64;
#ifdef _WIN32
#define seek _fseeki64
#else
#define seek fseeko
#endif

// The longest record a length holds; gfortran writes longer ones as subrecords.
#define REC_MAX 0x7fffffffLL

// WRITE: put the `len` bytes at `buf` as one record of `fp`, or as stream data, standard
// output for no `fp`. Returns the status, with the message of an error at `msg`; the
// statement reports an error of the stream (libc/lib/fortran_ioerr.c).
i64 __badc_f90_rec_put(FILE *fp, const i64 *row, const char *buf, i64 len, const char **msg) {
    int n = (int)len, rec = fp && !(row[0] & 3);
    if (rec && len > REC_MAX) {
        *msg = "record longer than 2147483647 bytes";
        return 1;
    }
    if (rec) fwrite(&n, 4, 1, fp);
    fwrite(buf, 1, len, fp ? fp : stdout);
    if (rec) fwrite(&n, 4, 1, fp);
    return 0;
}

// READ: open the next record of `fp` into `rec` = {length, bytes read, message}. Returns
// the status: -1 at the end of the file. Stream data has no bound.
i64 __badc_f90_rec_in(FILE *fp, const i64 *row, i64 *rec) {
    int n = 0;
    rec[0] = 0x7fffffffffffffffLL, rec[1] = 0, rec[2] = 0;
    if (row[0] & 3) return 0;
    size_t got = fread(&n, 1, 4, fp);
    rec[0] = -1;
    if (got == 0 && feof(fp)) return -1;
    if (got != 4 || n < 0) {
        rec[2] = (i64)(got != 4 ? "incomplete record" : "record split into subrecords");
        return 1;
    }
    rec[0] = n;
    return 0;
}

// READ: close the record `rec` opened, past its unread data and trailing length. Returns
// `status`, or an error for a record whose lengths differ.
i64 __badc_f90_rec_out(FILE *fp, const i64 *row, i64 *rec, i64 status) {
    int n = 0;
    if (row[0] & 3 || rec[0] < 0) return status;
    if ((rec[0] > rec[1] && seek(fp, rec[0] - rec[1], SEEK_CUR)) || fread(&n, 4, 1, fp) != 1 ||
        n != rec[0]) {
        rec[2] = (i64)"incomplete record";
        return 1;
    }
    return status;
}

// BACKSPACE: position `fp` before the record that ends at its position (F2018 12.8.2);
// at the initial point nothing moves.
void __badc_f90_rec_back(FILE *fp) {
    int n = 0;
    if (!seek(fp, -4, SEEK_CUR) && fread(&n, 4, 1, fp) == 1)
        seek(fp, n < 0 ? -4 : -(i64)n - 8, SEEK_CUR);
}
