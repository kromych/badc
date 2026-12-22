// The hidden per-object token crtbegin.o / ld64 defines on ELF and Mach-O
// targets, passed to `__cxa_atexit` by C/C++ destructors and libc_nonshared.a.
// A member of its own, so a link that needs it pulls nothing else.

#if defined(__linux__) || defined(__APPLE__)

__attribute__((visibility("hidden"))) void *__dso_handle = &__dso_handle;

#endif
