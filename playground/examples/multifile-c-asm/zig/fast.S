/* Preprocessed assembly (.S): builds for Linux, macOS, and Windows (x86-64 & AArch64)! */
#if defined(__APPLE__)
#  define SYM(x) _##x
#else
#  define SYM(x) x
#endif

.text
.globl SYM(add_scaled)
SYM(add_scaled):
#if defined(__x86_64__)
#  if defined(_WIN32)
    /* Windows x64 ABI: rcx = base, rdx = index */
    leaq (%rcx, %rdx, 4), %rax
#  else
    /* System V x86-64 ABI: rdi = base, rsi = index */
    leaq (%rdi, %rsi, 4), %rax
#  endif
    ret
#elif defined(__aarch64__)
    /* AAPCS64 / ARM64: x0 = base, x1 = index */
    add x0, x0, x1, lsl #2
    ret
#endif
