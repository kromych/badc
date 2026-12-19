/* _getws reads a line of the C library's stdin, from where fgetwc left it,
   without its newline, and returns NULL at its end; the arm64 msvcrt.dll
   exports no _getws. Standard input is a temporary file through descriptor
   0, in text mode. The exit code is the line of the first mismatch.
   Elsewhere the program exits 0. */

#ifdef _WIN32
#include <fcntl.h>
#include <io.h>
#include <stdio.h>
#include <wchar.h>

#define CHECK(c) \
    if (!(c)) \
        return __LINE__

int main(void) {
    FILE *f = tmpfile();
    CHECK(f && fputs("ab\n\ncd", f) >= 0 && fflush(f) == 0);
    rewind(f);
    CHECK(_dup2(_fileno(f), 0) == 0 && _setmode(0, _O_TEXT) != -1);
    CHECK(fgetwc(stdin) == L'a');
    wchar_t line[8] = L"zzzzzzz";
    CHECK(_getws(line) == line && wcscmp(line, L"b") == 0);
    CHECK(_getws(line) == line && line[0] == 0);
    CHECK(_getws(line) == line && wcscmp(line, L"cd") == 0);
    line[0] = L'z';
    CHECK(_getws(line) == NULL && line[0] == L'z');
    return 0;
}
#else
int main(void) {
    return 0;
}
#endif
