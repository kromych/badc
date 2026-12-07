// A macOS loadable bundle (Mach-O MH_BUNDLE), by hand: a host dlopen()s it
// and finds the global functions with dlsym.
//   uint32_t bundle_api_version(void)
//   int64_t bundle_transform(int64_t x, int64_t scale): x * scale + 1

#if !defined(__aarch64__)
#error "bundle.S is for macOS on AArch64"
#endif

    .text
    .globl _bundle_api_version
    .globl _bundle_transform
    .p2align 2
_bundle_api_version:
    mov     w0, #1
    ret

    .p2align 2
_bundle_transform:
    mul     x0, x0, x1
    add     x0, x0, #1
    ret
