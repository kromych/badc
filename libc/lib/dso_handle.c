// The hidden per-object token GCC's crtbegin.o defines on ELF targets, which
// glibc's libc_nonshared.a (`atexit`, `at_quick_exit`, `pthread_atfork`)
// passes to `__cxa_atexit`. A member of its own, so a link that needs it
// pulls nothing else. On Mach-O the link defines it as the image's header
// and the JIT as the host executable's; the interpreter, which reaches no
// host memory, takes this object.

#if defined(__linux__) || (defined(__APPLE__) && defined(__BADC_INTERP__))

__attribute__((visibility("hidden"))) void *__dso_handle = &__dso_handle;

#endif
