// Unit connections for the Fortran frontend.
#include <stdio.h>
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
#else
#include <sys/stat.h>
static int same_file(FILE *fp, const char *name) {
    struct stat a, b;
    return fstat(fileno(fp), &a) == 0 && stat(name, &b) == 0 && a.st_dev == b.st_dev &&
           a.st_ino == b.st_ino;
}
#endif

// Per unit slot: bits 0-8 of the `spec` that connected it, and its RECL=.
static i64 conn[512][2];

// An OPEN of slot `u`, held by `fp`, of `name` (0 without FILE=), with `spec` as
// open_spec_word (src/fortran/irgen/io/mod.rs) packs it. The IOSTAT= value when the
// unit stays connected to that file (F2018 12.5.6.1), else -1 for a new connection.
// POSITION= 'REWIND' rewinds a kept connection; 'ASIS' and 'APPEND' leave it, as in
// gfortran.
i64 __badc_f90_open_held(FILE *fp, i64 u, const char *name, i64 spec) {
    i64 *c = conn[u], given = spec >> 12, st = spec >> 9 & 7, pos = spec >> 6 & 3;
    if (!fp || (name && !same_file(fp, name))) {
        c[0] = spec & 0x1ff;
        c[1] = spec >> 20;
        return -1;
    }
    int ok = !(given & 16) || st == 2 || (st == 4 && c[0] >> 8 & 1);
    for (int k = 0; k < 3; k++)
        if (given >> k & 1) ok &= (spec >> 2 * k & 3) == (c[0] >> 2 * k & 3);
    if (given & 32) ok &= spec >> 20 == c[1];
    if (!ok || pos == 3) return 5002;
    if (pos == 1) rewind(fp);
    return 0;
}
