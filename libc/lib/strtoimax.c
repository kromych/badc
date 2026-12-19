// External definitions of <inttypes.h>'s strtoimax and strtoumax, from the
// bodies the header inlines, for a reference that never saw the header (C17
// 7.1.4p2). The native-link driver offers the file like an archive member.

#define __BADC_STRTOIMAX_FN
#include <inttypes.h>
