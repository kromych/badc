// External definitions of <math.h>'s scalbn and scalbln, each with its
// float and long double forms, and on Windows ldexpf, from the bodies the
// header inlines over ldexp, for a reference that never saw the header (C17
// 7.1.4p2). The native-link driver offers the file like an archive member.

#define __BADC_SCALBN_FN
#include <math.h>
