/* wctype, wctrans, towctrans and iswblank, which msvcrt.dll does not
   export, classify and map as its iswctype, towupper and towlower do in the
   locale its setlocale selects, with the UCRT's class masks and mapping
   values. The exit code is the line of the first mismatch. Elsewhere the
   program exits 0. */

#ifdef _WIN32
#include <ctype.h>
#include <locale.h>
#include <wctype.h>

#define CHECK(c) \
    if (!(c)) \
        return __LINE__

int main(void) {
    CHECK(wctype("alpha") == _ALPHA && wctype("print") == (_BLANK | _PUNCT | _ALPHA | _DIGIT));
    CHECK(wctype("xdigit") == _HEX && wctype("Alpha") == 0);
    CHECK(iswctype(L'7', wctype("alnum")) && !iswctype(L'!', wctype("alnum")));
    CHECK(iswblank(L'\t') && iswblank(L' ') && !iswblank(L'\n') && !iswblank(L'a'));
    wctrans_t up = wctrans("toupper"), low = wctrans("tolower");
    CHECK(up == 1 && low == 2 && wctrans("totitle") == 0);
    CHECK(towctrans(L'a', up) == L'A' && towctrans(L'A', low) == L'a');
    CHECK(setlocale(LC_ALL, ".1252"));
    for (wint_t c = 0; c < 0x800; c++) {
        CHECK(towctrans(c, up) == towupper(c) && towctrans(c, low) == towlower(c));
        CHECK(!iswblank(c) == !(c == L'\t' || iswctype(c, _BLANK)));
    }
    CHECK(towctrans(0xE9, up) == 0xC9);
    return 0;
}
#else
int main(void) {
    return 0;
}
#endif
