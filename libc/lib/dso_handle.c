// Hidden per-DSO identity token that GCC's crtbegin.o / crtbeginS.o supplies
// on ELF targets for glibc's libc_nonshared.a wrappers (`atexit`,
// `at_quick_exit`, `pthread_atfork`) and `__cxa_atexit` callers. Kept in its
// own on-demand archive member so pulling it in alongside `libc_nonshared.a`
// does not also pull `compiler_rt.c`'s `atexit` wrapper and collide with it.

#ifdef __linux__

__attribute__((visibility("hidden"))) void *__dso_handle = &__dso_handle;

#endif
