// External definitions of <stdlib.h>'s labs, llabs, div, ldiv and lldiv,
// from the bodies the header inlines, for a reference that never saw the
// header (C17 7.1.4p2). The native-link driver offers the file like an
// archive member.

#define __BADC_STDLIB_FN
#include <stdlib.h>
