// Unit connections for the Fortran frontend.
#include <errno.h>
#include <stdio.h>
#include <string.h>
typedef long long i64;
#ifdef _WIN32
#include <__badc_windows.h>
// The same volume serial number and file index; a missing name is another file.
static int same_file(FILE *fp, const char *name) {
    BY_HANDLE_FILE_INFORMATION a, b;
    HANDLE h = CreateFileA(name, 0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, NULL,
                           OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, NULL);
    if (h == INVALID_HANDLE_VALUE) return 0;
    BOOL ok = GetFileInformationByHandle(h, &b);
    CloseHandle(h);
    return ok && GetFileInformationByHandle((HANDLE)_get_osfhandle(_fileno(fp)), &a) &&
           a.dwVolumeSerialNumber == b.dwVolumeSerialNumber && a.nFileIndexHigh == b.nFileIndexHigh &&
           a.nFileIndexLow == b.nFileIndexLow;
}
// msvcrt's fseek leaves the descriptor at the stream's position. Returns the error.
static int cut(FILE *fp) {
    int fd = _fileno(fp);
    if (GetFileType((HANDLE)_get_osfhandle(fd)) != FILE_TYPE_DISK) return 0;
    return _chsize_s(fd, _lseeki64(fd, 0, SEEK_CUR));
}
#else
#include <sys/stat.h>
#include <unistd.h>
static int same_file(FILE *fp, const char *name) {
    struct stat a, b;
    return fstat(fileno(fp), &a) == 0 && stat(name, &b) == 0 && a.st_dev == b.st_dev &&
           a.st_ino == b.st_ino;
}
// The stream flushes before its descriptor is used (POSIX XSH 2.5.1): glibc keeps the data
// it read past the position otherwise, and a later seek into that data reads it again. A
// file that ends at the position is left alone: macOS refuses even that truncation past
// RLIMIT_FSIZE. Returns the error.
static int cut(FILE *fp) {
    struct stat s;
    if (fflush(fp)) return errno;
    off_t at = ftello(fp);
    if (fstat(fileno(fp), &s) || !S_ISREG(s.st_mode) || s.st_size <= at) return 0;
    return ftruncate(fileno(fp), at) ? errno : 0;
}
#endif

// A mode field (libc/lib/fortran_fmt.c) that names no value.
static int bad_mode(i64 modes) {
    for (int k = 0; k < 24; k += 4)
        if ((modes >> k & 15) == 15) return 1;
    return 0;
}

// An OPEN of the unit held by `fp` and `row`, of `name` (0 without FILE=), with `spec`
// as open_spec_word (src/fortran/irgen/io/mod.rs) packs it: the IOSTAT= value when the
// unit stays connected to that file (F2018 12.5.6.1), else -1 for a new connection.
// POSITION='REWIND' rewinds a kept connection; 'ASIS' and 'APPEND' leave it, as in gfortran.
i64 __badc_f90_open_held(FILE *fp, i64 *row, const char *name, i64 spec, i64 modes) {
    i64 given = spec >> 12, st = spec >> 9 & 7, pos = spec >> 6 & 3;
    if (bad_mode(modes)) return 5002;
    if (!fp || (name && !same_file(fp, name))) {
        row[0] = (spec & 0x1ff) | modes << 32;
        row[1] = spec >> 20;
        return -1;
    }
    int ok = !(given & 16) || st == 2 || (st == 4 && row[0] >> 8 & 1);
    for (int k = 0; k < 3; k++)
        if (given >> k & 1) ok &= (spec >> 2 * k & 3) == (row[0] >> 2 * k & 3);
    if (given & 32) ok &= spec >> 20 == row[1];
    if (!ok || pos == 3) return 5002;
    for (int k = 0; k < 24; k += 4)
        if (modes >> k & 15) row[0] = (row[0] & ~(15ll << (32 + k))) | (modes >> k & 15) << (32 + k);
    if (pos == 1) rewind(fp);
    return 0;
}

// The file a unit number `unit` connects to by an OPEN without FILE= or STATUS='SCRATCH':
// fort.N, as gfortran and ifort name it. F2018 12.5.6.10 p2 takes STATUS='SCRATCH' there.
char *__badc_f90_unit_file(char *buf, i64 unit) {
    char *p = buf + 5;
    for (i64 v = unit; v >= 10; v /= 10) p++;
    p[1] = 0;
    do *p-- = (char)('0' + unit % 10); while (unit /= 10);
    buf[0] = 'f', buf[1] = 'o', buf[2] = 'r', buf[3] = 't', buf[4] = '.';
    return buf;
}

// End the file of `fp` at its position, as the record of a sequential WRITE (F2018
// 12.3.4.3 p4), the data of a formatted stream WRITE (12.3.4.4 p6), and ENDFILE (12.8.3)
// do. `codes` are the connection's; unformatted stream output ends nothing, nor does a
// connection for reading only or a file that is not a regular one. An error sets the
// status `st` (libc/lib/fortran_ioerr.c).
void __badc_f90_trunc(FILE *fp, i64 codes, i64 *st) {
    int e = (codes & 15) == 6 || (codes >> 4 & 3) == 1 || fseek(fp, 0, SEEK_CUR) ? 0 : cut(fp);
    if (e && !st[0]) st[0] = e, st[1] = (i64)strerror(e);
}

// The status `st` of an OPEN that could not open the file `name`, or make a scratch file
// for none: errno, or EEXIST for STATUS='NEW' and a file that `exists`, and a message that
// names the file.
void __badc_f90_open_fail(const char *name, i64 exists, i64 *st) {
    static char text[400];
    int e = exists ? EEXIST : errno ? errno : EIO;
    const char *part[] = {name ? "cannot open file '" : "cannot make a scratch file", name ? name : "",
                          name ? "': " : ": ", strerror(e)};
    char *p = text, *end = text + sizeof text - 1;
    for (int k = 0; k < 4; k++)
        for (const char *s = part[k]; *s && p < end && s - part[k] < 256; s++) *p++ = *s;
    *p = 0;
    st[0] = e, st[1] = (i64)text;
}
