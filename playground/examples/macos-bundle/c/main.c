/* macOS AArch64 Loadable Bundle (.bundle, Mach-O MH_BUNDLE for dlopen) */
#include <stdint.h>

uint32_t bundle_api_version(void) {
    return 1;
}

int64_t bundle_transform(int64_t x, int64_t scale) {
    return x * scale + 1;
}
