// The function a Mach-O unit's destructor registrations call: the compiler
// lowers `__attribute__((destructor))` as Apple clang does by default
// (`-fregister-global-dtors-with-atexit`), registering each destructor with
// the exit chain after its unit's constructors of the same priority.

#ifdef __APPLE__

#include <stdlib.h>

void __c5_register_destructor(void (*destructor)(void)) {
    atexit(destructor);
}

#endif
