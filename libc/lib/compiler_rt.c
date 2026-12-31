// Compiler runtime helpers provided on demand, mirroring the subset of
// libgcc / compiler-rt that badc-emitted code never needs but objects from
// other toolchains reference. The native-link driver pulls this object into
// the link only when one of its symbols is left undefined, so a pure-badc
// image carries none of it.
//
// AArch64 outline atomics (GCC `-moutline-atomics`, the default on many
// aarch64 toolchains): instead of emitting an LSE instruction or an LL/SC
// loop inline, the compiler calls `__aarch64_<op><size>_<order>`. Each helper
// here wraps the corresponding atomic builtin. gcc and clang emit the call as
// an ordinary AAPCS64 call, so a helper may use any caller-saved register.
//
// `__atomic_*` memory-order arguments (C11 / GCC): 0 relaxed, 2 acquire,
// 3 release, 4 acq_rel. A compare-exchange failure order drops the release
// side (0 for relaxed/release, 2 for acquire/acq_rel).
//
// Windows stack probes: `__chkstk` (MSVC, clang) and `___chkstk_ms` (mingw-w64)
// touch each page of a frame larger than one, the size in rax on x86-64 with
// rsp and every register but the flags kept; arm64's `__chkstk` takes it in
// 16-byte units in x15 and may clobber x16 and x17.
//
// glibc non-shared wrappers: glibc keeps a few entry points only in the
// static `libc_nonshared.a` (atexit, at_quick_exit, pthread_atfork), each a
// thin wrapper over a symbol that IS in the shared `libc.so`. Providing them
// here lets badc self-link a glibc program against the shared library alone,
// with no host static archive. The stack-protector members of that archive
// are in `stack_protector.c`, so a protected image does not carry these.

#ifdef __aarch64__

typedef unsigned char __bcrt_u8;
typedef unsigned short __bcrt_u16;
typedef unsigned int __bcrt_u32;
// `long` is 4 bytes on Windows LLP64, which would give every `*8_*`
// helper a 4-byte operand; `long long` is 8 on every target.
typedef unsigned long long __bcrt_u64;

#define BCRT_LDADD(sz, T, ord, mo) \
    T __aarch64_ldadd##sz##_##ord(T v, T *p) { return __atomic_fetch_add(p, v, mo); }
#define BCRT_LDCLR(sz, T, ord, mo) \
    T __aarch64_ldclr##sz##_##ord(T v, T *p) { return __atomic_fetch_and(p, ~v, mo); }
#define BCRT_LDEOR(sz, T, ord, mo) \
    T __aarch64_ldeor##sz##_##ord(T v, T *p) { return __atomic_fetch_xor(p, v, mo); }
#define BCRT_LDSET(sz, T, ord, mo) \
    T __aarch64_ldset##sz##_##ord(T v, T *p) { return __atomic_fetch_or(p, v, mo); }
#define BCRT_SWP(sz, T, ord, mo) \
    T __aarch64_swp##sz##_##ord(T v, T *p) { return __atomic_exchange_n(p, v, mo); }
#define BCRT_CAS(sz, T, ord, mo, fmo)                              \
    T __aarch64_cas##sz##_##ord(T c, T n, T *p) {                  \
        __atomic_compare_exchange_n(p, &c, n, 0, mo, fmo);         \
        return c;                                                  \
    }

#define BCRT_SIZES(MAC, ord, mo) \
    MAC(1, __bcrt_u8, ord, mo)   \
    MAC(2, __bcrt_u16, ord, mo)  \
    MAC(4, __bcrt_u32, ord, mo)  \
    MAC(8, __bcrt_u64, ord, mo)

#define BCRT_ORDERS(MAC)      \
    BCRT_SIZES(MAC, relax, 0) \
    BCRT_SIZES(MAC, acq, 2)   \
    BCRT_SIZES(MAC, rel, 3)   \
    BCRT_SIZES(MAC, acq_rel, 4)

BCRT_ORDERS(BCRT_LDADD)
BCRT_ORDERS(BCRT_LDCLR)
BCRT_ORDERS(BCRT_LDEOR)
BCRT_ORDERS(BCRT_LDSET)
BCRT_ORDERS(BCRT_SWP)

#define BCRT_CAS_SIZES(ord, mo, fmo) \
    BCRT_CAS(1, __bcrt_u8, ord, mo, fmo)   \
    BCRT_CAS(2, __bcrt_u16, ord, mo, fmo)  \
    BCRT_CAS(4, __bcrt_u32, ord, mo, fmo)  \
    BCRT_CAS(8, __bcrt_u64, ord, mo, fmo)

BCRT_CAS_SIZES(relax, 0, 0)
BCRT_CAS_SIZES(acq, 2, 2)
BCRT_CAS_SIZES(rel, 3, 0)
BCRT_CAS_SIZES(acq_rel, 4, 2)

#endif // __aarch64__

#if (defined(_WIN32) || defined(__UEFI__)) && defined(__x86_64__)

__asm__(".text\n"
        ".globl __chkstk\n"
        ".globl ___chkstk_ms\n"
        "__chkstk:\n"
        "___chkstk_ms:\n"
        "  pushq %rcx\n"
        "  pushq %rax\n"
        "  leaq 24(%rsp), %rcx\n"
        "  cmpq $0x1000, %rax\n"
        "  jb 2f\n"
        "1:\n"
        "  subq $0x1000, %rcx\n"
        "  orq $0, (%rcx)\n"
        "  subq $0x1000, %rax\n"
        "  cmpq $0x1000, %rax\n"
        "  ja 1b\n"
        "2:\n"
        "  subq %rax, %rcx\n"
        "  orq $0, (%rcx)\n"
        "  popq %rax\n"
        "  popq %rcx\n"
        "  ret\n");

#endif // (_WIN32 || __UEFI__) && __x86_64__

#if (defined(_WIN32) || defined(__UEFI__)) && defined(__aarch64__)

__asm__(".text\n"
        ".globl __chkstk\n"
        "__chkstk:\n"
        "  lsl x16, x15, #4\n"
        "  mov x17, sp\n"
        "1:\n"
        "  sub x17, x17, #4096\n"
        "  subs x16, x16, #4096\n"
        "  ldr xzr, [x17]\n"
        "  b.gt 1b\n"
        "  ret\n");

#endif // (_WIN32 || __UEFI__) && __aarch64__

#if defined(__UEFI__) || (defined(_WIN32) && defined(__BADC_EFI__))

// The language handler a `__try` scope table names. A UEFI image runs under
// no exception dispatcher that calls it, and imports nothing; it continues
// the search (ExceptionContinueSearch).
int __C_specific_handler(void *record, void *frame, void *context, void *dispatch) {
    (void)record, (void)frame, (void)context, (void)dispatch;
    return 1;
}

#endif // __UEFI__ || (_WIN32 && __BADC_EFI__)

#ifdef __linux__

// The shared-library entry points behind the libc_nonshared.a wrappers, bound
// as libc imports so they resolve through the dynamic loader like any other
// libc call rather than needing a link-time definition.
#pragma dylib(libc, "libc.so.6")
#pragma binding(libc::__cxa_atexit, "__cxa_atexit")
extern int __cxa_atexit(void (*func)(void *), void *arg, void *dso);
#pragma binding(libc::__cxa_at_quick_exit, "__cxa_at_quick_exit")
extern int __cxa_at_quick_exit(void (*func)(void *), void *dso);
#pragma binding(libc::__register_atfork, "__register_atfork")
extern int __register_atfork(void (*prepare)(void), void (*parent)(void),
                             void (*child)(void), void *dso);

// As libc_nonshared.a does, a handler is registered under the image's
// `__dso_handle`.
extern void *__dso_handle;

int atexit(void (*func)(void)) {
    return __cxa_atexit((void (*)(void *))func, 0, &__dso_handle);
}

int at_quick_exit(void (*func)(void)) {
    return __cxa_at_quick_exit((void (*)(void *))func, &__dso_handle);
}

int pthread_atfork(void (*prepare)(void), void (*parent)(void),
                   void (*child)(void)) {
    return __register_atfork(prepare, parent, child, 0);
}

#endif // __linux__
