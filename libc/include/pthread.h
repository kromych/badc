// pthread.h -- POSIX threads.
//
// On recent Linux C libraries pthread_create / pthread_join have been
// folded into libc; older ones still ship a separate libpthread
// but the dynamic loader auto-pulls it in for any process linking
// libc, so dlopen(NULL, RTLD_NOW) finds the symbols either way.
// macOS keeps everything in libSystem (which is what `dlopen(NULL)`
// opens by default).
//
// The thread function's `arg` parameter flows through normally:
// when a c5 function's address is taken, the codegen emits a
// per-function shuffling thunk that copies the host's first
// int-arg register (rdi / x0) into the c5 stack slot the callee
// reads from. So the standard `void *(*)(void *)` start_routine
// shape works as you'd expect; just declare the parameter and
// read it.
//
// Windows: a subset of mingw-w64's (winpthreads') surface, with its
// numbering and its thread, key, once and attribute types: threads,
// mutexes, condition variables, once controls, thread-specific data and
// creation attributes, which libc/lib/pthread_ext.c defines over kernel32.
// Cancellation, pthread_kill and the scheduling setters of a running
// thread are not declared there.

#pragma once

// `struct sched_param` for the scheduling-parameter setters,
// `struct timespec` for the timed waits and `clockid_t` for the clocks.
#include <sched.h>
#include <sys/types.h>
#include <time.h>

#ifdef __APPLE__
#pragma dylib(libc, "/usr/lib/libSystem.B.dylib")
#pragma binding(libc::pthread_create,           "_pthread_create")
#pragma binding(libc::pthread_join,             "_pthread_join")
#pragma binding(libc::pthread_exit,             "_pthread_exit")
#pragma binding(libc::pthread_detach,           "_pthread_detach")
#pragma binding(libc::pthread_self,             "_pthread_self")
#pragma binding(libc::pthread_equal,            "_pthread_equal")
#pragma binding(libc::pthread_getname_np,       "_pthread_getname_np")
#pragma binding(libc::pthread_setname_np,       "_pthread_setname_np")
#pragma binding(libc::pthread_kill,             "_pthread_kill")
#pragma binding(libc::pthread_cancel,           "_pthread_cancel")
#pragma binding(libc::pthread_setschedparam,    "_pthread_setschedparam")
#pragma binding(libc::pthread_getschedparam,    "_pthread_getschedparam")
#pragma binding(libc::pthread_threadid_np,      "_pthread_threadid_np")
#pragma binding(libc::pthread_get_stackaddr_np, "_pthread_get_stackaddr_np")
#pragma binding(libc::pthread_get_stacksize_np, "_pthread_get_stacksize_np")
#pragma binding(libc::pthread_cond_timedwait_relative_np, "_pthread_cond_timedwait_relative_np")
#pragma binding(libc::pthread_mutex_init,       "_pthread_mutex_init")
#pragma binding(libc::pthread_mutex_lock,       "_pthread_mutex_lock")
#pragma binding(libc::pthread_mutex_trylock,    "_pthread_mutex_trylock")
#pragma binding(libc::pthread_mutex_unlock,     "_pthread_mutex_unlock")
#pragma binding(libc::pthread_mutex_destroy,    "_pthread_mutex_destroy")
#pragma binding(libc::pthread_mutexattr_init,   "_pthread_mutexattr_init")
#pragma binding(libc::pthread_mutexattr_settype,"_pthread_mutexattr_settype")
#pragma binding(libc::pthread_mutexattr_destroy,"_pthread_mutexattr_destroy")
#pragma binding(libc::pthread_cond_init,        "_pthread_cond_init")
#pragma binding(libc::pthread_cond_destroy,     "_pthread_cond_destroy")
#pragma binding(libc::pthread_cond_wait,        "_pthread_cond_wait")
#pragma binding(libc::pthread_cond_timedwait,   "_pthread_cond_timedwait")
#pragma binding(libc::pthread_cond_signal,      "_pthread_cond_signal")
#pragma binding(libc::pthread_cond_broadcast,   "_pthread_cond_broadcast")
#pragma binding(libc::pthread_attr_init,        "_pthread_attr_init")
#pragma binding(libc::pthread_attr_destroy,     "_pthread_attr_destroy")
#pragma binding(libc::pthread_attr_getguardsize, "_pthread_attr_getguardsize")
#pragma binding(libc::pthread_attr_getstack,    "_pthread_attr_getstack")
#pragma binding(libc::pthread_attr_setdetachstate, "_pthread_attr_setdetachstate")
#pragma binding(libc::pthread_attr_setstacksize, "_pthread_attr_setstacksize")
#pragma binding(libc::pthread_attr_setscope,    "_pthread_attr_setscope")
#pragma binding(libc::pthread_attr_setschedpolicy, "_pthread_attr_setschedpolicy")
#pragma binding(libc::pthread_attr_setschedparam, "_pthread_attr_setschedparam")
#pragma binding(libc::pthread_attr_getschedparam, "_pthread_attr_getschedparam")
#pragma binding(libc::pthread_attr_setinheritsched, "_pthread_attr_setinheritsched")
#pragma binding(libc::pthread_atfork,           "_pthread_atfork")
#pragma binding(libc::pthread_key_create,       "_pthread_key_create")
#pragma binding(libc::pthread_key_delete,       "_pthread_key_delete")
#pragma binding(libc::pthread_setspecific,      "_pthread_setspecific")
#pragma binding(libc::pthread_getspecific,      "_pthread_getspecific")
#pragma binding(libc::pthread_once,             "_pthread_once")
#pragma binding(libc::pthread_attr_getdetachstate,      "_pthread_attr_getdetachstate")
#pragma binding(libc::pthread_attr_getinheritsched,     "_pthread_attr_getinheritsched")
#pragma binding(libc::pthread_attr_getschedpolicy,      "_pthread_attr_getschedpolicy")
#pragma binding(libc::pthread_attr_getscope,            "_pthread_attr_getscope")
#pragma binding(libc::pthread_attr_getstacksize,        "_pthread_attr_getstacksize")
#pragma binding(libc::pthread_attr_setguardsize,        "_pthread_attr_setguardsize")
#pragma binding(libc::pthread_attr_setstack,            "_pthread_attr_setstack")
#pragma binding(libc::pthread_condattr_getpshared,      "_pthread_condattr_getpshared")
#pragma binding(libc::pthread_condattr_setpshared,      "_pthread_condattr_setpshared")
#pragma binding(libc::pthread_getconcurrency,           "_pthread_getconcurrency")
#pragma binding(libc::pthread_setconcurrency,           "_pthread_setconcurrency")
#pragma binding(libc::pthread_mutex_getprioceiling,     "_pthread_mutex_getprioceiling")
#pragma binding(libc::pthread_mutex_setprioceiling,     "_pthread_mutex_setprioceiling")
#pragma binding(libc::pthread_mutexattr_getprioceiling, "_pthread_mutexattr_getprioceiling")
#pragma binding(libc::pthread_mutexattr_getprotocol,    "_pthread_mutexattr_getprotocol")
#pragma binding(libc::pthread_mutexattr_getpshared,     "_pthread_mutexattr_getpshared")
#pragma binding(libc::pthread_mutexattr_gettype,        "_pthread_mutexattr_gettype")
#pragma binding(libc::pthread_mutexattr_setprioceiling, "_pthread_mutexattr_setprioceiling")
#pragma binding(libc::pthread_mutexattr_setprotocol,    "_pthread_mutexattr_setprotocol")
#pragma binding(libc::pthread_mutexattr_setpshared,     "_pthread_mutexattr_setpshared")
#pragma binding(libc::pthread_rwlock_init,              "_pthread_rwlock_init")
#pragma binding(libc::pthread_rwlock_destroy,           "_pthread_rwlock_destroy")
#pragma binding(libc::pthread_rwlock_rdlock,            "_pthread_rwlock_rdlock")
#pragma binding(libc::pthread_rwlock_wrlock,            "_pthread_rwlock_wrlock")
#pragma binding(libc::pthread_rwlock_tryrdlock,         "_pthread_rwlock_tryrdlock")
#pragma binding(libc::pthread_rwlock_trywrlock,         "_pthread_rwlock_trywrlock")
#pragma binding(libc::pthread_rwlock_unlock,            "_pthread_rwlock_unlock")
#pragma binding(libc::pthread_rwlockattr_init,          "_pthread_rwlockattr_init")
#pragma binding(libc::pthread_rwlockattr_destroy,       "_pthread_rwlockattr_destroy")
#pragma binding(libc::pthread_rwlockattr_getpshared,    "_pthread_rwlockattr_getpshared")
#pragma binding(libc::pthread_rwlockattr_setpshared,    "_pthread_rwlockattr_setpshared")
#pragma binding(libc::pthread_setcancelstate,           "_pthread_setcancelstate")
#pragma binding(libc::pthread_setcanceltype,            "_pthread_setcanceltype")
#pragma binding(libc::pthread_testcancel,               "_pthread_testcancel")
#pragma binding(libc::pthread_condattr_init,            "_pthread_condattr_init")
#pragma binding(libc::pthread_condattr_destroy,         "_pthread_condattr_destroy")

// pthread_mutex_t = 64 bytes on macOS (8-byte sig + 56-byte body).
#define PTHREAD_MUTEX_SIZE 64
// pthread_t is an opaque pointer-sized handle.
#define PTHREAD_T_SIZE     8
// macOS detach-state value passed to pthread_attr_setdetachstate.
#define PTHREAD_CREATE_DETACHED 2
#define PTHREAD_CREATE_JOINABLE 1
#define PTHREAD_SCOPE_SYSTEM  1
#define PTHREAD_SCOPE_PROCESS 2
// macOS inherit-scheduling values passed to pthread_attr_setinheritsched.
#define PTHREAD_INHERIT_SCHED  1
#define PTHREAD_EXPLICIT_SCHED 2
#endif

#ifdef __linux__
#pragma dylib(libc, "libc.so.6")
#pragma binding(libc::pthread_create,           "pthread_create")
#pragma binding(libc::pthread_join,             "pthread_join")
#pragma binding(libc::pthread_exit,             "pthread_exit")
#pragma binding(libc::pthread_detach,           "pthread_detach")
#pragma binding(libc::pthread_self,             "pthread_self")
#pragma binding(libc::pthread_equal,            "pthread_equal")
#pragma binding(libc::pthread_setname_np,       "pthread_setname_np")
#pragma binding(libc::pthread_getname_np,       "pthread_getname_np")
#pragma binding(libc::pthread_getcpuclockid,    "pthread_getcpuclockid")
#pragma binding(libc::pthread_condattr_init,    "pthread_condattr_init")
#pragma binding(libc::pthread_condattr_destroy, "pthread_condattr_destroy")
#pragma binding(libc::pthread_condattr_setclock,"pthread_condattr_setclock")
#pragma binding(libc::pthread_kill,             "pthread_kill")
#pragma binding(libc::pthread_cancel,           "pthread_cancel")
#pragma binding(libc::pthread_setschedparam,    "pthread_setschedparam")
#pragma binding(libc::pthread_getschedparam,    "pthread_getschedparam")
#pragma binding(libc::pthread_setschedprio,     "pthread_setschedprio")
#pragma binding(libc::pthread_setaffinity_np,   "pthread_setaffinity_np")
#pragma binding(libc::pthread_getaffinity_np,   "pthread_getaffinity_np")
#pragma binding(libc::pthread_mutex_init,       "pthread_mutex_init")
#pragma binding(libc::pthread_mutex_lock,       "pthread_mutex_lock")
#pragma binding(libc::pthread_mutex_trylock,    "pthread_mutex_trylock")
#pragma binding(libc::pthread_mutex_unlock,     "pthread_mutex_unlock")
#pragma binding(libc::pthread_mutex_destroy,    "pthread_mutex_destroy")
#pragma binding(libc::pthread_mutexattr_init,   "pthread_mutexattr_init")
#pragma binding(libc::pthread_mutexattr_settype,"pthread_mutexattr_settype")
#pragma binding(libc::pthread_mutexattr_destroy,"pthread_mutexattr_destroy")
#pragma binding(libc::pthread_cond_init,        "pthread_cond_init")
#pragma binding(libc::pthread_cond_destroy,     "pthread_cond_destroy")
#pragma binding(libc::pthread_cond_wait,        "pthread_cond_wait")
#pragma binding(libc::pthread_cond_timedwait,   "pthread_cond_timedwait")
#pragma binding(libc::pthread_cond_signal,      "pthread_cond_signal")
#pragma binding(libc::pthread_cond_broadcast,   "pthread_cond_broadcast")
#pragma binding(libc::pthread_attr_init,        "pthread_attr_init")
#pragma binding(libc::pthread_attr_destroy,     "pthread_attr_destroy")
#pragma binding(libc::pthread_attr_setdetachstate, "pthread_attr_setdetachstate")
#pragma binding(libc::pthread_attr_setstacksize, "pthread_attr_setstacksize")
#pragma binding(libc::pthread_attr_setscope,    "pthread_attr_setscope")
#pragma binding(libc::pthread_attr_setschedpolicy, "pthread_attr_setschedpolicy")
#pragma binding(libc::pthread_attr_setschedparam, "pthread_attr_setschedparam")
#pragma binding(libc::pthread_attr_getschedparam, "pthread_attr_getschedparam")
#pragma binding(libc::pthread_attr_setinheritsched, "pthread_attr_setinheritsched")
#pragma binding(libc::pthread_attr_getguardsize, "pthread_attr_getguardsize")
#pragma binding(libc::pthread_attr_getstack,    "pthread_attr_getstack")
#pragma binding(libc::pthread_getattr_np,       "pthread_getattr_np")
// The Linux C library's pthread_atfork lives in libc_nonshared.a (a static stub),
// not as a dynamic export of libc.so.6 -- x86_64 keeps a weak legacy
// alias but aarch64 does not, so a dynamic import resolves on one and
// not the other. Bind the underlying dynamic symbol the stub forwards
// to; the inline below supplies pthread_atfork in terms of it.
#pragma binding(libc::__register_atfork,        "__register_atfork")
#pragma binding(libc::pthread_key_create,       "pthread_key_create")
#pragma binding(libc::pthread_key_delete,       "pthread_key_delete")
#pragma binding(libc::pthread_setspecific,      "pthread_setspecific")
#pragma binding(libc::pthread_getspecific,      "pthread_getspecific")
#pragma binding(libc::pthread_once,             "pthread_once")
#pragma binding(libc::pthread_attr_getdetachstate,      "pthread_attr_getdetachstate")
#pragma binding(libc::pthread_attr_getinheritsched,     "pthread_attr_getinheritsched")
#pragma binding(libc::pthread_attr_getschedpolicy,      "pthread_attr_getschedpolicy")
#pragma binding(libc::pthread_attr_getscope,            "pthread_attr_getscope")
#pragma binding(libc::pthread_attr_getstacksize,        "pthread_attr_getstacksize")
#pragma binding(libc::pthread_attr_setguardsize,        "pthread_attr_setguardsize")
#pragma binding(libc::pthread_attr_setstack,            "pthread_attr_setstack")
#pragma binding(libc::pthread_condattr_getpshared,      "pthread_condattr_getpshared")
#pragma binding(libc::pthread_condattr_setpshared,      "pthread_condattr_setpshared")
#pragma binding(libc::pthread_getconcurrency,           "pthread_getconcurrency")
#pragma binding(libc::pthread_setconcurrency,           "pthread_setconcurrency")
#pragma binding(libc::pthread_mutex_getprioceiling,     "pthread_mutex_getprioceiling")
#pragma binding(libc::pthread_mutex_setprioceiling,     "pthread_mutex_setprioceiling")
#pragma binding(libc::pthread_mutexattr_getprioceiling, "pthread_mutexattr_getprioceiling")
#pragma binding(libc::pthread_mutexattr_getprotocol,    "pthread_mutexattr_getprotocol")
#pragma binding(libc::pthread_mutexattr_getpshared,     "pthread_mutexattr_getpshared")
#pragma binding(libc::pthread_mutexattr_gettype,        "pthread_mutexattr_gettype")
#pragma binding(libc::pthread_mutexattr_setprioceiling, "pthread_mutexattr_setprioceiling")
#pragma binding(libc::pthread_mutexattr_setprotocol,    "pthread_mutexattr_setprotocol")
#pragma binding(libc::pthread_mutexattr_setpshared,     "pthread_mutexattr_setpshared")
#pragma binding(libc::pthread_rwlock_init,              "pthread_rwlock_init")
#pragma binding(libc::pthread_rwlock_destroy,           "pthread_rwlock_destroy")
#pragma binding(libc::pthread_rwlock_rdlock,            "pthread_rwlock_rdlock")
#pragma binding(libc::pthread_rwlock_wrlock,            "pthread_rwlock_wrlock")
#pragma binding(libc::pthread_rwlock_tryrdlock,         "pthread_rwlock_tryrdlock")
#pragma binding(libc::pthread_rwlock_trywrlock,         "pthread_rwlock_trywrlock")
#pragma binding(libc::pthread_rwlock_unlock,            "pthread_rwlock_unlock")
#pragma binding(libc::pthread_rwlockattr_init,          "pthread_rwlockattr_init")
#pragma binding(libc::pthread_rwlockattr_destroy,       "pthread_rwlockattr_destroy")
#pragma binding(libc::pthread_rwlockattr_getpshared,    "pthread_rwlockattr_getpshared")
#pragma binding(libc::pthread_rwlockattr_setpshared,    "pthread_rwlockattr_setpshared")
#pragma binding(libc::pthread_setcancelstate,           "pthread_setcancelstate")
#pragma binding(libc::pthread_setcanceltype,            "pthread_setcanceltype")
#pragma binding(libc::pthread_testcancel,               "pthread_testcancel")
#pragma binding(libc::__sigsetjmp_cancel,               "__sigsetjmp")
#pragma binding(libc::__pthread_register_cancel,        "__pthread_register_cancel")
#pragma binding(libc::__pthread_unregister_cancel,      "__pthread_unregister_cancel")
#pragma binding(libc::__pthread_unwind_next,            "__pthread_unwind_next")
#pragma binding(libc::pthread_condattr_getclock,        "pthread_condattr_getclock")
#pragma binding(libc::pthread_mutexattr_getrobust,      "pthread_mutexattr_getrobust")
#pragma binding(libc::pthread_mutexattr_setrobust,      "pthread_mutexattr_setrobust")
#pragma binding(libc::pthread_mutex_consistent,         "pthread_mutex_consistent")
#pragma binding(libc::pthread_mutex_timedlock,          "pthread_mutex_timedlock")
#pragma binding(libc::pthread_rwlock_timedrdlock,       "pthread_rwlock_timedrdlock")
#pragma binding(libc::pthread_rwlock_timedwrlock,       "pthread_rwlock_timedwrlock")
#pragma binding(libc::pthread_barrier_init,             "pthread_barrier_init")
#pragma binding(libc::pthread_barrier_destroy,          "pthread_barrier_destroy")
#pragma binding(libc::pthread_barrier_wait,             "pthread_barrier_wait")
#pragma binding(libc::pthread_barrierattr_init,         "pthread_barrierattr_init")
#pragma binding(libc::pthread_barrierattr_destroy,      "pthread_barrierattr_destroy")
#pragma binding(libc::pthread_barrierattr_getpshared,   "pthread_barrierattr_getpshared")
#pragma binding(libc::pthread_barrierattr_setpshared,   "pthread_barrierattr_setpshared")
#pragma binding(libc::pthread_spin_init,                "pthread_spin_init")
#pragma binding(libc::pthread_spin_destroy,             "pthread_spin_destroy")
#pragma binding(libc::pthread_spin_lock,                "pthread_spin_lock")
#pragma binding(libc::pthread_spin_trylock,             "pthread_spin_trylock")
#pragma binding(libc::pthread_spin_unlock,              "pthread_spin_unlock")

// On Linux pthread_mutex_t is 40 bytes on x86_64, 48 on aarch64;
// 64 covers both with room.
#define PTHREAD_MUTEX_SIZE 64
#define PTHREAD_T_SIZE     8
// Linux detach-state value passed to pthread_attr_setdetachstate.
#define PTHREAD_CREATE_DETACHED 1
#define PTHREAD_CREATE_JOINABLE 0
#define PTHREAD_SCOPE_SYSTEM  0
#define PTHREAD_SCOPE_PROCESS 1
// Linux inherit-scheduling values passed to pthread_attr_setinheritsched.
#define PTHREAD_INHERIT_SCHED  0
#define PTHREAD_EXPLICIT_SCHED 1
#endif

#ifdef _WIN32
#define PTHREAD_CREATE_JOINABLE 0
#define PTHREAD_CREATE_DETACHED 0x04
#define PTHREAD_EXPLICIT_SCHED  0
#define PTHREAD_INHERIT_SCHED   0x08
#define PTHREAD_SCOPE_PROCESS   0
#define PTHREAD_SCOPE_SYSTEM    0x10
#endif

// Storage for the POSIX thread types in the C library's size and alignment:
// the library reads its own layout through a pointer, and these objects are
// embedded in structures whose later members a separately compiled module
// reads. On macOS the leading word is the signature the static initializers
// seed (libpthread rejects a zero-signature static object with EINVAL);
// glibc's are unions of the byte image and an aligning member. Sizes per
// `bits/pthreadtypes-arch.h` (Linux) and `<sys/_pthread/*>` (macOS).
#if defined(__APPLE__)
struct __c5_pthread_mutex { long __sig; char __opaque[56]; };     // 64
struct __c5_pthread_cond { long __sig; char __opaque[40]; };      // 48
struct __c5_pthread_mutexattr { long __sig; char __opaque[8]; };  // 16
struct __c5_pthread_condattr { long __sig; char __opaque[8]; };   // 16
struct __c5_pthread_attr { long __sig; char __opaque[56]; };      // 64
struct __c5_pthread_once { long __sig; char __opaque[8]; };       // 16
#elif defined(__aarch64__) && defined(__linux__)
// glibc's unions of the byte image and its aligning member.
struct __c5_pthread_mutex { union { char __size[48]; long __align; }; };
struct __c5_pthread_cond { union { char __size[48]; long long __align; }; };
struct __c5_pthread_mutexattr { union { char __size[8]; int __align; }; };
struct __c5_pthread_condattr { union { char __size[8]; int __align; }; };
struct __c5_pthread_attr { union { char __size[64]; long __align; }; };
#elif defined(_WIN32)
// A slim reader/writer lock with the owner and depth a recursive or
// error-checking mutex keeps, and a condition variable with its clock. The
// sizes are not winpthreads' pointer-sized handles, which it allocates on
// first use.
struct __c5_pthread_mutex { void *__lock; unsigned long __owner; unsigned __count; int __type; };
struct __c5_pthread_cond { void *__cv; int __clock; };
struct __c5_pthread_attr {
    unsigned __state; void *__stack; size_t __stacksize; struct sched_param __param;
};
#else // Linux x86_64
struct __c5_pthread_mutex { union { char __size[40]; long __align; }; };
struct __c5_pthread_cond { union { char __size[48]; long long __align; }; };
struct __c5_pthread_mutexattr { union { char __size[4]; int __align; }; };
struct __c5_pthread_condattr { union { char __size[4]; int __align; }; };
struct __c5_pthread_attr { union { char __size[56]; long __align; }; };
#endif
typedef struct __c5_pthread_mutex pthread_mutex_t;
typedef struct __c5_pthread_cond pthread_cond_t;
#ifdef _WIN32
typedef unsigned pthread_mutexattr_t;
typedef int pthread_condattr_t;
#else
typedef struct __c5_pthread_mutexattr pthread_mutexattr_t;
typedef struct __c5_pthread_condattr pthread_condattr_t;
#endif
typedef struct __c5_pthread_attr pthread_attr_t;

// Reader-writer locks, and on Linux spin locks and barriers, sized as
// glibc's <bits/pthreadtypes-arch.h> and the SDK's <sys/_pthread/*> lay
// them out.
#if defined(__APPLE__)
struct __c5_pthread_rwlock { long __sig; char __opaque[192]; };     // 200
struct __c5_pthread_rwlockattr { long __sig; char __opaque[16]; };  // 24
#elif defined(__linux__)
struct __c5_pthread_rwlock { union { char __size[56]; long __align; }; };
struct __c5_pthread_rwlockattr { union { char __size[8]; long __align; }; };
struct __c5_pthread_barrier { union { char __size[32]; long __align; }; };
#ifdef __aarch64__
struct __c5_pthread_barrierattr { union { char __size[8]; int __align; }; };
#else
struct __c5_pthread_barrierattr { union { char __size[4]; int __align; }; };
#endif
typedef volatile int pthread_spinlock_t;
typedef struct __c5_pthread_barrier pthread_barrier_t;
typedef struct __c5_pthread_barrierattr pthread_barrierattr_t;
#endif
#if defined(__APPLE__) || defined(__linux__)
typedef struct __c5_pthread_rwlock pthread_rwlock_t;
typedef struct __c5_pthread_rwlockattr pthread_rwlockattr_t;
#endif

// Static-storage initializers. macOS seeds the signature word; Linux
// takes an all-zero object.
#if defined(__APPLE__)
#define PTHREAD_MUTEX_INITIALIZER { 0x32AAABA7, {0} }
#define PTHREAD_COND_INITIALIZER  { 0x3CB0B1BB, {0} }
#define PTHREAD_ONCE_INIT         { 0x30B1BCBA, {0} }
#define PTHREAD_RWLOCK_INITIALIZER { 0x2DA8B3B4, {0} }
#elif defined(_WIN32)
// The all-zero lock and condition variable are SRWLOCK_INIT and
// CONDITION_VARIABLE_INIT.
#define PTHREAD_MUTEX_INITIALIZER            { 0, 0, 0, PTHREAD_MUTEX_NORMAL }
#define PTHREAD_RECURSIVE_MUTEX_INITIALIZER  { 0, 0, 0, PTHREAD_MUTEX_RECURSIVE }
#define PTHREAD_ERRORCHECK_MUTEX_INITIALIZER { 0, 0, 0, PTHREAD_MUTEX_ERRORCHECK }
#define PTHREAD_COND_INITIALIZER             { 0, CLOCK_REALTIME }
#define PTHREAD_ONCE_INIT                    0
#else
#define PTHREAD_MUTEX_INITIALIZER  { 0 }
#define PTHREAD_COND_INITIALIZER   { 0 }
#define PTHREAD_ONCE_INIT          0
#define PTHREAD_RWLOCK_INITIALIZER { 0 }
#endif

// The thread handle is the platform's type, which POSIX leaves open:
// glibc's `unsigned long`, Darwin's pointer to an opaque structure.
//
// `pthread_key_t` and `pthread_once_t` must match the platform
// layout exactly, not a wider catch-all: they appear inside
// structs whose layout a program reads back (a dlopen'd extension
// computes field offsets against the host's struct). macOS uses
// `unsigned long` for the key and the 16-byte signature-carrying
// struct for the once control; Linux uses `unsigned int` / `int`.
#if defined(__APPLE__)
typedef struct _opaque_pthread_t *pthread_t;
#elif defined(__linux__)
typedef unsigned long pthread_t;
#elif defined(_WIN32)
typedef unsigned long long pthread_t; // uintptr_t
#else
typedef long long pthread_t;
#endif
#ifdef __APPLE__
typedef unsigned long pthread_key_t;
typedef struct __c5_pthread_once pthread_once_t;
#elif defined(_WIN32)
typedef unsigned pthread_key_t;
typedef long pthread_once_t;
#else
typedef unsigned int pthread_key_t;
typedef int pthread_once_t;
#endif

int pthread_create(pthread_t *thread, const pthread_attr_t *attr, void *(*start)(void *),
                   void *arg);
int pthread_join(pthread_t thread, void **retval);
void pthread_exit(void *retval);
int pthread_detach(pthread_t thread);
pthread_t pthread_self(void);
int pthread_equal(pthread_t t1, pthread_t t2);
#ifndef _WIN32
// Deliver a signal to a specific thread (POSIX).
int pthread_kill(pthread_t thread, int sig);
// Cancel a thread; query / set a running thread's scheduling parameters.
int pthread_cancel(pthread_t thread);
#endif

// Cancellation cleanup handlers (POSIX). pthread_cleanup_push and the
// pthread_cleanup_pop that ends its scope are one statement; the latter
// removes the handler, and runs it if `execute` is not 0. pthread_exit and a
// cancellation run the handlers that are still pushed, the last one first. A
// label can stand before pthread_cleanup_pop, which begins with a statement.
#if defined(__linux__)
struct __pthread_cleanup_frame {
    void (*__cancel_routine)(void *);
    void *__cancel_arg;
    int __do_it;
};
// glibc's interface for frames that are not unwound: a thread that ends
// returns to the last registered buffer, whose code passes on to the next.
struct __cancel_jmp_buf_tag {
#ifdef __aarch64__
    unsigned long long __cancel_jmp_buf[22];
#else
    long __cancel_jmp_buf[8];
#endif
    int __mask_was_saved;
};
typedef struct {
    struct __cancel_jmp_buf_tag __cancel_jmp_buf[1];
    void *__pad[4];
} __pthread_unwind_buf_t __attribute__((__aligned__));
int __sigsetjmp_cancel(struct __cancel_jmp_buf_tag *env, int savemask)
    __attribute__((returns_twice));
void __pthread_register_cancel(__pthread_unwind_buf_t *buf);
void __pthread_unregister_cancel(__pthread_unwind_buf_t *buf);
void __pthread_unwind_next(__pthread_unwind_buf_t *buf) __attribute__((noreturn));
#define pthread_cleanup_push(routine, arg) \
    do { \
        __pthread_unwind_buf_t __cancel_buf; \
        void (*__cancel_routine)(void *) = (routine); \
        void *__cancel_arg = (arg); \
        if (__sigsetjmp_cancel(__cancel_buf.__cancel_jmp_buf, 0)) { \
            __cancel_routine(__cancel_arg); \
            __pthread_unwind_next(&__cancel_buf); \
        } \
        __pthread_register_cancel(&__cancel_buf); \
        do {
#define pthread_cleanup_pop(execute) \
        ; } while (0); \
        __pthread_unregister_cancel(&__cancel_buf); \
        if (execute) \
            __cancel_routine(__cancel_arg); \
    } while (0)
#elif defined(__APPLE__) || defined(_WIN32)
// The end of a thread runs the handlers of its list.
struct __darwin_pthread_handler_rec {
    void (*__routine)(void *);
    void *__arg;
    struct __darwin_pthread_handler_rec *__next;
};
#ifdef __APPLE__
struct _opaque_pthread_t {
    long __sig;
    struct __darwin_pthread_handler_rec *__cleanup_stack;
    char __opaque[8176];
};
#define __pthread_handlers() (&pthread_self()->__cleanup_stack)
#else
struct __darwin_pthread_handler_rec **__pthread_handlers(void);
#endif
#define pthread_cleanup_push(routine, arg) \
    do { \
        struct __darwin_pthread_handler_rec **__handlers = __pthread_handlers(); \
        struct __darwin_pthread_handler_rec __handler = {(routine), (arg), *__handlers}; \
        *__handlers = &__handler; \
        do {
#define pthread_cleanup_pop(execute) \
        ; } while (0); \
        *__handlers = __handler.__next; \
        if (execute) \
            __handler.__routine(__handler.__arg); \
    } while (0)
#endif
#ifndef _WIN32
int pthread_setschedparam(pthread_t thread, int policy,
                          const struct sched_param *param);
int pthread_getschedparam(pthread_t thread, int *policy,
                          struct sched_param *param);
#endif
#ifdef __APPLE__
// macOS has no pthread_setschedprio; POSIX defines it as setting only the
// priority, which a getschedparam / setschedparam pair expresses.
static inline int pthread_setschedprio(pthread_t thread, int prio) {
    struct sched_param param;
    int policy;
    pthread_getschedparam(thread, &policy, &param);
    param.sched_priority = prio;
    return pthread_setschedparam(thread, policy, &param);
}
#elif !defined(_WIN32)
int pthread_setschedprio(pthread_t thread, int prio);
#endif
#ifdef __linux__
// Thread CPU affinity (Linux). cpu_set_t comes from <sched.h>; it is passed by
// address as an opaque buffer whose byte length is cpusetsize.
int pthread_setaffinity_np(pthread_t thread, size_t cpusetsize, const cpu_set_t *cpuset);
int pthread_getaffinity_np(pthread_t thread, size_t cpusetsize, cpu_set_t *cpuset);
#endif
#ifdef __APPLE__
// Darwin sets only the calling thread's name (no pthread_t parameter).
int pthread_setname_np(const char *name);
int pthread_getname_np(pthread_t thread, char *name, unsigned long len);
// Darwin per-thread 64-bit id (`uint64_t *` out-parameter).
int pthread_threadid_np(pthread_t thread, unsigned long long *thread_id);
// Darwin stack introspection used for native stack-overflow guards.
void *pthread_get_stackaddr_np(pthread_t thread);
unsigned long pthread_get_stacksize_np(pthread_t thread);
// Darwin relative-timeout condition wait (the monotonic-clock analogue
// of pthread_cond_timedwait, which takes an absolute time).
int pthread_cond_timedwait_relative_np(pthread_cond_t *cond,
                                       pthread_mutex_t *mutex,
                                       const struct timespec *reltime);
// Apple Silicon MAP_JIT write/execute toggle for the calling thread.
#pragma binding(libc::pthread_jit_write_protect_np, "_pthread_jit_write_protect_np")
void pthread_jit_write_protect_np(int enabled);
#endif

#ifdef __linux__
// Linux takes the target thread as the first parameter (Darwin names
// only the calling thread). `pthread_getcpuclockid` yields a clock for
// thread CPU-time queries; the condattr setters select the clock a
// condition variable's absolute timed waits run against.
int pthread_setname_np(pthread_t thread, const char *name);
int pthread_getname_np(pthread_t thread, char *name, unsigned long len);
int pthread_getcpuclockid(pthread_t thread, clockid_t *clock_id);
int pthread_condattr_init(pthread_condattr_t *attr);
int pthread_condattr_destroy(pthread_condattr_t *attr);
int pthread_condattr_setclock(pthread_condattr_t *attr, clockid_t clock_id);
#endif
#ifdef _WIN32
int pthread_condattr_init(pthread_condattr_t *attr);
int pthread_condattr_destroy(pthread_condattr_t *attr);
int pthread_condattr_setclock(pthread_condattr_t *attr, clockid_t clock_id);
#endif
int pthread_mutex_init(pthread_mutex_t *restrict mutex, const pthread_mutexattr_t *restrict attr);
int pthread_mutex_lock(pthread_mutex_t *mutex);
int pthread_mutex_trylock(pthread_mutex_t *mutex);
int pthread_mutex_unlock(pthread_mutex_t *mutex);
int pthread_mutex_destroy(pthread_mutex_t *mutex);
int pthread_mutexattr_init(pthread_mutexattr_t *attr);
int pthread_mutexattr_settype(pthread_mutexattr_t *attr, int type);
int pthread_mutexattr_destroy(pthread_mutexattr_t *attr);
int pthread_cond_init(pthread_cond_t *restrict cond, const pthread_condattr_t *restrict attr);
int pthread_cond_destroy(pthread_cond_t *cond);
int pthread_cond_wait(pthread_cond_t *restrict cond, pthread_mutex_t *restrict mutex);
int pthread_cond_timedwait(pthread_cond_t *restrict cond, pthread_mutex_t *restrict mutex,
                           const struct timespec *restrict abstime);
int pthread_cond_signal(pthread_cond_t *cond);
int pthread_cond_broadcast(pthread_cond_t *cond);
int pthread_attr_init(pthread_attr_t *attr);
int pthread_attr_destroy(pthread_attr_t *attr);
int pthread_attr_setdetachstate(pthread_attr_t *attr, int detachstate);
int pthread_attr_setstacksize(pthread_attr_t *attr, size_t stacksize);
int pthread_attr_setscope(pthread_attr_t *attr, int contentionscope);
int pthread_attr_setschedpolicy(pthread_attr_t *attr, int policy);
int pthread_attr_setschedparam(pthread_attr_t *restrict attr,
                               const struct sched_param *restrict param);
int pthread_attr_getschedparam(const pthread_attr_t *restrict attr,
                               struct sched_param *restrict param);
int pthread_attr_getguardsize(const pthread_attr_t *restrict attr, size_t *restrict guardsize);
int pthread_attr_getstack(const pthread_attr_t *restrict attr, void **restrict stackaddr,
                          size_t *restrict stacksize);
#if defined(__linux__)
// GNU extension: the running thread's attributes, including the real
// stack bounds (the portable route is pthread_attr_getstack on these).
int pthread_getattr_np(pthread_t thread, pthread_attr_t *attr);
#endif
int pthread_attr_setinheritsched(pthread_attr_t *attr, int inheritsched);
#ifdef __linux__
// Linux names the calling-convention pair (pthread_t, name).
int pthread_setname_np(pthread_t thread, const char *name);
// pthread_atfork is not a libc.so.6 dynamic symbol on every Linux port;
// forward to __register_atfork, which is, passing a null DSO handle (the
// process-global registration libc_nonshared.a's stub uses).
extern int __register_atfork(void (*prepare)(void), void (*parent)(void),
                             void (*child)(void), void *dso_handle);
static inline int pthread_atfork(void (*prepare)(void), void (*parent)(void),
                                 void (*child)(void)) {
    return __register_atfork(prepare, parent, child, 0);
}
#elif defined(_WIN32)
// Windows has no fork, so no handler ever runs; winpthreads' pthread_atfork
// is a macro for 0.
static inline int pthread_atfork(void (*prepare)(void), void (*parent)(void),
                                 void (*child)(void)) {
    return 0;
}
#else
int pthread_atfork(void (*prepare)(void), void (*parent)(void), void (*child)(void));
#endif
int pthread_key_create(pthread_key_t *key, void (*destructor)(void *));
int pthread_key_delete(pthread_key_t key);
int pthread_setspecific(pthread_key_t key, const void *val);
void *pthread_getspecific(pthread_key_t key);
int pthread_once(pthread_once_t *once_control, void (*init_routine)(void));

// Mutex-type constants for pthread_mutexattr_settype, which the C
// library compares against its own numbering: glibc gives RECURSIVE 1
// and ERRORCHECK 2, Darwin and winpthreads the reverse.
#define PTHREAD_MUTEX_NORMAL        0
#if defined(__APPLE__) || defined(_WIN32)
#define PTHREAD_MUTEX_ERRORCHECK    1
#define PTHREAD_MUTEX_RECURSIVE     2
#else
#define PTHREAD_MUTEX_RECURSIVE     1
#define PTHREAD_MUTEX_ERRORCHECK    2
#endif
#define PTHREAD_MUTEX_DEFAULT       0

// Cancellation, process-shared and priority-protocol constants, with each
// C library's numbering.
#if defined(__APPLE__)
#define PTHREAD_CANCEL_ENABLE       0x01
#define PTHREAD_CANCEL_DISABLE      0x00
#define PTHREAD_CANCEL_DEFERRED     0x02
#define PTHREAD_CANCEL_ASYNCHRONOUS 0x00
#define PTHREAD_CANCELED            ((void *) 1)
#define PTHREAD_PROCESS_SHARED      1
#define PTHREAD_PROCESS_PRIVATE     2
#elif defined(__linux__)
#define PTHREAD_CANCEL_ENABLE       0
#define PTHREAD_CANCEL_DISABLE      1
#define PTHREAD_CANCEL_DEFERRED     0
#define PTHREAD_CANCEL_ASYNCHRONOUS 1
#define PTHREAD_CANCELED            ((void *) -1)
#define PTHREAD_PROCESS_PRIVATE     0
#define PTHREAD_PROCESS_SHARED      1
#define PTHREAD_MUTEX_STALLED       0
#define PTHREAD_MUTEX_ROBUST        1
#define PTHREAD_BARRIER_SERIAL_THREAD (-1)
#endif

#if defined(__APPLE__) || defined(__linux__)
#define PTHREAD_PRIO_NONE    0
#define PTHREAD_PRIO_INHERIT 1
#define PTHREAD_PRIO_PROTECT 2

int pthread_setcancelstate(int state, int *oldstate);
int pthread_setcanceltype(int type, int *oldtype);
void pthread_testcancel(void);
int pthread_getconcurrency(void);
int pthread_setconcurrency(int level);
int pthread_attr_getdetachstate(const pthread_attr_t *attr, int *detachstate);
int pthread_attr_getinheritsched(const pthread_attr_t *restrict attr, int *restrict inheritsched);
int pthread_attr_getschedpolicy(const pthread_attr_t *restrict attr, int *restrict policy);
int pthread_attr_getscope(const pthread_attr_t *restrict attr, int *restrict contentionscope);
int pthread_attr_getstacksize(const pthread_attr_t *restrict attr, size_t *restrict stacksize);
int pthread_attr_setguardsize(pthread_attr_t *attr, size_t guardsize);
int pthread_attr_setstack(pthread_attr_t *attr, void *stackaddr, size_t stacksize);
int pthread_mutex_getprioceiling(const pthread_mutex_t *restrict mutex, int *restrict prioceiling);
int pthread_mutex_setprioceiling(pthread_mutex_t *restrict mutex, int prioceiling,
                                 int *restrict old_ceiling);
int pthread_mutexattr_getprioceiling(const pthread_mutexattr_t *restrict attr,
                                     int *restrict prioceiling);
int pthread_mutexattr_setprioceiling(pthread_mutexattr_t *attr, int prioceiling);
int pthread_mutexattr_getprotocol(const pthread_mutexattr_t *restrict attr,
                                  int *restrict protocol);
int pthread_mutexattr_setprotocol(pthread_mutexattr_t *attr, int protocol);
int pthread_mutexattr_getpshared(const pthread_mutexattr_t *restrict attr, int *restrict pshared);
int pthread_mutexattr_setpshared(pthread_mutexattr_t *attr, int pshared);
int pthread_mutexattr_gettype(const pthread_mutexattr_t *restrict attr, int *restrict type);
int pthread_condattr_getpshared(const pthread_condattr_t *restrict attr, int *restrict pshared);
int pthread_condattr_setpshared(pthread_condattr_t *attr, int pshared);
int pthread_rwlock_init(pthread_rwlock_t *restrict rwlock,
                        const pthread_rwlockattr_t *restrict attr);
int pthread_rwlock_destroy(pthread_rwlock_t *rwlock);
int pthread_rwlock_rdlock(pthread_rwlock_t *rwlock);
int pthread_rwlock_wrlock(pthread_rwlock_t *rwlock);
int pthread_rwlock_tryrdlock(pthread_rwlock_t *rwlock);
int pthread_rwlock_trywrlock(pthread_rwlock_t *rwlock);
int pthread_rwlock_unlock(pthread_rwlock_t *rwlock);
int pthread_rwlockattr_init(pthread_rwlockattr_t *attr);
int pthread_rwlockattr_destroy(pthread_rwlockattr_t *attr);
int pthread_rwlockattr_getpshared(const pthread_rwlockattr_t *restrict attr,
                                  int *restrict pshared);
int pthread_rwlockattr_setpshared(pthread_rwlockattr_t *attr, int pshared);
#endif
#ifdef __APPLE__
int pthread_condattr_init(pthread_condattr_t *attr);
int pthread_condattr_destroy(pthread_condattr_t *attr);
#endif
#ifdef __linux__
int pthread_condattr_getclock(const pthread_condattr_t *restrict attr,
                              clockid_t *restrict clock_id);
int pthread_mutexattr_getrobust(const pthread_mutexattr_t *restrict attr, int *restrict robust);
int pthread_mutexattr_setrobust(pthread_mutexattr_t *attr, int robust);
int pthread_mutex_consistent(pthread_mutex_t *mutex);
int pthread_mutex_timedlock(pthread_mutex_t *restrict mutex,
                            const struct timespec *restrict abstime);
int pthread_rwlock_timedrdlock(pthread_rwlock_t *restrict rwlock,
                               const struct timespec *restrict abstime);
int pthread_rwlock_timedwrlock(pthread_rwlock_t *restrict rwlock,
                               const struct timespec *restrict abstime);
int pthread_barrier_init(pthread_barrier_t *restrict barrier,
                         const pthread_barrierattr_t *restrict attr, unsigned count);
int pthread_barrier_destroy(pthread_barrier_t *barrier);
int pthread_barrier_wait(pthread_barrier_t *barrier);
int pthread_barrierattr_init(pthread_barrierattr_t *attr);
int pthread_barrierattr_destroy(pthread_barrierattr_t *attr);
int pthread_barrierattr_getpshared(const pthread_barrierattr_t *restrict attr,
                                   int *restrict pshared);
int pthread_barrierattr_setpshared(pthread_barrierattr_t *attr, int pshared);
int pthread_spin_init(pthread_spinlock_t *lock, int pshared);
int pthread_spin_destroy(pthread_spinlock_t *lock);
int pthread_spin_lock(pthread_spinlock_t *lock);
int pthread_spin_trylock(pthread_spinlock_t *lock);
int pthread_spin_unlock(pthread_spinlock_t *lock);
#endif
