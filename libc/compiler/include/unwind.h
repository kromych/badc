// <unwind.h> -- the unwinder's interface: level I of "Exception Handling" in
// the Itanium C++ ABI, and what gcc adds. gcc and clang ship it as a header of
// the compiler. The functions are in libgcc_s on Linux and in libSystem on
// macOS.

#pragma once

#include <stdint.h>

#ifdef __APPLE__
#pragma dylib(libc, "/usr/lib/libSystem.B.dylib")
#pragma binding(libc::_Unwind_RaiseException, "__Unwind_RaiseException")
#pragma binding(libc::_Unwind_ForcedUnwind, "__Unwind_ForcedUnwind")
#pragma binding(libc::_Unwind_Resume, "__Unwind_Resume")
#pragma binding(libc::_Unwind_Resume_or_Rethrow, "__Unwind_Resume_or_Rethrow")
#pragma binding(libc::_Unwind_DeleteException, "__Unwind_DeleteException")
#pragma binding(libc::_Unwind_Backtrace, "__Unwind_Backtrace")
#pragma binding(libc::_Unwind_GetGR, "__Unwind_GetGR")
#pragma binding(libc::_Unwind_SetGR, "__Unwind_SetGR")
#pragma binding(libc::_Unwind_GetIP, "__Unwind_GetIP")
#pragma binding(libc::_Unwind_GetIPInfo, "__Unwind_GetIPInfo")
#pragma binding(libc::_Unwind_SetIP, "__Unwind_SetIP")
#pragma binding(libc::_Unwind_GetCFA, "__Unwind_GetCFA")
#pragma binding(libc::_Unwind_GetLanguageSpecificData, "__Unwind_GetLanguageSpecificData")
#pragma binding(libc::_Unwind_GetRegionStart, "__Unwind_GetRegionStart")
#pragma binding(libc::_Unwind_GetDataRelBase, "__Unwind_GetDataRelBase")
#pragma binding(libc::_Unwind_GetTextRelBase, "__Unwind_GetTextRelBase")
#pragma binding(libc::_Unwind_FindEnclosingFunction, "__Unwind_FindEnclosingFunction")
#else
#pragma dylib(libgcc_s, "libgcc_s.so.1")
#pragma binding(libgcc_s::_Unwind_RaiseException, "_Unwind_RaiseException")
#pragma binding(libgcc_s::_Unwind_ForcedUnwind, "_Unwind_ForcedUnwind")
#pragma binding(libgcc_s::_Unwind_Resume, "_Unwind_Resume")
#pragma binding(libgcc_s::_Unwind_Resume_or_Rethrow, "_Unwind_Resume_or_Rethrow")
#pragma binding(libgcc_s::_Unwind_DeleteException, "_Unwind_DeleteException")
#pragma binding(libgcc_s::_Unwind_Backtrace, "_Unwind_Backtrace")
#pragma binding(libgcc_s::_Unwind_GetGR, "_Unwind_GetGR")
#pragma binding(libgcc_s::_Unwind_SetGR, "_Unwind_SetGR")
#pragma binding(libgcc_s::_Unwind_GetIP, "_Unwind_GetIP")
#pragma binding(libgcc_s::_Unwind_GetIPInfo, "_Unwind_GetIPInfo")
#pragma binding(libgcc_s::_Unwind_SetIP, "_Unwind_SetIP")
#pragma binding(libgcc_s::_Unwind_GetCFA, "_Unwind_GetCFA")
#pragma binding(libgcc_s::_Unwind_GetLanguageSpecificData, "_Unwind_GetLanguageSpecificData")
#pragma binding(libgcc_s::_Unwind_GetRegionStart, "_Unwind_GetRegionStart")
#pragma binding(libgcc_s::_Unwind_GetDataRelBase, "_Unwind_GetDataRelBase")
#pragma binding(libgcc_s::_Unwind_GetTextRelBase, "_Unwind_GetTextRelBase")
#pragma binding(libgcc_s::_Unwind_FindEnclosingFunction, "_Unwind_FindEnclosingFunction")
#endif

typedef uintptr_t _Unwind_Word;
typedef intptr_t _Unwind_Sword;
typedef uintptr_t _Unwind_Ptr;
typedef uintptr_t _Unwind_Internal_Ptr;
typedef uint64_t _Unwind_Exception_Class;

typedef enum {
    _URC_NO_REASON = 0,
    _URC_FOREIGN_EXCEPTION_CAUGHT = 1,
    _URC_FATAL_PHASE2_ERROR = 2,
    _URC_FATAL_PHASE1_ERROR = 3,
    _URC_NORMAL_STOP = 4,
    _URC_END_OF_STACK = 5,
    _URC_HANDLER_FOUND = 6,
    _URC_INSTALL_CONTEXT = 7,
    _URC_CONTINUE_UNWIND = 8
} _Unwind_Reason_Code;

typedef enum {
    _UA_SEARCH_PHASE = 1,
    _UA_CLEANUP_PHASE = 2,
    _UA_HANDLER_FRAME = 4,
    _UA_FORCE_UNWIND = 8,
    _UA_END_OF_STACK = 16
} _Unwind_Action;

typedef struct _Unwind_Context _Unwind_Context;
typedef struct _Unwind_Exception _Unwind_Exception;

typedef void (*_Unwind_Exception_Cleanup_Fn)(_Unwind_Reason_Code, _Unwind_Exception *);

struct _Unwind_Exception {
    _Unwind_Exception_Class exception_class;
    _Unwind_Exception_Cleanup_Fn exception_cleanup;
    _Unwind_Word private_1;
    _Unwind_Word private_2;
} __attribute__((__aligned__));

typedef _Unwind_Reason_Code (*_Unwind_Stop_Fn)(int, _Unwind_Action, _Unwind_Exception_Class,
                                               _Unwind_Exception *, _Unwind_Context *, void *);
typedef _Unwind_Reason_Code (*_Unwind_Personality_Fn)(int, _Unwind_Action, _Unwind_Exception_Class,
                                                      _Unwind_Exception *, _Unwind_Context *);
typedef _Unwind_Reason_Code (*_Unwind_Trace_Fn)(_Unwind_Context *, void *);

_Unwind_Reason_Code _Unwind_RaiseException(_Unwind_Exception *exception);
_Unwind_Reason_Code _Unwind_ForcedUnwind(_Unwind_Exception *exception, _Unwind_Stop_Fn stop, void *argument);
void _Unwind_Resume(_Unwind_Exception *exception);
_Unwind_Reason_Code _Unwind_Resume_or_Rethrow(_Unwind_Exception *exception);
void _Unwind_DeleteException(_Unwind_Exception *exception);
_Unwind_Reason_Code _Unwind_Backtrace(_Unwind_Trace_Fn trace, void *argument);
_Unwind_Word _Unwind_GetGR(_Unwind_Context *context, int index);
void _Unwind_SetGR(_Unwind_Context *context, int index, _Unwind_Word value);
_Unwind_Ptr _Unwind_GetIP(_Unwind_Context *context);
_Unwind_Ptr _Unwind_GetIPInfo(_Unwind_Context *context, int *is_before);
void _Unwind_SetIP(_Unwind_Context *context, _Unwind_Ptr value);
_Unwind_Word _Unwind_GetCFA(_Unwind_Context *context);
void *_Unwind_GetLanguageSpecificData(_Unwind_Context *context);
_Unwind_Ptr _Unwind_GetRegionStart(_Unwind_Context *context);
_Unwind_Ptr _Unwind_GetDataRelBase(_Unwind_Context *context);
_Unwind_Ptr _Unwind_GetTextRelBase(_Unwind_Context *context);
void *_Unwind_FindEnclosingFunction(void *pc);
