// The external definition of <stdlib.h>'s _atoflt on Windows, from the body
// the header inlines over msvcrt.dll's _atoflt_l. The file compiles to nothing
// elsewhere; the native-link driver offers it like an archive member.

#define __BADC_ATOFLT_FN
#include <stdlib.h>
