// stat and fstat of the file argv[1] names, of a missing file and of a
// directory; on Windows, the file's identity through CreateFileA and through
// its descriptor's handle.
#include <errno.h>
#include <stdio.h>
#include <sys/stat.h>
#ifdef _WIN32
#include <windows.h>
#endif

int main(int argc, char **argv) {
    struct stat a, b, c;
    FILE *f = argc > 1 ? fopen(argv[1], "rb") : NULL;
    if (!f)
        return 1;
    fseek(f, 0, SEEK_END);
    long end = ftell(f);
    int r = fstat(fileno(f), &a), q = stat(argv[1], &b);
    printf("%d %d dev=%d ino=%d size=%d mode=%d reg=%d\n", r, q, a.st_dev == b.st_dev,
           a.st_ino == b.st_ino, a.st_size == end && b.st_size == end, a.st_mode == b.st_mode,
           S_ISREG(a.st_mode));
    errno = 0;
    r = stat("no such file", &c);
    printf("%d %d\n", r, errno == ENOENT);
    r = stat(".", &c);
    printf("%d dir=%d\n", r, S_ISDIR(c.st_mode));
#ifdef _WIN32
    printf("fstat dev=%u rdev=%u ino=%u nlink=%d; stat dev=rdev %d nlink=%d\n", a.st_dev,
           a.st_rdev, a.st_ino, a.st_nlink, b.st_dev == b.st_rdev, b.st_nlink);
    BY_HANDLE_FILE_INFORMATION x, y;
    HANDLE h = CreateFileA(argv[1], 0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, NULL,
                           OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, NULL);
    int ok = h != INVALID_HANDLE_VALUE && GetFileInformationByHandle(h, &x) &&
             GetFileInformationByHandle((HANDLE)_get_osfhandle(fileno(f)), &y);
    printf("%d same=%d size=%d dir=%d\n", ok,
           x.dwVolumeSerialNumber == y.dwVolumeSerialNumber && x.nFileIndexHigh == y.nFileIndexHigh &&
               x.nFileIndexLow == y.nFileIndexLow,
           x.nFileSizeLow == (DWORD)a.st_size, (x.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0);
    printf("%d\n", CloseHandle(h) != 0);
    h = CreateFileA("no such file", 0, FILE_SHARE_READ, NULL, OPEN_EXISTING,
                    FILE_FLAG_BACKUP_SEMANTICS, NULL);
    printf("%d\n", h == INVALID_HANDLE_VALUE);
#endif
    fclose(f);
    return 0;
}
