// Runtime support auto-linked into the native-link path.
//
// Embedded into the badc binary at build time via
// `src/runtime/mod.rs::EMBEDDED_RUNTIME` (mirrors the
// `embedded_headers` registry) and compiled + linked alongside the
// user's translation units.
//
// The driver defines `__BADC_C5_START__` when the image writer emits an
// entry stub (hosted executables only; native / EFI subsystems,
// freestanding images and shared libraries leave it undefined:
// `environ` belongs to the host process, not a library that imports it).

#ifdef __BADC_C5_START__

// The entry symbol `__c5_entry` calls. The driver defines it as
// `__badc_entry`, which the link binds to the image's entry: `main`, or the
// function `#pragma entrypoint(<name>)` / `--entry=<name>` names. The
// signature is selected by the GUI / wide gating below.
#ifndef __BADC_ENTRY__
#define __BADC_ENTRY__ main
#endif

// POSIX `environ` -- the single canonical slot for a hosted image.
// Bundled headers (`<unistd.h>`, `<stdlib.h>`) declare it as
// `extern char **environ;` so each TU references this one definition
// rather than contributing a tentative def of its own. Coalescing
// tentative defs into a SHN_COMMON slot is a separate TODO; until
// that lands, hosting the definition here side-steps the
// multiple-definition collision.
//
// macOS binds `environ` as a GOT data import to libSystem's `_environ`
// (see <unistd.h>) and Windows binds `environ` / `_environ` /
// `_wenviron` to msvcrt's live vectors (see <stdlib.h>), so on both
// the symbols must stay undefined here for references to route
// through the import rather than a local cell nothing populates.
#if !defined(__APPLE__) && !defined(_WIN32)
char **environ;
#endif

#ifdef __wasi__
// WASI Preview 1 command startup (`_start`). Runs constructors, populates
// `argc`/`argv` and `environ` via WASI imports, calls `__BADC_ENTRY__`
// (default `main`), and routes the return value through `exit()` so atexit
// handlers and stdio flushes run before `proc_exit`.
#ifdef __wasm64__
extern int __wasi_args_sizes_get_raw(unsigned int argc_ptr, unsigned int argv_buf_size_ptr)
    __attribute__((import_module("wasi_snapshot_preview1"), import_name("args_sizes_get")));
extern int __wasi_args_get_raw(unsigned int argv_ptr, unsigned int argv_buf_ptr)
    __attribute__((import_module("wasi_snapshot_preview1"), import_name("args_get")));
extern int __wasi_environ_sizes_get_raw(unsigned int envc_ptr, unsigned int env_buf_size_ptr)
    __attribute__((import_module("wasi_snapshot_preview1"), import_name("environ_sizes_get")));
extern int __wasi_environ_get_raw(unsigned int envp_ptr, unsigned int env_buf_ptr)
    __attribute__((import_module("wasi_snapshot_preview1"), import_name("environ_get")));
#else
extern int __wasi_args_sizes_get(unsigned long *argc, unsigned long *argv_buf_size)
    __attribute__((import_module("wasi_snapshot_preview1"), import_name("args_sizes_get")));
extern int __wasi_args_get(char **argv, char *argv_buf)
    __attribute__((import_module("wasi_snapshot_preview1"), import_name("args_get")));
extern int __wasi_environ_sizes_get(unsigned long *envc, unsigned long *env_buf_size)
    __attribute__((import_module("wasi_snapshot_preview1"), import_name("environ_sizes_get")));
extern int __wasi_environ_get(char **envp, char *env_buf)
    __attribute__((import_module("wasi_snapshot_preview1"), import_name("environ_get")));
#endif

extern void __wasm_call_ctors(void);
extern void *malloc(unsigned long size);
extern void free(void *ptr);
extern void exit(int status);
extern int __BADC_ENTRY__(int argc, char **argv, char **envp);

static char *__wasi_empty_vec[1] = {0};

__attribute__((export_name("_start")))
void _start(void) {
    unsigned int argc = 0;
    unsigned int argv_buf_size = 0;
    unsigned int envc = 0;
    unsigned int env_buf_size = 0;
    char **argv = __wasi_empty_vec;
    char **envp = __wasi_empty_vec;

#ifdef __wasm64__
    if (__wasi_environ_sizes_get_raw((unsigned int)(unsigned long)&envc,
                                     (unsigned int)(unsigned long)&env_buf_size) == 0 && envc > 0) {
        unsigned int *ev32 = (unsigned int *)malloc((unsigned long)envc * sizeof(unsigned int));
        char **ev = (char **)malloc(((unsigned long)envc + 1UL) * sizeof(char *));
        char *ebuf = (char *)malloc(env_buf_size ? (unsigned long)env_buf_size : 1UL);
        if (ev32 && ev && ebuf &&
            __wasi_environ_get_raw((unsigned int)(unsigned long)ev32,
                                   (unsigned int)(unsigned long)ebuf) == 0) {
            for (unsigned int i = 0; i < envc; i++) {
                ev[i] = (char *)(unsigned long)ev32[i];
            }
            ev[envc] = 0;
            envp = ev;
        }
        free(ev32);
    }
    environ = envp;

    if (__wasi_args_sizes_get_raw((unsigned int)(unsigned long)&argc,
                                  (unsigned int)(unsigned long)&argv_buf_size) == 0 && argc > 0) {
        unsigned int *av32 = (unsigned int *)malloc((unsigned long)argc * sizeof(unsigned int));
        char **av = (char **)malloc(((unsigned long)argc + 1UL) * sizeof(char *));
        char *abuf = (char *)malloc(argv_buf_size ? (unsigned long)argv_buf_size : 1UL);
        if (av32 && av && abuf &&
            __wasi_args_get_raw((unsigned int)(unsigned long)av32,
                                (unsigned int)(unsigned long)abuf) == 0) {
            for (unsigned int i = 0; i < argc; i++) {
                av[i] = (char *)(unsigned long)av32[i];
            }
            av[argc] = 0;
            argv = av;
        } else {
            argc = 0;
        }
        free(av32);
    }
#else
    unsigned long lenvc = 0, lenv_buf = 0, largc = 0, largv_buf = 0;
    if (__wasi_environ_sizes_get(&lenvc, &lenv_buf) == 0 && lenvc > 0) {
        char **ev = (char **)malloc((lenvc + 1) * sizeof(char *));
        char *ebuf = (char *)malloc(lenv_buf ? lenv_buf : 1);
        if (ev && ebuf && __wasi_environ_get(ev, ebuf) == 0) {
            ev[lenvc] = 0;
            envp = ev;
        }
    }
    environ = envp;

    if (__wasi_args_sizes_get(&largc, &largv_buf) == 0 && largc > 0) {
        char **av = (char **)malloc((largc + 1) * sizeof(char *));
        char *abuf = (char *)malloc(largv_buf ? largv_buf : 1);
        if (av && abuf && __wasi_args_get(av, abuf) == 0) {
            av[largc] = 0;
            argv = av;
            argc = (unsigned int)largc;
        }
    }
#endif

    __wasm_call_ctors();
    exit(__BADC_ENTRY__((int)argc, argv, envp));
}
#else

// `__c5_exit` runs libc's `exit` so the atexit chain (including the
// stdio flush) executes before the kernel reaps the process. The
// per-OS dylib name mirrors `<stdlib.h>`'s convention.
#ifdef __APPLE__
#pragma dylib(libc, "/usr/lib/libSystem.B.dylib")
#pragma binding(libc::exit, "_exit")
#elif defined(__linux__)
#pragma dylib(libc, "libc.so.6")
#pragma binding(libc::exit, "exit")
#elif defined(_WIN32) && !defined(__BADC_WIN_UCRT__)
#pragma dylib(libc, "msvcrt.dll")
#pragma binding(libc::exit, "exit")
#endif

// `__BADC_WIN_UCRT__`: the link's own libraries supply the UCRT, whose
// startup interface the names below resolve through, as the VC startup
// code calls it; msvcrt.dll is not loaded beside it.
extern void exit(int);

void __c5_exit(int rc) {
    exit(rc);
}

// Constructors / destructors (`__attribute__((constructor))` /
// `((destructor))`). badc's linker lays out two arrays of function
// pointers in the image and defines the boundary symbols below; the
// entry (`__c5_entry`) walks `__init_array` forward before the program
// entry. Destructors run in reverse on exit through the platform atexit
// chain, so they fire on both a return from the entry and a direct
// `exit()`; on Linux the loader runs them from there, as `DT_FINI_ARRAY`
// names the array. An object linked by a system toolchain instead carries
// a real `.init_array` the platform C library runs, so both link paths
// execute the same functions.
typedef void (*__c5_init_fn)(void);
extern __c5_init_fn __init_array_start[];
extern __c5_init_fn __init_array_end[];

#if !defined(__linux__)
extern __c5_init_fn __fini_array_start[];
extern __c5_init_fn __fini_array_end[];

// Run destructors in reverse registration order.
static void __c5_run_fini_array(void) {
    __c5_init_fn *fn = __fini_array_end;
    while (fn != __fini_array_start) {
        fn--;
        (*fn)();
    }
}
#endif

#if defined(_WIN32) && defined(__BADC_WIN_UCRT__)
// The UCRT keeps the program's table behind `_crt_atexit`; its `exit` runs
// it. The UCRT exports no `atexit`: the VC startup library defines it over
// `_crt_atexit` for a program, as here, unless another input does.
extern int _crt_atexit(void (*)(void));
static void __c5_register_fini(void) {
    _crt_atexit(__c5_run_fini_array);
}

__attribute__((weak)) int atexit(void (*fn)(void)) {
    return _crt_atexit(fn);
}
#elif defined(_WIN32)
// msvcrt exports `atexit` directly, taking a `void (*)(void)` handler.
#pragma binding(libc::atexit, "atexit")
extern int atexit(void (*)(void));
static void __c5_register_fini(void) {
    atexit(__c5_run_fini_array);
}
#elif defined(__APPLE__)
// libSystem spells the exit chain `_atexit`, taking a `void (*)(void)`.
#pragma binding(libc::atexit, "_atexit")
extern int atexit(void (*)(void));
static void __c5_register_fini(void) {
    atexit(__c5_run_fini_array);
}
#endif

void __c5_run_init_array(void) {
#if !defined(__linux__)
    // Register destructors before running constructors so a handler a
    // constructor installs with atexit() runs before the static
    // destructors -- the ordering a C library gives.
    if (__fini_array_end != __fini_array_start) {
        __c5_register_fini();
    }
#endif
    __c5_init_fn *fn;
    for (fn = __init_array_start; fn != __init_array_end; fn++) {
        (*fn)();
    }
}

#ifdef __linux__
// Linux process entry. The image writer's entry adapter hands control
// here with the initial stack pointer in the first argument, the entry's
// offset from the image base in the second, and in the third the function
// the loader asks the program to run at exit (System V AMD64 3.4.1). The
// kernel process-startup layout puts argc at sp[0] and argv at sp+1.
// `__libc_start_main` registers the loader's function, which runs the
// destructors of the image and of its libraries, prepares the main thread
// for `pthread_exit` and cancellation, runs the constructors, and passes
// main's result to `exit`.
extern int __BADC_ENTRY__(int argc, char **argv, char **envp);
#pragma binding(libc::__libc_start_main, "__libc_start_main")
extern int __libc_start_main(int (*entry)(int, char **, char **), int argc, char **argv,
                             void (*init)(void), void (*fini)(void), void (*loader_exit)(void),
                             void *stack_end);

void __c5_entry(void *sp, long image_off, void (*loader_exit)(void)) {
    (void)image_off;
    long *frame = (long *)sp;
    int argc = (int)frame[0];
    char **argv = (char **)(frame + 1);
    // The kernel lays the environment vector right after argv's NULL
    // terminator, so envp is `&argv[argc + 1]`. crt startup publishes it
    // through `environ` (POSIX 8.3) and passes it as main's third
    // argument (C17 J.5.1).
    char **envp = argv + argc + 1;
    environ = envp;
    __libc_start_main(__BADC_ENTRY__, argc, argv, __c5_run_init_array, 0, loader_exit, sp);
}
#endif

#ifdef __APPLE__
// macOS process entry. dyld enters through `LC_MAIN`, calling this like
// the program main -- `int (int argc, char **argv, char **envp, char
// **apple)` -- and passes the return value to `exit()`, so the atexit
// chain (destructors + stdio flush) runs without an explicit `__c5_exit`.
// The Mach-O writer points `LC_MAIN` at `__c5_entry` when it is linked
// (see mach_o::write); a bare single-TU image with no runtime keeps
// `LC_MAIN` on `main`. `environ` is a libSystem GOT import here, so it
// needs no startup assignment.
extern int __BADC_ENTRY__(int argc, char **argv, char **envp, char **apple);

int __c5_entry(int argc, char **argv, char **envp, char **apple) {
    __c5_run_init_array();
    return __BADC_ENTRY__(argc, argv, envp, apple);
}
#endif

#ifdef _WIN32
// Windows process startup. The Windows entry ABI is not the SysV
// stack layout, so the adapter's `sp` / `image_off` are ignored; argv
// comes from the CRT instead. `__c5_*` argv helpers own the
// CRT-specific call shape so the writer only references the names.
// The entry shape follows the entry symbol, not the PE subsystem:
// `__BADC_WIN_WINMAIN__` selects the `WinMain` shape, `__BADC_WIN_WIDE__`
// the `wmain` shape, otherwise `main` with argc/argv. A GUI-subsystem
// program with a plain `main` therefore still receives argc/argv.
//   `nShowCmd` is `SW_SHOWNORMAL` (1), not `SW_SHOWDEFAULT` (10);
// `SW_SHOWDEFAULT` defers to `STARTUPINFOA::wShowWindow`, which is
// `SW_HIDE` when a parent left it zero without `STARTF_USESHOWWINDOW`.
// `__BADC_WIN_VCRT__`: the link names the static VC runtime (libvcruntime),
// whose per-thread state a C++ throw reads. Its initialization runs first
// and its uninitialization last, as the VC startup code orders them; a
// failed initialization fails fast, as there.
#ifdef __BADC_WIN_VCRT__
extern _Bool __vcrt_initialize(void);
extern _Bool __vcrt_uninitialize(_Bool terminating);
extern int atexit(void (*)(void));

static void __c5_vcrt_uninitialize(void) {
    __vcrt_uninitialize(0);
}

static void __c5_vcrt_startup(void) {
    if (!__vcrt_initialize())
        __fastfail(7);
    atexit(__c5_vcrt_uninitialize);
}
#else
static void __c5_vcrt_startup(void) {}
#endif

#ifdef __BADC_WIN_UCRT__
// The application type (`_crt_gui_app` for the WinMain shape, else
// `_crt_console_app`), then the unexpanded argument vector and the
// environment in the entry's character width.
extern void _set_app_type(int);
extern int _configure_narrow_argv(int);

// The module's printf and scanf options, which the UCRT headers' inline
// functions read from the same storage: one definition of each survives
// the link. The VC startup code sets the legacy wide specifiers (`%s` of a
// wide format is a wide string) and, for printf, standard rounding, as
// measured with VC 14.44 and 14.52.
__declspec(noinline) __inline unsigned long long *__local_stdio_printf_options(void) {
    static unsigned long long __options;
    return &__options;
}

__declspec(noinline) __inline unsigned long long *__local_stdio_scanf_options(void) {
    static unsigned long long __options;
    return &__options;
}
extern int _configure_wide_argv(int);
extern int _initialize_narrow_environment(void);
extern int _initialize_wide_environment(void);

static void __c5_crt_startup(void) {
    __c5_vcrt_startup();
    *__local_stdio_printf_options() |= 4 | 32;
    *__local_stdio_scanf_options() |= 2;
#ifdef __BADC_WIN_WINMAIN__
    _set_app_type(2);
#else
    _set_app_type(1);
#endif
#ifdef __BADC_WIN_WIDE__
    _configure_wide_argv(1);
    _initialize_wide_environment();
#else
    _configure_narrow_argv(1);
    _initialize_narrow_environment();
#endif
}
#else
// C17 7.21.3p7: stderr as initially opened is not fully buffered. msvcrt.dll
// gives its stderr, the third FILE of its `_iob` array, a full buffer when it
// is not a console, where the UCRT does not.
#include <stdio.h>

static void __c5_crt_startup(void) {
    __c5_vcrt_startup();
    setvbuf(&__iob_func()[2], 0, _IONBF, 0);
}
#endif

#ifdef __BADC_WIN_WINMAIN__

// WinMain / wWinMain: (hInstance, hPrevInstance, lpCmdLine, nShowCmd).
// `__BADC_WIN_WIDE__` selects the wide `wWinMain` (LPWSTR command line).
#pragma dylib(kernel32, "kernel32.dll")
#pragma binding(kernel32::GetModuleHandleA, "GetModuleHandleA")

extern void *GetModuleHandleA(void *module_name);

void *__c5_getmodulehandle(void) {
    return GetModuleHandleA(0);
}

#ifdef __BADC_WIN_WIDE__
#pragma binding(kernel32::GetCommandLineW, "GetCommandLineW")
extern unsigned short *GetCommandLineW(void);
extern int __BADC_ENTRY__(void *instance, void *prev_instance,
                          unsigned short *cmd_line, int show_cmd);

// `lpCmdLine` is the command line past the program name, as cl's CRT
// passes it: the first token, quoted spans included, then its blanks.
unsigned short *__c5_getcommandlinew(void) {
    unsigned short *p = GetCommandLineW();
    int quoted = 0;
    while (*p > ' ' || (*p && quoted)) {
        if (*p == '"')
            quoted = !quoted;
        ++p;
    }
    while (*p && *p <= ' ')
        ++p;
    return p;
}

void __c5_entry(void *sp, long image_off) {
    (void)sp;
    (void)image_off;
    __c5_crt_startup();
    __c5_run_init_array();
    __c5_exit(__BADC_ENTRY__(__c5_getmodulehandle(), 0, __c5_getcommandlinew(), 1));
}
#else
#pragma binding(kernel32::GetCommandLineA, "GetCommandLineA")
extern char *GetCommandLineA(void);
extern int __BADC_ENTRY__(void *instance, void *prev_instance,
                          char *cmd_line, int show_cmd);

// `lpCmdLine` is the command line past the program name, as cl's CRT
// passes it: the first token, quoted spans included, then its blanks.
char *__c5_getcommandline(void) {
    unsigned char *p = (unsigned char *)GetCommandLineA();
    int quoted = 0;
    while (*p > ' ' || (*p && quoted)) {
        if (*p == '"')
            quoted = !quoted;
        ++p;
    }
    while (*p && *p <= ' ')
        ++p;
    return (char *)p;
}

void __c5_entry(void *sp, long image_off) {
    (void)sp;
    (void)image_off;
    __c5_crt_startup();
    __c5_run_init_array();
    __c5_exit(__BADC_ENTRY__(__c5_getmodulehandle(), 0, __c5_getcommandline(), 1));
}
#endif

#else

#ifdef __BADC_WIN_UCRT__
// The UCRT holds the vectors `__c5_crt_startup` configured.
extern int *__p___argc(void);
extern char ***__p___argv(void);
extern unsigned short ***__p___wargv(void);
extern char ***__p__environ(void);
extern unsigned short ***__p__wenviron(void);

void __c5_getmainargs(int *argc, char ***argv, char ***envp) {
    *argc = *__p___argc();
    *argv = *__p___argv();
    *envp = *__p__environ();
}

void __c5_wgetmainargs(int *argc, unsigned short ***argv, unsigned short ***envp) {
    *argc = *__p___argc();
    *argv = *__p___wargv();
    *envp = *__p__wenviron();
}
#else
// `__getmainargs` / `__wgetmainargs` populate argc/argv through
// out-pointers. The fifth argument is a `_startupinfo` (`int
// newmode`); zero requests the default.
#pragma binding(libc::__getmainargs, "__getmainargs")
#pragma binding(libc::__wgetmainargs, "__wgetmainargs")

extern int __getmainargs(int *argc, char ***argv, char ***envp,
                         int do_wildcard, void *startup_info);
extern int __wgetmainargs(int *argc, unsigned short ***argv,
                          unsigned short ***envp, int do_wildcard,
                          void *startup_info);

void __c5_getmainargs(int *argc, char ***argv, char ***envp) {
    int startup_info = 0;
    __getmainargs(argc, argv, envp, 0, &startup_info);
}

void __c5_wgetmainargs(int *argc, unsigned short ***argv, unsigned short ***envp) {
    int startup_info = 0;
    __wgetmainargs(argc, argv, envp, 0, &startup_info);
}
#endif

#ifdef __BADC_WIN_WIDE__
extern int __BADC_ENTRY__(int argc, unsigned short **argv, unsigned short **envp);

void __c5_entry(void *sp, long image_off) {
    (void)sp;
    (void)image_off;
    int argc;
    unsigned short **argv;
    unsigned short **envp;
    __c5_crt_startup();
    __c5_wgetmainargs(&argc, &argv, &envp);
    __c5_run_init_array();
    __c5_exit(__BADC_ENTRY__(argc, argv, envp));
}
#else
extern int __BADC_ENTRY__(int argc, char **argv, char **envp);

void __c5_entry(void *sp, long image_off) {
    (void)sp;
    (void)image_off;
    int argc;
    char **argv;
    char **envp;
    __c5_crt_startup();
    __c5_getmainargs(&argc, &argv, &envp);
    __c5_run_init_array();
    __c5_exit(__BADC_ENTRY__(argc, argv, envp));
}
#endif

#endif
#endif
#endif /* !__wasi__ */

#endif

// Unloading a Linux shared library runs the handlers registered under its
// `__dso_handle` (Itanium C++ ABI 3.3.5), from `.fini_array` as crtbeginS.o
// does; linked first, the entry runs after the destructors of no priority.
#if defined(__BADC_SHARED__) && defined(__linux__)

#include <stdlib.h>

extern void *__dso_handle;

__attribute__((destructor)) static void __c5_finalize(void) {
    __cxa_finalize(&__dso_handle);
}

#endif
