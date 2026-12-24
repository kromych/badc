// External definitions of <wchar.h>'s fwide, mbsinit and wmem* functions and
// of wcsnlen_s on Windows, from the bodies the header inlines, for a
// reference that never saw the header (C17 7.1.4p2). The file compiles to
// nothing elsewhere; the native-link driver offers it like an archive member.

#define __BADC_WCHAR_FN
#include <wchar.h>
