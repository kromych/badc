// The external definition of <math.h>'s frexpf on Windows, from the body the
// header inlines over frexp, for a reference that never saw the header (C17
// 7.1.4p2). The file compiles to nothing elsewhere; the native-link driver
// offers it like an archive member.

#define __BADC_FREXPF_FN
#include <math.h>
