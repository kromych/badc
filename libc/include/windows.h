// windows.h -- the Win32 surface, with the types the Windows SDK gives it,
// so a program that declares one of these functions itself redeclares
// the same type. dlfcn.h binds the loader trio under the POSIX names.
//
// Including this header on a non-Windows target is a no-op -- the
// whole body is gated on `_WIN32` so cross-platform fixtures can
// `#include <windows.h>` unconditionally without having to wrap
// the include in their own `#ifdef`.

#pragma once

#ifdef _WIN32
#define _WINDOWS_

// `NULL` and `size_t` (C99 7.17) -- included so consumers
// that only pull in `<windows.h>` get them too.
#include <stddef.h>
#include <stdarg.h>

// The SDK's winnt.h and mingw-w64's include <ctype.h> and <string.h>; the
// SDK's ole2.h brings <stdlib.h> unless WIN32_LEAN_AND_MEAN, and
// mingw-w64's includes it either way.
#include <ctype.h>
#include <string.h>
#ifndef WIN32_LEAN_AND_MEAN
#include <stdlib.h>
#endif

// Windows SDK version constants. Real <windows.h> pulls these in so
// version-gated API selection (condition variables, etc.) resolves.
#include <sdkddkver.h>

// Win32 system error codes (GetLastError values) and the Winsock codes.
#include <winerror.h>

// Structured exception handling: the filter results and the intrinsics.
#include <excpt.h>

// mingw-w64's winnt.h includes <x86intrin.h> on x86-64; the SDK's does not.
#if defined(__x86_64__) && !defined(_MSC_VER) && !defined(RC_INVOKED)
#include <x86intrin.h>
#endif

// Win32 API decoration macros. The runtime calls go through the
// IAT (kernel32.dll already exports them by name) so the
// __stdcall / __declspec(dllimport) tagging the headers carry on
// MSVC is irrelevant to the codegen -- empty expansions let
// Win32 prototypes parse without c5 having to model the
// extension keywords: WINBASEAPI / WINAPI / WINAPI_INLINE / VOID
// / FAR / NEAR, and the MSVC decoration spellings of the bundled
// C runtime headers. None of them affect codegen on c5 -- the IAT routes
// the call regardless of inline / dllimport tagging -- so they
// expand to nothing. `__declspec(...)` swallows its argument
// list.
// UNICODE selects the W form of each generic Win32 name and a wide TEXT
// literal, as mingw-w64's winnt.h and _mingw_unicode.h do; the generic
// names are defined at the end of this header. `_T` / `_TEXT` are
// <tchar.h>'s, keyed on _UNICODE.
#ifdef UNICODE
#define __TEXT(quote) L##quote
#define __MINGW_NAME_AW(func) func##W
#define __MINGW_TYPEDEF_AW(type) typedef type##W type;
#else
#define __TEXT(quote) quote
#define __MINGW_NAME_AW(func) func##A
#define __MINGW_TYPEDEF_AW(type) typedef type##A type;
#endif
#define TEXT(quote) __TEXT(quote)
#define WINBASEAPI
#define WINAPI
#define WINAPI_INLINE
#define NTAPI
#define APIENTRY
#define CALLBACK
#define DECLSPEC_ALIGN(x) __declspec(align(x))
#define FAR
#define NEAR
#define VOID void
#define CONST const
#define UNALIGNED
#define IN
#define OUT
#define OPTIONAL
// Base types (minwindef.h, basetsd.h, winnt.h) at the LLP64 widths:
// `long` is 4 bytes on the Windows targets and `wchar_t` 2.
typedef unsigned long      DWORD;
typedef int                BOOL;
typedef unsigned char      BYTE;
typedef unsigned short     WORD;
typedef float              FLOAT;
typedef FLOAT             *PFLOAT;
typedef BOOL              *PBOOL;
typedef BOOL              *LPBOOL;
typedef BYTE              *PBYTE;
typedef BYTE              *LPBYTE;
typedef int               *PINT;
typedef int               *LPINT;
typedef WORD              *PWORD;
typedef WORD              *LPWORD;
typedef long              *LPLONG;
typedef DWORD             *PDWORD;
typedef DWORD             *LPDWORD;
typedef void              *LPVOID;
typedef const void        *LPCVOID;
typedef int                INT;
typedef unsigned int       UINT;
typedef unsigned int      *PUINT;
typedef void              *PVOID;
typedef char               CHAR;
typedef short              SHORT;
typedef long               LONG;
typedef unsigned long      ULONG;
typedef ULONG             *PULONG;
typedef unsigned short     USHORT;
typedef USHORT            *PUSHORT;
typedef unsigned char      UCHAR;
typedef UCHAR             *PUCHAR;
typedef LONG              *PLONG;
typedef wchar_t            WCHAR;
typedef WCHAR             *PWCHAR, *LPWCH, *PWCH;
typedef const WCHAR       *LPCWCH, *PCWCH;
typedef WCHAR             *NWPSTR, *LPWSTR, *PWSTR;
typedef const WCHAR       *LPCWSTR, *PCWSTR;
typedef CHAR              *PCHAR, *LPCH, *PCH;
typedef const CHAR        *LPCCH, *PCCH;
typedef CHAR              *NPSTR, *LPSTR, *PSTR;
typedef const CHAR        *LPCSTR, *PCSTR;
// TCHAR follows UNICODE here and _UNICODE in <tchar.h>; whichever header
// comes first defines it, as in mingw-w64's winnt.h.
#ifdef UNICODE
#ifndef _TCHAR_DEFINED
#define _TCHAR_DEFINED
typedef WCHAR              TCHAR, *PTCHAR;
typedef WCHAR              TBYTE, *PTBYTE;
#endif
typedef LPWSTR             PTSTR, LPTSTR;
typedef LPCWSTR            PCTSTR, LPCTSTR;
#else
#ifndef _TCHAR_DEFINED
#define _TCHAR_DEFINED
typedef char               TCHAR, *PTCHAR;
typedef unsigned char      TBYTE, *PTBYTE;
#endif
typedef LPSTR              PTSTR, LPTSTR;
typedef LPCSTR             PCTSTR, LPCTSTR;
#endif
typedef long long          LONGLONG;
typedef unsigned long long ULONGLONG, *PULONGLONG;
typedef ULONGLONG          DWORDLONG;
typedef long long          INT_PTR, *PINT_PTR;
typedef unsigned long long UINT_PTR, *PUINT_PTR;
typedef long long          LONG_PTR, *PLONG_PTR;
typedef unsigned long long ULONG_PTR, *PULONG_PTR;
typedef ULONG_PTR          SIZE_T, *PSIZE_T;
typedef LONG_PTR           SSIZE_T, *PSSIZE_T;
typedef ULONG_PTR          DWORD_PTR, *PDWORD_PTR;
typedef long long          LONG64, *PLONG64;
typedef unsigned long long ULONG64, *PULONG64;
typedef unsigned long long DWORD64, *PDWORD64;
typedef signed char        INT8, *PINT8;
typedef signed short       INT16, *PINT16;
typedef signed int         INT32, *PINT32;
typedef long long          INT64, *PINT64;
typedef unsigned char      UINT8, *PUINT8;
typedef unsigned short     UINT16, *PUINT16;
typedef unsigned int       UINT32, *PUINT32;
typedef unsigned long long UINT64, *PUINT64;
typedef signed int         LONG32, *PLONG32;
typedef unsigned int       ULONG32, *PULONG32;
typedef unsigned int       DWORD32, *PDWORD32;
typedef UINT_PTR           WPARAM;
typedef LONG_PTR           LPARAM;
typedef LONG_PTR           LRESULT;
typedef LONG               HRESULT;
typedef LONG               NTSTATUS;
typedef UCHAR              BOOLEAN;
typedef WORD               ATOM;
typedef ULONG              LCID;
typedef USHORT             LANGID;
typedef DWORD              LCTYPE;
typedef DWORD              ACCESS_MASK;
typedef ACCESS_MASK       *PACCESS_MASK;
typedef ACCESS_MASK        REGSAM;
typedef LONG               LSTATUS;
typedef DWORD              COLORREF;
typedef DWORD             *LPCOLORREF;
typedef long               RPC_STATUS;
typedef DWORD              EXECUTION_STATE;
// basetsd.h pointer/integer conversions. HANDLE is pointer-width; a LONG
// sign-extends through LONG_PTR before becoming a HANDLE.
#define LongToHandle(h) ((HANDLE)(LONG_PTR)(long)(h))
#define HandleToLong(h) ((long)(LONG_PTR)(h))
#define ULongToHandle(h) ((HANDLE)(ULONG_PTR)(unsigned long)(h))

// Handles (winnt.h, minwindef.h, windef.h). STRICT is the SDK default:
// each handle type points to a struct of its own, so two do not mix.
#ifndef NO_STRICT
#ifndef STRICT
#define STRICT 1
#endif
#endif
typedef void              *HANDLE;
#define DECLARE_HANDLE(name) struct name##__ { int unused; }; typedef struct name##__ *name
typedef HANDLE            *PHANDLE;
typedef HANDLE            *SPHANDLE;
typedef HANDLE            *LPHANDLE;
typedef HANDLE             HGLOBAL;
typedef HANDLE             HLOCAL;
typedef HANDLE             GLOBALHANDLE;
typedef HANDLE             LOCALHANDLE;
typedef INT_PTR (WINAPI *FARPROC)();
typedef INT_PTR (WINAPI *NEARPROC)();
typedef INT_PTR (WINAPI *PROC)();
DECLARE_HANDLE(HKEY);
typedef HKEY              *PHKEY;
DECLARE_HANDLE(HMETAFILE);
DECLARE_HANDLE(HINSTANCE);
typedef HINSTANCE          HMODULE;
DECLARE_HANDLE(HRGN);
DECLARE_HANDLE(HRSRC);
DECLARE_HANDLE(HSPRITE);
DECLARE_HANDLE(HLSURF);
DECLARE_HANDLE(HSTR);
DECLARE_HANDLE(HTASK);
DECLARE_HANDLE(HWINSTA);
DECLARE_HANDLE(HKL);
typedef int                HFILE;
DECLARE_HANDLE(HWND);
DECLARE_HANDLE(HHOOK);
typedef void              *HGDIOBJ;
DECLARE_HANDLE(HACCEL);
DECLARE_HANDLE(HBITMAP);
DECLARE_HANDLE(HBRUSH);
DECLARE_HANDLE(HCOLORSPACE);
DECLARE_HANDLE(HDC);
DECLARE_HANDLE(HGLRC);
DECLARE_HANDLE(HDESK);
DECLARE_HANDLE(HENHMETAFILE);
DECLARE_HANDLE(HFONT);
DECLARE_HANDLE(HICON);
DECLARE_HANDLE(HMENU);
DECLARE_HANDLE(HPALETTE);
DECLARE_HANDLE(HPEN);
DECLARE_HANDLE(HWINEVENTHOOK);
DECLARE_HANDLE(HMONITOR);
DECLARE_HANDLE(HUMPD);
typedef HICON              HCURSOR;
DECLARE_HANDLE(HDROP);
DECLARE_HANDLE(HRAWINPUT);
DECLARE_HANDLE(HPSS);
typedef HANDLE             HMUTEX;
typedef HANDLE             HMUTANT;
typedef HANDLE             HEVENT;
typedef HANDLE             HSEMAPHORE;
typedef ULONG_PTR          HCRYPTPROV;
typedef ULONG_PTR          HCRYPTKEY;
typedef ULONG_PTR          HCRYPTHASH;
typedef PVOID              DLL_DIRECTORY_COOKIE, *PDLL_DIRECTORY_COOKIE;
typedef PVOID              BCRYPT_HANDLE;
typedef PVOID              BCRYPT_ALG_HANDLE;
typedef PVOID              PSECURITY_DESCRIPTOR;
typedef PVOID              PSID;

// The records the prototypes take by pointer before their definition, and
// the callback shapes.
typedef struct _SECURITY_ATTRIBUTES SECURITY_ATTRIBUTES, *PSECURITY_ATTRIBUTES,
    *LPSECURITY_ATTRIBUTES;
typedef struct _OVERLAPPED OVERLAPPED, *POVERLAPPED, *LPOVERLAPPED;
typedef struct _SYSTEMTIME SYSTEMTIME, *PSYSTEMTIME, *LPSYSTEMTIME;
struct _EXCEPTION_POINTERS;
typedef DWORD (WINAPI *PTHREAD_START_ROUTINE)(LPVOID lpThreadParameter);
typedef PTHREAD_START_ROUTINE LPTHREAD_START_ROUTINE;
typedef VOID (WINAPI *PTIMERAPCROUTINE)(LPVOID lpArgToCompletionRoutine,
                                        DWORD dwTimerLowValue, DWORD dwTimerHighValue);
typedef BOOL (WINAPI *PHANDLER_ROUTINE)(DWORD CtrlType);
typedef LONG (WINAPI *PTOP_LEVEL_EXCEPTION_FILTER)(struct _EXCEPTION_POINTERS *ExceptionInfo);
typedef PTOP_LEVEL_EXCEPTION_FILTER LPTOP_LEVEL_EXCEPTION_FILTER;
typedef LONG (WINAPI *PVECTORED_EXCEPTION_HANDLER)(struct _EXCEPTION_POINTERS *ExceptionInfo);
typedef enum _GET_FILEEX_INFO_LEVELS {
    GetFileExInfoStandard,
    GetFileExMaxInfoLevel
} GET_FILEEX_INFO_LEVELS;
typedef struct _REASON_CONTEXT {
    ULONG Version;
    DWORD Flags;
    union {
        struct {
            HMODULE LocalizedReasonModule;
            ULONG   LocalizedReasonId;
            ULONG   ReasonStringCount;
            LPWSTR *ReasonStrings;
        } Detailed;
        LPWSTR SimpleReasonString;
    } Reason;
} REASON_CONTEXT, *PREASON_CONTEXT;
typedef enum {
    PSS_CAPTURE_NONE                              = 0x00000000,
    PSS_CAPTURE_VA_CLONE                          = 0x00000001,
    PSS_CAPTURE_RESERVED_00000002                 = 0x00000002,
    PSS_CAPTURE_HANDLES                           = 0x00000004,
    PSS_CAPTURE_HANDLE_NAME_INFORMATION           = 0x00000008,
    PSS_CAPTURE_HANDLE_BASIC_INFORMATION          = 0x00000010,
    PSS_CAPTURE_HANDLE_TYPE_SPECIFIC_INFORMATION  = 0x00000020,
    PSS_CAPTURE_HANDLE_TRACE                      = 0x00000040,
    PSS_CAPTURE_THREADS                           = 0x00000080,
    PSS_CAPTURE_THREAD_CONTEXT                    = 0x00000100,
    PSS_CAPTURE_THREAD_CONTEXT_EXTENDED           = 0x00000200,
    PSS_CAPTURE_RESERVED_00000400                 = 0x00000400,
    PSS_CAPTURE_VA_SPACE                          = 0x00000800,
    PSS_CAPTURE_VA_SPACE_SECTION_INFORMATION      = 0x00001000,
    PSS_CAPTURE_IPT_TRACE                         = 0x00002000,
    PSS_CAPTURE_RESERVED_00004000                 = 0x00004000,
    PSS_CREATE_BREAKAWAY_OPTIONAL                 = 0x04000000,
    PSS_CREATE_BREAKAWAY                          = 0x08000000,
    PSS_CREATE_FORCE_BREAKAWAY                    = 0x10000000,
    PSS_CREATE_USE_VM_ALLOCATIONS                 = 0x20000000,
    PSS_CREATE_MEASURE_PERFORMANCE                = 0x40000000,
    PSS_CREATE_RELEASE_SECTION                    = 0x80000000
} PSS_CAPTURE_FLAGS;
typedef enum {
    PSS_QUERY_PROCESS_INFORMATION         = 0,
    PSS_QUERY_VA_CLONE_INFORMATION        = 1,
    PSS_QUERY_AUXILIARY_PAGES_INFORMATION = 2,
    PSS_QUERY_VA_SPACE_INFORMATION        = 3,
    PSS_QUERY_HANDLE_INFORMATION          = 4,
    PSS_QUERY_THREAD_INFORMATION          = 5,
    PSS_QUERY_HANDLE_TRACE_INFORMATION    = 6,
    PSS_QUERY_PERFORMANCE_COUNTERS        = 7
} PSS_QUERY_INFORMATION_CLASS;

#pragma dylib(kernel32, "kernel32.dll")
#pragma binding(kernel32::VirtualAlloc,            "VirtualAlloc")
#pragma binding(kernel32::VirtualProtect,          "VirtualProtect")
#pragma binding(kernel32::VirtualFree,             "VirtualFree")
#pragma binding(kernel32::VirtualLock,             "VirtualLock")
#pragma binding(kernel32::VirtualUnlock,           "VirtualUnlock")
#pragma binding(kernel32::GetLargePageMinimum,     "GetLargePageMinimum")
#pragma binding(kernel32::GetCurrentProcessorNumber, "GetCurrentProcessorNumber")
#pragma binding(kernel32::IsProcessorFeaturePresent, "IsProcessorFeaturePresent")
#pragma binding(kernel32::GetNumaHighestNodeNumber, "GetNumaHighestNodeNumber")
#pragma binding(kernel32::GetNumaNodeProcessorMask, "GetNumaNodeProcessorMask")
#pragma binding(kernel32::LoadLibraryA,            "LoadLibraryA")
#pragma binding(kernel32::LoadLibraryExA,          "LoadLibraryExA")
#pragma binding(kernel32::LoadLibraryExW,          "LoadLibraryExW")
#pragma binding(kernel32::GetProcAddress,          "GetProcAddress")
#pragma binding(kernel32::FreeLibrary,             "FreeLibrary")
#pragma binding(kernel32::GetModuleFileNameA,      "GetModuleFileNameA")
#pragma binding(kernel32::GetCommandLineA,         "GetCommandLineA")
#pragma binding(kernel32::GetCommandLineW,         "GetCommandLineW")
#pragma binding(kernel32::GetLastError,            "GetLastError")
#pragma binding(kernel32::ExitProcess,             "ExitProcess")
#pragma binding(kernel32::Sleep,                   "Sleep")
#pragma binding(kernel32::CreateThread,            "CreateThread")
// Function-table registration for SEH-style stack unwinding.
// `RtlAddFunctionTable` registers a `RUNTIME_FUNCTION` array as
// the unwind data for a code range; `RtlDeleteFunctionTable`
// removes a previously-registered table.
#pragma binding(kernel32::RtlAddFunctionTable,     "RtlAddFunctionTable")
#pragma binding(kernel32::RtlDeleteFunctionTable,  "RtlDeleteFunctionTable")
#pragma binding(kernel32::WaitForSingleObject,     "WaitForSingleObject")
#pragma binding(kernel32::CloseHandle,             "CloseHandle")
#pragma binding(kernel32::GetExitCodeThread,       "GetExitCodeThread")
#pragma binding(kernel32::SetThreadPriority,       "SetThreadPriority")
#pragma binding(kernel32::GetThreadPriority,       "GetThreadPriority")
#pragma binding(kernel32::ExitThread,              "ExitThread")
#pragma binding(kernel32::GetCurrentThreadId,      "GetCurrentThreadId")
#pragma binding(kernel32::InitializeCriticalSection, "InitializeCriticalSection")
#pragma binding(kernel32::InitializeCriticalSectionEx, "InitializeCriticalSectionEx")
#pragma binding(kernel32::EnterCriticalSection,    "EnterCriticalSection")
#pragma binding(kernel32::LeaveCriticalSection,    "LeaveCriticalSection")
#pragma binding(kernel32::DeleteCriticalSection,   "DeleteCriticalSection")
// Thread-local storage slots indexed off the TEB. A TlsAlloc index
// names a per-thread pointer-sized slot read/written by TlsGetValue /
// TlsSetValue and released by TlsFree.
#pragma binding(kernel32::TlsAlloc,                "TlsAlloc")
#pragma binding(kernel32::TlsGetValue,             "TlsGetValue")
#pragma binding(kernel32::TlsSetValue,             "TlsSetValue")
#pragma binding(kernel32::TlsFree,                 "TlsFree")
// Fiber-local storage: slots like TlsAlloc's, each with a callback the system
// runs on a slot's non-null value when its thread exits, when the process
// ends, and, for every thread's value, when FlsFree releases the index.
#pragma binding(kernel32::FlsAlloc,                "FlsAlloc")
#pragma binding(kernel32::FlsGetValue,             "FlsGetValue")
#pragma binding(kernel32::FlsSetValue,             "FlsSetValue")
#pragma binding(kernel32::FlsFree,                 "FlsFree")
// Slim reader/writer locks and condition variables (Vista+).
#pragma binding(kernel32::InitializeSRWLock,           "InitializeSRWLock")
#pragma binding(kernel32::AcquireSRWLockExclusive,     "AcquireSRWLockExclusive")
#pragma binding(kernel32::ReleaseSRWLockExclusive,     "ReleaseSRWLockExclusive")
#pragma binding(kernel32::AcquireSRWLockShared,        "AcquireSRWLockShared")
#pragma binding(kernel32::ReleaseSRWLockShared,        "ReleaseSRWLockShared")
#pragma binding(kernel32::TryAcquireSRWLockExclusive,  "TryAcquireSRWLockExclusive")
#pragma binding(kernel32::TryAcquireSRWLockShared,     "TryAcquireSRWLockShared")
#pragma binding(kernel32::InitializeConditionVariable, "InitializeConditionVariable")
#pragma binding(kernel32::SleepConditionVariableSRW,   "SleepConditionVariableSRW")
#pragma binding(kernel32::SleepConditionVariableCS,    "SleepConditionVariableCS")
#pragma binding(kernel32::WakeConditionVariable,       "WakeConditionVariable")
#pragma binding(kernel32::WakeAllConditionVariable,    "WakeAllConditionVariable")
#pragma binding(kernel32::CreateSemaphoreA,            "CreateSemaphoreA")
#pragma binding(kernel32::CreateSemaphoreW,            "CreateSemaphoreW")
#pragma binding(kernel32::ReleaseSemaphore,            "ReleaseSemaphore")
#pragma binding(kernel32::GetCurrentThread,            "GetCurrentThread")
#pragma binding(kernel32::GetProcessTimes,             "GetProcessTimes")
#pragma binding(kernel32::CancelIoEx,                  "CancelIoEx")
#pragma binding(kernel32::GetNumberOfConsoleInputEvents, "GetNumberOfConsoleInputEvents")
#pragma binding(kernel32::SetErrorMode,                "SetErrorMode")
#pragma binding(kernel32::GetErrorMode,                "GetErrorMode")
#pragma binding(kernel32::WaitForMultipleObjects,      "WaitForMultipleObjects")
#pragma binding(kernel32::GetThreadTimes,              "GetThreadTimes")
#pragma binding(kernel32::OpenThread,                  "OpenThread")
#pragma binding(kernel32::CompareStringOrdinal,        "CompareStringOrdinal")
#pragma binding(kernel32::GetOverlappedResult,         "GetOverlappedResult")
#pragma dylib(bcrypt, "bcrypt.dll")
#pragma binding(bcrypt::BCryptGenRandom,               "BCryptGenRandom")
#pragma dylib(advapi32, "advapi32.dll")
#pragma binding(advapi32::GetUserNameW,                "GetUserNameW")
#pragma binding(advapi32::GetUserNameA,                "GetUserNameA")
#pragma binding(advapi32::ConvertStringSecurityDescriptorToSecurityDescriptorW, "ConvertStringSecurityDescriptorToSecurityDescriptorW")
#pragma binding(advapi32::ConvertStringSecurityDescriptorToSecurityDescriptorA, "ConvertStringSecurityDescriptorToSecurityDescriptorA")
// advapi32 registry API (winreg.h). The reflection-key entry points
// (RegEnable/Disable/QueryReflectionKey) are absent: callers resolve
// them at runtime through GetProcAddress, so no binding is needed.
#pragma binding(advapi32::RegCloseKey,                 "RegCloseKey")
#pragma binding(advapi32::RegConnectRegistryW,         "RegConnectRegistryW")
#pragma binding(advapi32::RegConnectRegistryA,         "RegConnectRegistryA")
#pragma binding(advapi32::RegCreateKeyW,               "RegCreateKeyW")
#pragma binding(advapi32::RegCreateKeyA,               "RegCreateKeyA")
#pragma binding(advapi32::RegCreateKeyExW,             "RegCreateKeyExW")
#pragma binding(advapi32::RegCreateKeyExA,             "RegCreateKeyExA")
#pragma binding(advapi32::RegDeleteKeyW,               "RegDeleteKeyW")
#pragma binding(advapi32::RegDeleteKeyA,               "RegDeleteKeyA")
#pragma binding(advapi32::RegDeleteKeyExW,             "RegDeleteKeyExW")
#pragma binding(advapi32::RegDeleteKeyExA,             "RegDeleteKeyExA")
#pragma binding(advapi32::RegDeleteValueW,             "RegDeleteValueW")
#pragma binding(advapi32::RegDeleteValueA,             "RegDeleteValueA")
#pragma binding(advapi32::RegDeleteTreeA,              "RegDeleteTreeA")
#pragma binding(advapi32::RegDeleteTreeW,              "RegDeleteTreeW")
#pragma binding(advapi32::RegisterEventSourceA,        "RegisterEventSourceA")
#pragma binding(advapi32::RegisterEventSourceW,        "RegisterEventSourceW")
#pragma binding(advapi32::DeregisterEventSource,       "DeregisterEventSource")
#pragma binding(advapi32::ReportEventA,                "ReportEventA")
#pragma binding(advapi32::ReportEventW,                "ReportEventW")
#pragma binding(advapi32::RegEnumKeyExW,               "RegEnumKeyExW")
#pragma binding(advapi32::RegEnumKeyExA,               "RegEnumKeyExA")
#pragma binding(advapi32::RegEnumValueW,               "RegEnumValueW")
#pragma binding(advapi32::RegEnumValueA,               "RegEnumValueA")
#pragma binding(advapi32::RegFlushKey,                 "RegFlushKey")
#pragma binding(advapi32::RegLoadKeyW,                 "RegLoadKeyW")
#pragma binding(advapi32::RegLoadKeyA,                 "RegLoadKeyA")
#pragma binding(advapi32::RegOpenKeyExW,               "RegOpenKeyExW")
#pragma binding(advapi32::RegOpenKeyExA,               "RegOpenKeyExA")
#pragma binding(advapi32::RegQueryInfoKeyW,            "RegQueryInfoKeyW")
#pragma binding(advapi32::RegQueryInfoKeyA,            "RegQueryInfoKeyA")
#pragma binding(advapi32::RegQueryValueExW,            "RegQueryValueExW")
#pragma binding(advapi32::RegQueryValueExA,            "RegQueryValueExA")
#pragma binding(advapi32::RegSaveKeyW,                 "RegSaveKeyW")
#pragma binding(advapi32::RegSaveKeyA,                 "RegSaveKeyA")
#pragma binding(advapi32::RegSetValueExW,              "RegSetValueExW")
#pragma binding(advapi32::RegSetValueExA,              "RegSetValueExA")
#pragma dylib(pathcch, "api-ms-win-core-path-l1-1-0.dll")
#pragma binding(pathcch::PathCchSkipRoot,              "PathCchSkipRoot")
#pragma binding(pathcch::PathCchCombineEx,             "PathCchCombineEx")
#pragma dylib(version, "version.dll")
#pragma binding(version::GetFileVersionInfoSizeW,      "GetFileVersionInfoSizeW")
#pragma binding(version::GetFileVersionInfoSizeA,      "GetFileVersionInfoSizeA")
#pragma binding(version::GetFileVersionInfoW,          "GetFileVersionInfoW")
#pragma binding(version::GetFileVersionInfoA,          "GetFileVersionInfoA")
#pragma binding(version::VerQueryValueW,               "VerQueryValueW")
#pragma binding(version::VerQueryValueA,               "VerQueryValueA")
#pragma binding(kernel32::GetACP,                      "GetACP")
#pragma binding(kernel32::GetOEMCP,                    "GetOEMCP")
#pragma binding(kernel32::GetLocaleInfoA,              "GetLocaleInfoA")
#pragma binding(kernel32::GetFinalPathNameByHandleW,   "GetFinalPathNameByHandleW")
#pragma binding(kernel32::GetFinalPathNameByHandleA,   "GetFinalPathNameByHandleA")
#pragma binding(kernel32::CreateWaitableTimerExW,      "CreateWaitableTimerExW")
#pragma binding(kernel32::ConnectNamedPipe,            "ConnectNamedPipe")
#pragma binding(kernel32::GetCurrentThreadStackLimits, "GetCurrentThreadStackLimits")
#pragma binding(kernel32::SetThreadStackGuarantee,     "SetThreadStackGuarantee")
#pragma binding(kernel32::GetModuleFileNameW,          "GetModuleFileNameW")
#pragma binding(kernel32::GetFileType,                 "GetFileType")
#pragma binding(kernel32::GetFileInformationByHandle,  "GetFileInformationByHandle")
#pragma binding(kernel32::GetFileInformationByHandleEx, "GetFileInformationByHandleEx")
#pragma binding(kernel32::SetFileInformationByHandle,  "SetFileInformationByHandle")
#pragma binding(kernel32::GetHandleInformation,        "GetHandleInformation")
#pragma binding(kernel32::SetHandleInformation,        "SetHandleInformation")
#pragma binding(kernel32::GetNamedPipeHandleStateW,    "GetNamedPipeHandleStateW")
#pragma binding(kernel32::GetNamedPipeHandleStateA,    "GetNamedPipeHandleStateA")
#pragma binding(kernel32::SetNamedPipeHandleState,     "SetNamedPipeHandleState")
#pragma binding(kernel32::CreatePipe,                  "CreatePipe")
#pragma binding(kernel32::DeviceIoControl,             "DeviceIoControl")
#pragma binding(kernel32::CreateHardLinkW,             "CreateHardLinkW")
#pragma binding(kernel32::CreateHardLinkA,             "CreateHardLinkA")
#pragma binding(kernel32::CreateSymbolicLinkW,         "CreateSymbolicLinkW")
#pragma binding(kernel32::CreateSymbolicLinkA,         "CreateSymbolicLinkA")
#pragma binding(kernel32::MoveFileW,                   "MoveFileW")
#pragma binding(kernel32::MoveFileA,                   "MoveFileA")
#pragma binding(kernel32::MoveFileExW,                 "MoveFileExW")
#pragma binding(kernel32::MoveFileExA,                 "MoveFileExA")
#pragma binding(kernel32::CopyFileW,                   "CopyFileW")
#pragma binding(kernel32::CopyFileA,                   "CopyFileA")
#pragma binding(kernel32::GlobalMemoryStatusEx,        "GlobalMemoryStatusEx")
#pragma binding(kernel32::SetEnvironmentVariableW,     "SetEnvironmentVariableW")
#pragma binding(kernel32::SetEnvironmentVariableA,     "SetEnvironmentVariableA")
#pragma binding(kernel32::GetDriveTypeW,               "GetDriveTypeW")
#pragma binding(kernel32::GetDriveTypeA,               "GetDriveTypeA")
#pragma binding(kernel32::GetDiskFreeSpaceExW,         "GetDiskFreeSpaceExW")
#pragma binding(kernel32::GetDiskFreeSpaceExA,         "GetDiskFreeSpaceExA")
#pragma binding(kernel32::GetLogicalDriveStringsW,     "GetLogicalDriveStringsW")
#pragma binding(kernel32::GetVolumePathNameW,          "GetVolumePathNameW")
#pragma binding(kernel32::GetVolumePathNamesForVolumeNameW, "GetVolumePathNamesForVolumeNameW")
#pragma binding(kernel32::FindFirstVolumeW,            "FindFirstVolumeW")
#pragma binding(kernel32::FindNextVolumeW,             "FindNextVolumeW")
#pragma binding(kernel32::FindVolumeClose,             "FindVolumeClose")
#pragma binding(kernel32::GetActiveProcessorCount,     "GetActiveProcessorCount")
#pragma binding(kernel32::OpenProcess,                 "OpenProcess")
#pragma binding(kernel32::AddDllDirectory,             "AddDllDirectory")
#pragma binding(kernel32::RemoveDllDirectory,          "RemoveDllDirectory")
#pragma binding(kernel32::SetWaitableTimer,            "SetWaitableTimer")
#pragma binding(kernel32::SetWaitableTimerEx,          "SetWaitableTimerEx")
#pragma binding(kernel32::GetStringTypeW,              "GetStringTypeW")
#pragma binding(kernel32::PssCaptureSnapshot,          "PssCaptureSnapshot")
#pragma binding(kernel32::PssFreeSnapshot,             "PssFreeSnapshot")
#pragma binding(kernel32::PssQuerySnapshot,            "PssQuerySnapshot")
// Process / named-pipe / synchronization surface (processthreadsapi.h,
// namedpipeapi.h, memoryapi.h, fileapi.h, winbase.h).
#pragma binding(kernel32::CreateNamedPipeW,            "CreateNamedPipeW")
#pragma binding(kernel32::WaitNamedPipeW,              "WaitNamedPipeW")
#pragma binding(kernel32::PeekNamedPipe,               "PeekNamedPipe")
#pragma binding(kernel32::GetExitCodeProcess,          "GetExitCodeProcess")
#pragma binding(kernel32::ResumeThread,                "ResumeThread")
#pragma binding(kernel32::TerminateThread,             "TerminateThread")
#pragma binding(kernel32::GetVersion,                  "GetVersion")
#pragma binding(kernel32::GetTickCount64,              "GetTickCount64")
#pragma binding(kernel32::GetLongPathNameW,            "GetLongPathNameW")
#pragma binding(kernel32::GetLongPathNameA,            "GetLongPathNameA")
#pragma binding(kernel32::GetShortPathNameW,           "GetShortPathNameW")
#pragma binding(kernel32::OpenFileMappingW,            "OpenFileMappingW")
#pragma binding(kernel32::VirtualQuery,                "VirtualQuery")
#pragma binding(kernel32::CopyFile2,                   "CopyFile2")
#pragma binding(kernel32::NeedCurrentDirectoryForExePathW, "NeedCurrentDirectoryForExePathW")
#pragma binding(kernel32::NeedCurrentDirectoryForExePathA, "NeedCurrentDirectoryForExePathA")
#pragma binding(kernel32::LCMapStringEx,               "LCMapStringEx")
#pragma binding(kernel32::InitializeProcThreadAttributeList, "InitializeProcThreadAttributeList")
#pragma binding(kernel32::UpdateProcThreadAttribute,   "UpdateProcThreadAttribute")
#pragma binding(kernel32::DeleteProcThreadAttributeList, "DeleteProcThreadAttributeList")
// Token-privilege surface (processthreadsapi.h / securitybaseapi.h).
#pragma binding(advapi32::OpenProcessToken,            "OpenProcessToken")
#pragma binding(advapi32::LookupPrivilegeValueA,       "LookupPrivilegeValueA")
#pragma binding(advapi32::LookupPrivilegeValueW,       "LookupPrivilegeValueW")
#pragma binding(advapi32::AdjustTokenPrivileges,       "AdjustTokenPrivileges")

#define INFINITE        0xFFFFFFFF
#define WAIT_OBJECT_0   0
#define TRUE            1
#define FALSE           0
// CRITICAL_SECTION is a 40-byte opaque struct on x64; allocate 64
// for safety / future fields.
#define CRITICAL_SECTION_SIZE 64

// Slim reader/writer lock, condition variable and one-time initialization
// (Vista+): pointer-sized opaque values.
typedef struct _RTL_SRWLOCK { PVOID Ptr; } RTL_SRWLOCK, *PRTL_SRWLOCK;
typedef RTL_SRWLOCK SRWLOCK, *PSRWLOCK;
#define RTL_SRWLOCK_INIT {0}
#define SRWLOCK_INIT RTL_SRWLOCK_INIT
typedef struct _RTL_CONDITION_VARIABLE { PVOID Ptr; } RTL_CONDITION_VARIABLE,
    *PRTL_CONDITION_VARIABLE;
typedef RTL_CONDITION_VARIABLE CONDITION_VARIABLE, *PCONDITION_VARIABLE;
#define CONDITION_VARIABLE_INIT {0}
typedef struct _RTL_RUN_ONCE { PVOID Ptr; } RTL_RUN_ONCE, *PRTL_RUN_ONCE;
typedef RTL_RUN_ONCE INIT_ONCE;
typedef PRTL_RUN_ONCE PINIT_ONCE, LPINIT_ONCE;
#define INIT_ONCE_STATIC_INIT {0}

typedef struct _LIST_ENTRY {
    struct _LIST_ENTRY *Flink;
    struct _LIST_ENTRY *Blink;
} LIST_ENTRY, *PLIST_ENTRY, *PRLIST_ENTRY;

typedef struct _RTL_CRITICAL_SECTION_DEBUG {
    WORD Type;
    WORD CreatorBackTraceIndex;
    struct _RTL_CRITICAL_SECTION *CriticalSection;
    LIST_ENTRY ProcessLocksList;
    DWORD EntryCount;
    DWORD ContentionCount;
    DWORD Flags;
    WORD CreatorBackTraceIndexHigh;
    WORD Identifier;
} RTL_CRITICAL_SECTION_DEBUG, *PRTL_CRITICAL_SECTION_DEBUG, RTL_RESOURCE_DEBUG,
    *PRTL_RESOURCE_DEBUG;

// Layout matches RTL_CRITICAL_SECTION so the type embeds at the right
// size inside other structures (x64: 40 bytes).
typedef struct _RTL_CRITICAL_SECTION {
    PRTL_CRITICAL_SECTION_DEBUG DebugInfo;
    LONG      LockCount;
    LONG      RecursionCount;
    HANDLE    OwningThread;
    HANDLE    LockSemaphore;
    ULONG_PTR SpinCount;
} RTL_CRITICAL_SECTION, *PRTL_CRITICAL_SECTION;
typedef RTL_CRITICAL_SECTION CRITICAL_SECTION;
typedef PRTL_CRITICAL_SECTION PCRITICAL_SECTION, LPCRITICAL_SECTION;

// 128-bit volume-relative file identifier, per the Windows SDK.
typedef struct _FILE_ID_128 { BYTE Identifier[16]; } FILE_ID_128, *PFILE_ID_128;

// The anonymous struct is first, matching the Win32 header: a nested
// aggregate initializer (`{{lo, hi}}`) fills it, and `.LowPart` /
// `.HighPart` reach it directly. The named `u` struct overlaps at offset 0.
union _LARGE_INTEGER {
    struct {
        DWORD LowPart;
        LONG  HighPart;
    };
    struct {
        DWORD LowPart;
        LONG  HighPart;
    } u;
    LONGLONG QuadPart;
};

union _ULARGE_INTEGER {
    struct {
        DWORD LowPart;
        DWORD HighPart;
    };
    struct {
        DWORD LowPart;
        DWORD HighPart;
    } u;
    ULONGLONG QuadPart;
};

typedef union _LARGE_INTEGER  LARGE_INTEGER;
typedef union _ULARGE_INTEGER ULARGE_INTEGER;
typedef union _LARGE_INTEGER  *PLARGE_INTEGER;
typedef union _ULARGE_INTEGER *PULARGE_INTEGER;

// OVERLAPPED (minwinbase.h): the offset pair overlays `Pointer`.
struct _OVERLAPPED {
    ULONG_PTR Internal;
    ULONG_PTR InternalHigh;
    union {
        struct {
            DWORD Offset;
            DWORD OffsetHigh;
        };
        PVOID Pointer;
    };
    HANDLE hEvent;
};

// SYSTEM_INFO (sysinfoapi.h): the OEM id overlays the processor pair.
struct _SYSTEM_INFO {
    union {
        DWORD dwOemId;
        struct {
            WORD wProcessorArchitecture;
            WORD wReserved;
        };
    };
    DWORD     dwPageSize;
    LPVOID    lpMinimumApplicationAddress;
    LPVOID    lpMaximumApplicationAddress;
    DWORD_PTR dwActiveProcessorMask;
    DWORD     dwNumberOfProcessors;
    DWORD     dwProcessorType;
    DWORD     dwAllocationGranularity;
    WORD      wProcessorLevel;
    WORD      wProcessorRevision;
};
typedef struct _SYSTEM_INFO SYSTEM_INFO;
typedef struct _SYSTEM_INFO *LPSYSTEM_INFO;

// MEMORYSTATUSEX (sysinfoapi.h): physical and virtual memory counts.
typedef struct _MEMORYSTATUSEX {
    DWORD     dwLength;
    DWORD     dwMemoryLoad;
    DWORDLONG ullTotalPhys;
    DWORDLONG ullAvailPhys;
    DWORDLONG ullTotalPageFile;
    DWORDLONG ullAvailPageFile;
    DWORDLONG ullTotalVirtual;
    DWORDLONG ullAvailVirtual;
    DWORDLONG ullAvailExtendedVirtual;
} MEMORYSTATUSEX, *LPMEMORYSTATUSEX;

// Processor groups (winnt.h): a group's affinity mask and a processor's
// group and number.
typedef ULONG_PTR KAFFINITY;
typedef struct _GROUP_AFFINITY {
    KAFFINITY Mask;
    WORD Group;
    WORD Reserved[3];
} GROUP_AFFINITY, *PGROUP_AFFINITY;
typedef struct _PROCESSOR_NUMBER {
    WORD Group;
    BYTE Number;
    BYTE Reserved;
} PROCESSOR_NUMBER, *PPROCESSOR_NUMBER;

// Function-table entries (winnt.h): the x64 entry names its unwind info,
// the AArch64 entry packs the unwind codes into the second word.
typedef struct _IMAGE_RUNTIME_FUNCTION_ENTRY {
    DWORD BeginAddress;
    DWORD EndAddress;
    union {
        DWORD UnwindInfoAddress;
        DWORD UnwindData;
    };
} _IMAGE_RUNTIME_FUNCTION_ENTRY, *_PIMAGE_RUNTIME_FUNCTION_ENTRY;
typedef struct _IMAGE_ARM64_RUNTIME_FUNCTION_ENTRY {
    DWORD BeginAddress;
    union {
        DWORD UnwindData;
        struct {
            DWORD Flag : 2;
            DWORD FunctionLength : 11;
            DWORD RegF : 3;
            DWORD RegI : 4;
            DWORD H : 1;
            DWORD CR : 2;
            DWORD FrameSize : 9;
        };
    };
} IMAGE_ARM64_RUNTIME_FUNCTION_ENTRY, *PIMAGE_ARM64_RUNTIME_FUNCTION_ENTRY;
#ifdef __aarch64__
typedef IMAGE_ARM64_RUNTIME_FUNCTION_ENTRY IMAGE_RUNTIME_FUNCTION_ENTRY,
    *PIMAGE_RUNTIME_FUNCTION_ENTRY;
#else
typedef _IMAGE_RUNTIME_FUNCTION_ENTRY IMAGE_RUNTIME_FUNCTION_ENTRY, *PIMAGE_RUNTIME_FUNCTION_ENTRY;
#endif
typedef IMAGE_RUNTIME_FUNCTION_ENTRY RUNTIME_FUNCTION, *PRUNTIME_FUNCTION;

// FILETIME / SYSTEMTIME -- file timestamps and broken-down local
// time. Layout
// matches the Win64 ABI byte-for-byte so kernel32 calls writing
// these can hand back results c5 can read.
struct _FILETIME {
    DWORD dwLowDateTime;
    DWORD dwHighDateTime;
};
typedef struct _FILETIME FILETIME;
typedef struct _FILETIME *LPFILETIME;
typedef struct _FILETIME *PFILETIME;

// File-information structures the path / stat layer reads field by field.
typedef struct _BY_HANDLE_FILE_INFORMATION {
    DWORD    dwFileAttributes;
    FILETIME ftCreationTime;
    FILETIME ftLastAccessTime;
    FILETIME ftLastWriteTime;
    DWORD    dwVolumeSerialNumber;
    DWORD    nFileSizeHigh;
    DWORD    nFileSizeLow;
    DWORD    nNumberOfLinks;
    DWORD    nFileIndexHigh;
    DWORD    nFileIndexLow;
} BY_HANDLE_FILE_INFORMATION, *PBY_HANDLE_FILE_INFORMATION, *LPBY_HANDLE_FILE_INFORMATION;
typedef struct _FILE_BASIC_INFO {
    LARGE_INTEGER CreationTime;
    LARGE_INTEGER LastAccessTime;
    LARGE_INTEGER LastWriteTime;
    LARGE_INTEGER ChangeTime;
    DWORD         FileAttributes;
} FILE_BASIC_INFO;
typedef struct _FILE_ID_INFO {
    ULONGLONG   VolumeSerialNumber;
    FILE_ID_128 FileId;
} FILE_ID_INFO;
typedef struct _FILE_ATTRIBUTE_TAG_INFO {
    DWORD FileAttributes;
    DWORD ReparseTag;
} FILE_ATTRIBUTE_TAG_INFO;
typedef struct _VS_FIXEDFILEINFO {
    DWORD dwSignature;
    DWORD dwStrucVersion;
    DWORD dwFileVersionMS;
    DWORD dwFileVersionLS;
    DWORD dwProductVersionMS;
    DWORD dwProductVersionLS;
    DWORD dwFileFlagsMask;
    DWORD dwFileFlags;
    DWORD dwFileOS;
    DWORD dwFileType;
    DWORD dwFileSubtype;
    DWORD dwFileDateMS;
    DWORD dwFileDateLS;
} VS_FIXEDFILEINFO;
typedef struct _GUID {
    DWORD Data1;
    WORD  Data2;
    WORD  Data3;
    BYTE  Data4[8];
} GUID;
typedef GUID UUID;
typedef GUID *LPGUID;
typedef struct _nlsversioninfo {
    DWORD dwNLSVersionInfoSize;
    DWORD dwNLSVersion;
    DWORD dwDefinedVersion;
    DWORD dwEffectiveId;
    GUID  guidCustomVersion;
} NLSVERSIONINFO, *LPNLSVERSIONINFO;
struct _SECURITY_ATTRIBUTES {
    DWORD  nLength;
    LPVOID lpSecurityDescriptor;
    BOOL   bInheritHandle;
};

// STARTUPINFOW / STARTUPINFOEXW / PROCESS_INFORMATION (processthreadsapi.h).
// Field order and widths match the Win64 ABI: STARTUPINFOW is passed by
// pointer to CreateProcessW, so the kernel reads each field at its native
// offset. cbReserved2 / lpReserved2 sit between wShowWindow and hStdInput as
// the SDK lays them out (a WORD then 4 bytes padding then an 8-byte pointer).
typedef struct _STARTUPINFOW {
    DWORD  cb;
    LPWSTR lpReserved;
    LPWSTR lpDesktop;
    LPWSTR lpTitle;
    DWORD  dwX;
    DWORD  dwY;
    DWORD  dwXSize;
    DWORD  dwYSize;
    DWORD  dwXCountChars;
    DWORD  dwYCountChars;
    DWORD  dwFillAttribute;
    DWORD  dwFlags;
    WORD   wShowWindow;
    WORD   cbReserved2;
    LPBYTE lpReserved2;
    HANDLE hStdInput;
    HANDLE hStdOutput;
    HANDLE hStdError;
} STARTUPINFOW;
typedef struct _STARTUPINFOW *LPSTARTUPINFOW;
typedef struct _STARTUPINFOA {
    DWORD  cb;
    LPSTR  lpReserved;
    LPSTR  lpDesktop;
    LPSTR  lpTitle;
    DWORD  dwX;
    DWORD  dwY;
    DWORD  dwXSize;
    DWORD  dwYSize;
    DWORD  dwXCountChars;
    DWORD  dwYCountChars;
    DWORD  dwFillAttribute;
    DWORD  dwFlags;
    WORD   wShowWindow;
    WORD   cbReserved2;
    LPBYTE lpReserved2;
    HANDLE hStdInput;
    HANDLE hStdOutput;
    HANDLE hStdError;
} STARTUPINFOA, *LPSTARTUPINFOA;

// Opaque process-thread attribute list. CreateProcessW reads the bytes;
// callers only ever pass a pointer obtained from
// InitializeProcThreadAttributeList.
typedef struct _PROC_THREAD_ATTRIBUTE_LIST PROC_THREAD_ATTRIBUTE_LIST;
typedef PROC_THREAD_ATTRIBUTE_LIST *LPPROC_THREAD_ATTRIBUTE_LIST;

typedef struct _STARTUPINFOEXW {
    STARTUPINFOW                 StartupInfo;
    LPPROC_THREAD_ATTRIBUTE_LIST lpAttributeList;
} STARTUPINFOEXW;
typedef struct _STARTUPINFOEXW *LPSTARTUPINFOEXW;
typedef struct _STARTUPINFOEXA {
    STARTUPINFOA                 StartupInfo;
    LPPROC_THREAD_ATTRIBUTE_LIST lpAttributeList;
} STARTUPINFOEXA, *LPSTARTUPINFOEXA;

typedef struct _PROCESS_INFORMATION {
    HANDLE hProcess;
    HANDLE hThread;
    DWORD  dwProcessId;
    DWORD  dwThreadId;
} PROCESS_INFORMATION;
typedef struct _PROCESS_INFORMATION *LPPROCESS_INFORMATION;
typedef struct _PROCESS_INFORMATION *PPROCESS_INFORMATION;

// Token-privilege structures (winnt.h). LUID is the locally-unique 64-bit
// identifier a privilege is named by; TOKEN_PRIVILEGES carries a
// variable-length Privileges array (declared [1]; callers overallocate).
typedef struct _LUID {
    DWORD LowPart;
    LONG  HighPart;
} LUID;
typedef struct _LUID *PLUID;
typedef struct _LUID_AND_ATTRIBUTES {
    LUID  Luid;
    DWORD Attributes;
} LUID_AND_ATTRIBUTES;
typedef struct _TOKEN_PRIVILEGES {
    DWORD               PrivilegeCount;
    LUID_AND_ATTRIBUTES Privileges[1];
} TOKEN_PRIVILEGES;
typedef struct _TOKEN_PRIVILEGES *PTOKEN_PRIVILEGES;

// MEMORY_BASIC_INFORMATION (winnt.h) populated by VirtualQuery; Win64
// layout is 48 bytes with the trailing PartitionId on recent SDKs.
typedef struct _MEMORY_BASIC_INFORMATION {
    PVOID  BaseAddress;
    PVOID  AllocationBase;
    DWORD  AllocationProtect;
    WORD   PartitionId;
    SIZE_T RegionSize;
    DWORD  State;
    DWORD  Protect;
    DWORD  Type;
} MEMORY_BASIC_INFORMATION;
typedef struct _MEMORY_BASIC_INFORMATION *PMEMORY_BASIC_INFORMATION;

// COPYFILE2_EXTENDED_PARAMETERS (winbase.h) passed by pointer to CopyFile2,
// whose progress routine takes the copy engine's message.
typedef enum _COPYFILE2_MESSAGE_ACTION {
    COPYFILE2_PROGRESS_CONTINUE = 0,
    COPYFILE2_PROGRESS_CANCEL,
    COPYFILE2_PROGRESS_STOP,
    COPYFILE2_PROGRESS_QUIET,
    COPYFILE2_PROGRESS_PAUSE
} COPYFILE2_MESSAGE_ACTION;
typedef struct COPYFILE2_MESSAGE COPYFILE2_MESSAGE;
typedef COPYFILE2_MESSAGE_ACTION (*PCOPYFILE2_PROGRESS_ROUTINE)(
    const COPYFILE2_MESSAGE *pMessage, PVOID pvCallbackContext);
typedef struct _COPYFILE2_EXTENDED_PARAMETERS {
    DWORD  dwSize;
    DWORD  dwCopyFlags;
    BOOL  *pfCancel;
    PCOPYFILE2_PROGRESS_ROUTINE pProgressRoutine;
    PVOID  pvCallbackContext;
} COPYFILE2_EXTENDED_PARAMETERS;
typedef struct _FILE_FS_PERSISTENT_VOLUME_INFORMATION {
    ULONG VolumeFlags;
    ULONG FlagMask;
    ULONG Version;
    ULONG Reserved;
} FILE_FS_PERSISTENT_VOLUME_INFORMATION;
typedef struct _OSVERSIONINFOEXW {
    DWORD          dwOSVersionInfoSize;
    DWORD          dwMajorVersion;
    DWORD          dwMinorVersion;
    DWORD          dwBuildNumber;
    DWORD          dwPlatformId;
    unsigned short szCSDVersion[128];
    WORD           wServicePackMajor;
    WORD           wServicePackMinor;
    WORD           wSuiteMask;
    unsigned char  wProductType;
    unsigned char  wReserved;
} OSVERSIONINFOEXW;
typedef struct _OSVERSIONINFOEXW *LPOSVERSIONINFOEXW;
typedef struct _OSVERSIONINFOEXW *POSVERSIONINFOEXW;
typedef struct _OSVERSIONINFOEXA {
    DWORD          dwOSVersionInfoSize;
    DWORD          dwMajorVersion;
    DWORD          dwMinorVersion;
    DWORD          dwBuildNumber;
    DWORD          dwPlatformId;
    CHAR           szCSDVersion[128];
    WORD           wServicePackMajor;
    WORD           wServicePackMinor;
    WORD           wSuiteMask;
    unsigned char  wProductType;
    unsigned char  wReserved;
} OSVERSIONINFOEXA;
typedef struct _OSVERSIONINFOEXA *LPOSVERSIONINFOEXA;
typedef struct _OSVERSIONINFOEXA *POSVERSIONINFOEXA;

// OSVERSIONINFOA / OSVERSIONINFOW -- a program reads `dwPlatformId`
// out of the struct after a `GetVersionEx*` call. The other fields
// are present for layout fidelity (so the kernel32 callee writes
// the platform id at the offset c5 reads from). The W variant
// uses an `unsigned short` szCSDVersion[128] to mirror the wchar_t
// shape on real Windows -- c5 doesn't have wchar_t but our
// LPWSTR is `unsigned short *`, so the inline array follows the
// same convention.
struct _OSVERSIONINFOA {
    DWORD dwOSVersionInfoSize;
    DWORD dwMajorVersion;
    DWORD dwMinorVersion;
    DWORD dwBuildNumber;
    DWORD dwPlatformId;
    char  szCSDVersion[128];
};
typedef struct _OSVERSIONINFOA OSVERSIONINFOA;
typedef struct _OSVERSIONINFOA *LPOSVERSIONINFOA;
typedef struct _OSVERSIONINFOA *POSVERSIONINFOA;

struct _OSVERSIONINFOW {
    DWORD dwOSVersionInfoSize;
    DWORD dwMajorVersion;
    DWORD dwMinorVersion;
    DWORD dwBuildNumber;
    DWORD dwPlatformId;
    unsigned short szCSDVersion[128];
};
typedef struct _OSVERSIONINFOW OSVERSIONINFOW;
typedef struct _OSVERSIONINFOW *LPOSVERSIONINFOW;
typedef struct _OSVERSIONINFOW *POSVERSIONINFOW;

#define VER_PLATFORM_WIN32s         0
#define VER_PLATFORM_WIN32_WINDOWS  1
#define VER_PLATFORM_WIN32_NT       2

// VerifyVersionInfo type masks and comparison operators (winnt.h).
// VER_SET_CONDITION folds an operator into the condition mask via
// VerSetConditionMask.
#define VER_MINORVERSION     0x0000001
#define VER_MAJORVERSION     0x0000002
#define VER_BUILDNUMBER      0x0000004
#define VER_PLATFORMID       0x0000008
#define VER_SERVICEPACKMINOR 0x0000010
#define VER_SERVICEPACKMAJOR 0x0000020
#define VER_SUITENAME        0x0000040
#define VER_PRODUCT_TYPE     0x0000080
#define VER_EQUAL            1
#define VER_GREATER          2
#define VER_GREATER_EQUAL    3
#define VER_LESS             4
#define VER_LESS_EQUAL       5
#define VER_AND              6
#define VER_OR               7
#define VER_SET_CONDITION(mask, type, cond) \
    ((mask) = VerSetConditionMask((mask), (type), (cond)))

// GetComputerNameExW name selector (sysinfoapi.h) and the NetBIOS
// name length cap (winbase.h).
#define MAX_COMPUTERNAME_LENGTH 15
typedef enum _COMPUTER_NAME_FORMAT {
    ComputerNameNetBIOS,
    ComputerNameDnsHostname,
    ComputerNameDnsDomain,
    ComputerNameDnsFullyQualified,
    ComputerNamePhysicalNetBIOS,
    ComputerNamePhysicalDnsHostname,
    ComputerNamePhysicalDnsDomain,
    ComputerNamePhysicalDnsFullyQualified,
    ComputerNameMax
} COMPUTER_NAME_FORMAT;

// Codepage / API constants, pinned by the platform: plain integer
// arguments to `MultiByteToWideChar` / `WideCharToMultiByte` and
// the file/lock APIs.
#define CP_ACP              0
#define CP_OEMCP            1
#define CP_UTF8             65001
#define MB_ERR_INVALID_CHARS 0x00000008
#define WC_ERR_INVALID_CHARS 0x00000080
#define WC_NO_BEST_FIT_CHARS 0x00000400

// File access / share / creation flags.
#define GENERIC_READ        0x80000000
#define GENERIC_WRITE       0x40000000
#define GENERIC_EXECUTE     0x20000000
#define GENERIC_ALL         0x10000000
#define MAXIMUM_ALLOWED     0x02000000
#define FILE_READ_DATA      0x00000001
#define FILE_EXECUTE        0x00000020
#define SYNCHRONIZE         0x00100000
#define FILE_SHARE_READ     0x00000001
#define FILE_SHARE_WRITE    0x00000002
#define FILE_SHARE_DELETE   0x00000004
#define CREATE_NEW          1
#define CREATE_ALWAYS       2
#define OPEN_EXISTING       3
#define OPEN_ALWAYS         4
#define TRUNCATE_EXISTING   5
#define FILE_ATTRIBUTE_READONLY        0x00000001
#define FILE_ATTRIBUTE_HIDDEN          0x00000002
#define FILE_ATTRIBUTE_SYSTEM          0x00000004
#define FILE_ATTRIBUTE_DIRECTORY       0x00000010
#define FILE_ATTRIBUTE_ARCHIVE         0x00000020
#define FILE_ATTRIBUTE_DEVICE          0x00000040
#define FILE_ATTRIBUTE_NORMAL          0x00000080
#define FILE_ATTRIBUTE_TEMPORARY       0x00000100
#define FILE_ATTRIBUTE_SPARSE_FILE     0x00000200
#define FILE_ATTRIBUTE_REPARSE_POINT   0x00000400
#define FILE_ATTRIBUTE_COMPRESSED      0x00000800
#define FILE_ATTRIBUTE_OFFLINE         0x00001000
#define FILE_ATTRIBUTE_NOT_CONTENT_INDEXED 0x00002000
#define FILE_ATTRIBUTE_ENCRYPTED       0x00004000
#define FILE_FLAG_RANDOM_ACCESS        0x10000000
#define FILE_FLAG_OVERLAPPED           0x40000000
#define FILE_FLAG_WRITE_THROUGH        0x80000000
#define FILE_FLAG_DELETE_ON_CLOSE      0x04000000
#define FILE_FLAG_BACKUP_SEMANTICS     0x02000000
#define FILE_FLAG_POSIX_SEMANTICS      0x01000000
#define FILE_FLAG_OPEN_REPARSE_POINT   0x00200000
#define FILE_FLAG_OPEN_NO_RECALL       0x00100000
#define FILE_FLAG_NO_BUFFERING         0x20000000
#define FILE_FLAG_SEQUENTIAL_SCAN      0x08000000
#define FILE_WRITE_ATTRIBUTES          0x100
#define FILE_READ_ATTRIBUTES           0x80
#define INVALID_HANDLE_VALUE           ((HANDLE)-1)
#define INVALID_FILE_ATTRIBUTES        0xFFFFFFFF
#define INVALID_SET_FILE_POINTER       0xFFFFFFFF
#define FILE_BEGIN          0
#define FILE_CURRENT        1
#define FILE_END            2

// Memory protection / map-view flags.
#define PAGE_NOACCESS       0x01
#define PAGE_READONLY       0x02
#define PAGE_READWRITE      0x04
#define PAGE_WRITECOPY      0x08
#define PAGE_EXECUTE        0x10
#define PAGE_EXECUTE_READ   0x20
#define PAGE_EXECUTE_READWRITE 0x40

// VirtualAlloc / VirtualFree allocation-type flags.
#define MEM_COMMIT          0x00001000
#define MEM_RESERVE         0x00002000
#define MEM_DECOMMIT        0x00004000
#define MEM_RELEASE         0x00008000
#define MEM_RESET           0x00080000
#define MEM_TOP_DOWN        0x00100000
#define MEM_LARGE_PAGES     0x20000000

// Section / process / event access masks.
#define SECTION_ALL_ACCESS  0x000F001FUL
#define PROCESS_ALL_ACCESS  0x001FFFFFUL
#define THREAD_ALL_ACCESS   0x001FFFFFUL
#define EVENT_ALL_ACCESS    0x001F0003UL
#define EVENT_MODIFY_STATE  0x00000002UL
#define SEC_IMAGE           0x01000000UL
#define FILE_MAP_READ       0x0004
#define FILE_MAP_WRITE      0x0002
#define FILE_MAP_COPY       0x0001
#define SECTION_MAP_READ    FILE_MAP_READ
#define SECTION_MAP_WRITE   FILE_MAP_WRITE

// LockFile / LockFileEx control bits.
#define LOCKFILE_FAIL_IMMEDIATELY 0x00000001
#define LOCKFILE_EXCLUSIVE_LOCK   0x00000002

// FormatMessage flag bits.
#define FORMAT_MESSAGE_ALLOCATE_BUFFER 0x00000100
#define FORMAT_MESSAGE_FROM_SYSTEM     0x00001000
#define FORMAT_MESSAGE_IGNORE_INSERTS  0x00000200
#define FORMAT_MESSAGE_FROM_HMODULE    0x00000800
#define FORMAT_MESSAGE_ARGUMENT_ARRAY  0x00002000
#define FORMAT_MESSAGE_MAX_WIDTH_MASK  0x000000FF
#define LANG_NEUTRAL                   0
#define SUBLANG_DEFAULT                1

// Heap function flags.
#define HEAP_NO_SERIALIZE              0x00000001
#define HEAP_GENERATE_EXCEPTIONS       0x00000004
#define HEAP_ZERO_MEMORY               0x00000008
#define HEAP_REALLOC_IN_PLACE_ONLY     0x00000010

// Win32 system error codes are in <winerror.h> (included above).
#define WAIT_TIMEOUT                   258
#define SEM_FAILCRITICALERRORS         0x0001
#define THREAD_QUERY_LIMITED_INFORMATION 0x0800
#define FILE_ATTRIBUTE_VIRTUAL         0x00010000
#define STATUS_CONTROL_C_EXIT          0xC000013A
#define ERROR_SEVERITY_ERROR           0xC0000000
#define CP_UTF7                        65000
#define CP_UTF8                        65001
#define IO_REPARSE_TAG_SYMLINK         0xA000000C
// winnt.h surrogate-bit predicate over the reparse tag; not an export.
#define IsReparseTagNameSurrogate(tag) (((tag) & 0x20000000))
#define BCRYPT_USE_SYSTEM_PREFERRED_RNG 0x00000002
#define IO_REPARSE_TAG_MOUNT_POINT     0xA0000003
#define IO_REPARSE_TAG_APPEXECLINK     0x8000001B
#define SDDL_REVISION_1                1
#define MOVEFILE_REPLACE_EXISTING      0x00000001
#define MOVEFILE_COPY_ALLOWED          0x00000002
#define MOVEFILE_WRITE_THROUGH         0x00000008
#define SYMBOLIC_LINK_FLAG_DIRECTORY   0x00000001
#define SYMBOLIC_LINK_FLAG_ALLOW_UNPRIVILEGED_CREATE 0x00000002
#define HANDLE_FLAG_INHERIT            0x00000001
#define HANDLE_FLAG_PROTECT_FROM_CLOSE 0x00000002
#define ALL_PROCESSOR_GROUPS           0xffff
#define SEM_NOGPFAULTERRORBOX          0x0002
#define SEM_NOALIGNMENTFAULTEXCEPT     0x0004
#define SEM_NOOPENFILEERRORBOX         0x8000
#define CSTR_LESS_THAN                 1
#define CSTR_EQUAL                     2
#define CSTR_GREATER_THAN              3
#define LOAD_WITH_ALTERED_SEARCH_PATH      0x00000008
#define LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR   0x00000100
#define LOAD_LIBRARY_SEARCH_APPLICATION_DIR 0x00000200
#define LOAD_LIBRARY_SEARCH_USER_DIRS      0x00000400
#define LOAD_LIBRARY_SEARCH_SYSTEM32       0x00000800
#define LOAD_LIBRARY_SEARCH_DEFAULT_DIRS   0x00001000
#define BCRYPT_SUCCESS(status) (((NTSTATUS)(status)) >= 0)
#define TLS_OUT_OF_INDEXES             0xFFFFFFFF
#define FLS_OUT_OF_INDEXES             0xFFFFFFFF
#define TIMER_ALL_ACCESS               0x1F0003
#define VOLUME_NAME_DOS                0x0
#define VOLUME_NAME_GUID               0x1
#define VOLUME_NAME_NT                 0x2
#define VOLUME_NAME_NONE               0x4
#define FILE_NAME_NORMALIZED           0x0
#define FILE_NAME_OPENED               0x8
#define CREATE_WAITABLE_TIMER_HIGH_RESOLUTION 0x00000002
#define CT_CTYPE1          1
#define CT_CTYPE2          2
#define CT_CTYPE3          4
#define FILE_TYPE_UNKNOWN  0x0000
#define FILE_TYPE_DISK     0x0001
#define FILE_TYPE_CHAR     0x0002
#define FILE_TYPE_PIPE     0x0003
#define FILE_TYPE_REMOTE   0x8000
#define FILE_DEVICE_BEEP                0x00000001
#define FILE_DEVICE_CD_ROM              0x00000002
#define FILE_DEVICE_CD_ROM_FILE_SYSTEM  0x00000003
#define FILE_DEVICE_CONTROLLER          0x00000004
#define FILE_DEVICE_DATALINK            0x00000005
#define FILE_DEVICE_DFS                 0x00000006
#define FILE_DEVICE_DISK                0x00000007
#define FILE_DEVICE_DISK_FILE_SYSTEM    0x00000008
#define FILE_DEVICE_FILE_SYSTEM         0x00000009
#define FILE_DEVICE_INPORT_PORT         0x0000000a
#define FILE_DEVICE_KEYBOARD            0x0000000b
#define FILE_DEVICE_MAILSLOT            0x0000000c
#define FILE_DEVICE_MIDI_IN             0x0000000d
#define FILE_DEVICE_MIDI_OUT            0x0000000e
#define FILE_DEVICE_MOUSE               0x0000000f
#define FILE_DEVICE_MULTI_UNC_PROVIDER  0x00000010
#define FILE_DEVICE_NAMED_PIPE          0x00000011
#define FILE_DEVICE_NETWORK             0x00000012
#define FILE_DEVICE_NETWORK_BROWSER     0x00000013
#define FILE_DEVICE_NETWORK_FILE_SYSTEM 0x00000014
#define FILE_DEVICE_NULL                0x00000015
#define FILE_DEVICE_PARALLEL_PORT       0x00000016
#define FILE_DEVICE_PHYSICAL_NETCARD    0x00000017
#define FILE_DEVICE_PRINTER             0x00000018
#define FILE_DEVICE_SCANNER             0x00000019
#define FILE_DEVICE_SERIAL_MOUSE_PORT   0x0000001a
#define FILE_DEVICE_SERIAL_PORT         0x0000001b
#define FILE_DEVICE_SCREEN              0x0000001c
#define FILE_DEVICE_SOUND               0x0000001d
#define FILE_DEVICE_STREAMS             0x0000001e
#define FILE_DEVICE_TAPE                0x0000001f
#define FILE_DEVICE_TAPE_FILE_SYSTEM    0x00000020
#define FILE_DEVICE_TRANSPORT           0x00000021
#define FILE_DEVICE_UNKNOWN             0x00000022
#define FILE_DEVICE_VIDEO               0x00000023
#define FILE_DEVICE_VIRTUAL_DISK        0x00000024
#define FILE_DEVICE_WAVE_IN             0x00000025
#define FILE_DEVICE_WAVE_OUT            0x00000026
#define FILE_DEVICE_8042_PORT           0x00000027
#define FILE_DEVICE_NETWORK_REDIRECTOR  0x00000028
#define FILE_DEVICE_BATTERY             0x00000029
#define FILE_DEVICE_BUS_EXTENDER        0x0000002a
#define FILE_DEVICE_MODEM               0x0000002b
#define FILE_DEVICE_VDM                 0x0000002c
#define FILE_DEVICE_MASS_STORAGE        0x0000002d
#define FILE_DEVICE_SMB                 0x0000002e
#define FILE_DEVICE_KS                  0x0000002f
#define FILE_DEVICE_CHANGER             0x00000030
#define FILE_DEVICE_SMARTCARD           0x00000031
#define FILE_DEVICE_ACPI                0x00000032
#define FILE_DEVICE_DVD                 0x00000033
#define FILE_DEVICE_FULLSCREEN_VIDEO    0x00000034
#define FILE_DEVICE_DFS_FILE_SYSTEM     0x00000035
#define FILE_DEVICE_DFS_VOLUME          0x00000036
#define FILE_DEVICE_SERENUM             0x00000037
#define FILE_DEVICE_TERMSRV             0x00000038
#define FILE_DEVICE_KSEC                0x00000039
#define FILE_DEVICE_FIPS                0x0000003a
#define FILE_DEVICE_INFINIBAND          0x0000003b
#define FILE_DEVICE_CONSOLE             0x00000050
#define FILE_DEVICE_NFS                 0x00000051
#define FILE_DEVICE_TCP_UDP             0x00000052
typedef enum _FILE_INFO_BY_HANDLE_CLASS {
    FileBasicInfo,
    FileStandardInfo,
    FileNameInfo,
    FileRenameInfo,
    FileDispositionInfo,
    FileAllocationInfo,
    FileEndOfFileInfo,
    FileStreamInfo,
    FileCompressionInfo,
    FileAttributeTagInfo,
    FileIdBothDirectoryInfo,
    FileIdBothDirectoryRestartInfo,
    FileIoPriorityHintInfo,
    FileRemoteProtocolInfo,
    FileFullDirectoryInfo,
    FileFullDirectoryRestartInfo,
    FileStorageInfo,
    FileAlignmentInfo,
    FileIdInfo,
    FileIdExtdDirectoryInfo,
    FileIdExtdDirectoryRestartInfo,
    FileDispositionInfoEx,
    FileRenameInfoEx,
    FileCaseSensitiveInfo,
    FileNormalizedNameInfo,
    MaximumFileInfoByHandleClass
} FILE_INFO_BY_HANDLE_CLASS, *PFILE_INFO_BY_HANDLE_CLASS;
// Locale identifiers for GetLocaleInfoA.
#define LOCALE_USER_DEFAULT      0x0400
#define LOCALE_SYSTEM_DEFAULT    0x0800
#define LOCALE_SISO639LANGNAME   0x59
#define LOCALE_SISO3166CTRYNAME  0x5a
#define LOCALE_NAME_MAX_LENGTH   85
#define LOCALE_IDEFAULTLANGUAGE     0x09
#define LOCALE_IDEFAULTCOUNTRY      0x0a
#define LOCALE_IDEFAULTCODEPAGE     0x0b
#define LOCALE_IDEFAULTANSICODEPAGE 0x1004
#define DRIVE_UNKNOWN      0
#define DRIVE_NO_ROOT_DIR  1
#define DRIVE_REMOVABLE    2
#define DRIVE_FIXED        3
#define DRIVE_REMOTE       4
#define DRIVE_CDROM        5
#define DRIVE_RAMDISK      6
#define PIPE_WAIT             0x00000000
#define PIPE_NOWAIT           0x00000001
#define PIPE_READMODE_BYTE    0x00000000
#define PIPE_READMODE_MESSAGE 0x00000002
#define PIPE_TYPE_BYTE        0x00000000
#define PIPE_TYPE_MESSAGE     0x00000004
#define PIPE_ACCESS_INBOUND   0x00000001
#define PIPE_ACCESS_OUTBOUND  0x00000002
#define PIPE_ACCESS_DUPLEX    0x00000003
// Device I/O control codes (winioctl.h CTL_CODE construction).
#define METHOD_BUFFERED   0
#define METHOD_IN_DIRECT  1
#define METHOD_OUT_DIRECT 2
#define METHOD_NEITHER    3
#define FILE_ANY_ACCESS     0
#define FILE_SPECIAL_ACCESS 0
#define FILE_READ_ACCESS    1
#define FILE_WRITE_ACCESS   2
#define CTL_CODE(DeviceType, Function, Method, Access) \
    (((DeviceType) << 16) | ((Access) << 14) | ((Function) << 2) | (Method))
#define FSCTL_GET_REPARSE_POINT \
    CTL_CODE(FILE_DEVICE_FILE_SYSTEM, 42, METHOD_BUFFERED, FILE_ANY_ACCESS)
#define FSCTL_SET_REPARSE_POINT \
    CTL_CODE(FILE_DEVICE_FILE_SYSTEM, 41, METHOD_BUFFERED, FILE_SPECIAL_ACCESS)
#define FSCTL_DELETE_REPARSE_POINT \
    CTL_CODE(FILE_DEVICE_FILE_SYSTEM, 43, METHOD_BUFFERED, FILE_SPECIAL_ACCESS)
#define FSCTL_QUERY_PERSISTENT_VOLUME_STATE \
    CTL_CODE(FILE_DEVICE_FILE_SYSTEM, 143, METHOD_BUFFERED, FILE_ANY_ACCESS)
#define PATHCCH_ALLOW_LONG_PATHS 0x00000001
// winnt.h byte-offset of a struct member; equivalent to <stddef.h>
// offsetof, which windows.h pulls in above.
#define FIELD_OFFSET(type, field) ((LONG)offsetof(type, field))
#define RTL_SIZEOF_THROUGH_FIELD(type, field) \
    (FIELD_OFFSET(type, field) + sizeof(((type *)0)->field))
#define LOWORD(l) ((WORD)((DWORD_PTR)(l) & 0xffff))
#define HIWORD(l) ((WORD)(((DWORD_PTR)(l) >> 16) & 0xffff))
#define LOBYTE(w) ((BYTE)((DWORD_PTR)(w) & 0xff))
#define HIBYTE(w) ((BYTE)(((DWORD_PTR)(w) >> 8) & 0xff))
// Character-type bits returned by GetStringTypeW for CT_CTYPE3.
#define C3_NONSPACING    0x0001
#define C3_DIACRITIC     0x0002
#define C3_VOWELMARK     0x0004
#define C3_SYMBOL        0x0008
#define C3_KATAKANA      0x0010
#define C3_HIRAGANA      0x0020
#define C3_HALFWIDTH     0x0040
#define C3_FULLWIDTH     0x0080
#define C3_IDEOGRAPH     0x0100
#define C3_KASHIDA       0x0200
#define C3_LEXICAL       0x0400
#define C3_HIGHSURROGATE 0x0800
#define C3_LOWSURROGATE  0x1000
#define C3_ALPHA         0x8000
#define C3_NOTAPPLICABLE 0x0000
#define MAKELANGID(p, s) ((((WORD)(s)) << 10) | (WORD)(p))
#ifndef NOMINMAX
#ifndef min
#define min(a, b) (((a) < (b)) ? (a) : (b))
#endif
#ifndef max
#define max(a, b) (((a) > (b)) ? (a) : (b))
#endif
#endif
#define ERROR_INVALID_FUNCTION         1
#define ERROR_TOO_MANY_OPEN_FILES      4
#define ERROR_CANNOT_MAKE              82
#define ERROR_RETRY                    1237
#define ERROR_OPERATION_ABORTED        995
#define ERROR_IO_INCOMPLETE            996
#define ERROR_IO_PENDING               997
#define ERROR_ALREADY_EXISTS           183
#define ERROR_DEV_NOT_EXIST            55
#define ERROR_NETWORK_UNREACHABLE      1231
#define ERROR_SEM_TIMEOUT              121
#define ERROR_USER_MAPPED_FILE         1224
#define NO_ERROR                       0
#define STATUS_PENDING                 0x00000103

// Registry predefined keys, access rights, and value/option types
// (winnt.h). HKEY_* are the fixed pseudo-handles; the cast routes a
// 32-bit constant through the 64-bit HKEY without sign extension.
// The registry status codes ERROR_SUCCESS / ERROR_MORE_DATA come
// from <winerror.h>.
#define HKEY_CLASSES_ROOT     ((HKEY)(unsigned long long)0x80000000)
#define HKEY_CURRENT_USER     ((HKEY)(unsigned long long)0x80000001)
#define HKEY_LOCAL_MACHINE    ((HKEY)(unsigned long long)0x80000002)
#define HKEY_USERS            ((HKEY)(unsigned long long)0x80000003)
#define HKEY_PERFORMANCE_DATA ((HKEY)(unsigned long long)0x80000004)
#define HKEY_CURRENT_CONFIG   ((HKEY)(unsigned long long)0x80000005)
#define HKEY_DYN_DATA         ((HKEY)(unsigned long long)0x80000006)

#define KEY_QUERY_VALUE        0x0001
#define KEY_SET_VALUE          0x0002
#define KEY_CREATE_SUB_KEY     0x0004
#define KEY_ENUMERATE_SUB_KEYS 0x0008
#define KEY_NOTIFY             0x0010
#define KEY_CREATE_LINK        0x0020
#define KEY_WOW64_64KEY        0x0100
#define KEY_WOW64_32KEY        0x0200
#define KEY_READ               0x20019
#define KEY_WRITE              0x20006
#define KEY_EXECUTE            0x20019
#define KEY_ALL_ACCESS         0xF003F

#define REG_NONE                       0
#define REG_SZ                         1
#define REG_EXPAND_SZ                  2
#define REG_BINARY                     3
#define REG_DWORD                      4
#define REG_DWORD_LITTLE_ENDIAN        4
#define REG_DWORD_BIG_ENDIAN           5
#define REG_LINK                       6
#define REG_MULTI_SZ                   7
#define REG_RESOURCE_LIST              8
#define REG_FULL_RESOURCE_DESCRIPTOR   9
#define REG_RESOURCE_REQUIREMENTS_LIST 10
#define REG_QWORD                      11
#define REG_QWORD_LITTLE_ENDIAN        11

#define REG_OPTION_RESERVED       0
#define REG_OPTION_NON_VOLATILE   0
#define REG_OPTION_VOLATILE       1
#define REG_OPTION_CREATE_LINK    2
#define REG_OPTION_BACKUP_RESTORE 4
#define REG_OPTION_OPEN_LINK      8

#define REG_CREATED_NEW_KEY     1
#define REG_OPENED_EXISTING_KEY 2

#define REG_WHOLE_HIVE_VOLATILE 1
#define REG_REFRESH_HIVE        2
#define REG_NO_LAZY_FLUSH       4

#define REG_NOTIFY_CHANGE_NAME       1
#define REG_NOTIFY_CHANGE_ATTRIBUTES 2
#define REG_NOTIFY_CHANGE_LAST_SET   4
#define REG_NOTIFY_CHANGE_SECURITY   8
#define REG_NOTIFY_THREAD_AGNOSTIC   0x10000000
#define REG_LEGAL_CHANGE_FILTER      0x1000000F
#define REG_LEGAL_OPTION             0x1F
#define WAIT_OBJECT_0_BASE             0
#define INVALID_FILE_SIZE              0xFFFFFFFF

#define WAIT_FAILED                    0xFFFFFFFF
#define WAIT_TIMEOUT                   258
#define WAIT_ABANDONED                 0x00000080
#define WAIT_ABANDONED_0               0x00000080
#define MAXIMUM_WAIT_OBJECTS           64

// Win32 system error codes referenced as integer literals. Values per
// <winerror.h>; the registry/socket subset lives in the bundled
// <winerror.h>, these complete the process/pipe surface.
#define ERROR_PIPE_BUSY                231
#define ERROR_NO_MORE_ITEMS            259
#define ERROR_ABANDONED_WAIT_0         735
#define ERROR_CONTROL_C_EXIT           572
#define ERROR_PIPE_CONNECTED           535
#define ERROR_PRIVILEGE_NOT_HELD       1314
#define ERROR_NOT_FOUND                1168
#define ERROR_NO_SYSTEM_RESOURCES      1450

// CreateProcess dwCreationFlags and process priority classes (winbase.h).
#define DEBUG_PROCESS                  0x00000001
#define DEBUG_ONLY_THIS_PROCESS        0x00000002
#define CREATE_SUSPENDED               0x00000004
#define STACK_SIZE_PARAM_IS_A_RESERVATION 0x00010000
#define DETACHED_PROCESS               0x00000008
#define CREATE_NEW_CONSOLE             0x00000010
#define NORMAL_PRIORITY_CLASS          0x00000020
#define IDLE_PRIORITY_CLASS            0x00000040
#define HIGH_PRIORITY_CLASS            0x00000080
#define REALTIME_PRIORITY_CLASS        0x00000100
#define CREATE_NEW_PROCESS_GROUP       0x00000200
#define CREATE_UNICODE_ENVIRONMENT     0x00000400
#define CREATE_DEFAULT_ERROR_MODE      0x04000000
#define CREATE_NO_WINDOW               0x08000000
#define CREATE_BREAKAWAY_FROM_JOB      0x01000000
#define BELOW_NORMAL_PRIORITY_CLASS    0x00004000
#define ABOVE_NORMAL_PRIORITY_CLASS    0x00008000
#define EXTENDED_STARTUPINFO_PRESENT   0x00080000

// STARTUPINFO dwFlags bits (winbase.h).
#define STARTF_USESHOWWINDOW           0x00000001
#define STARTF_USESIZE                 0x00000002
#define STARTF_USEPOSITION             0x00000004
#define STARTF_USECOUNTCHARS           0x00000008
#define STARTF_USEFILLATTRIBUTE        0x00000010
#define STARTF_RUNFULLSCREEN           0x00000020
#define STARTF_FORCEONFEEDBACK         0x00000040
#define STARTF_FORCEOFFFEEDBACK        0x00000080
#define STARTF_USESTDHANDLES           0x00000100
#define STARTF_USEHOTKEY               0x00000200
#define STARTF_TITLEISLINKNAME         0x00000800
#define STARTF_TITLEISAPPID            0x00001000
#define STARTF_PREVENTPINNING          0x00002000
#define STARTF_UNTRUSTEDSOURCE         0x00008000

// GetExitCodeProcess sentinel and ShowWindow command (winbase.h/winuser.h).
#define STILL_ACTIVE                   259
#define SW_HIDE                        0

// Standard device handle ids and DuplicateHandle options (processenv.h /
// handleapi.h).
#define DUPLICATE_CLOSE_SOURCE         0x00000001
#define DUPLICATE_SAME_ACCESS          0x00000002

// Process / token access rights (winnt.h).
#define PROCESS_DUP_HANDLE             0x0040
#define TOKEN_QUERY                    0x0008
#define TOKEN_ADJUST_PRIVILEGES        0x0020
#define SE_PRIVILEGE_ENABLED           0x00000002

// Named-pipe creation flags (winbase.h / namedpipeapi.h).
#define PIPE_UNLIMITED_INSTANCES       255
#define NMPWAIT_WAIT_FOREVER           0xFFFFFFFF
#define NMPWAIT_NOWAIT                 0x00000001
#define NMPWAIT_USE_DEFAULT_WAIT       0x00000000
#define FILE_FLAG_FIRST_PIPE_INSTANCE  0x00080000

// File-mapping view access and section flags (memoryapi.h / winnt.h).
#define FILE_MAP_ALL_ACCESS            0x000F001F
#define FILE_MAP_EXECUTE               0x0020
#define SEC_RESERVE                    0x04000000
#define SEC_COMMIT                     0x08000000
#define SEC_NOCACHE                    0x10000000
#define SEC_WRITECOMBINE               0x40000000
#define SEC_LARGE_PAGES                0x80000000

// Memory protection / region-state bits (winnt.h) beyond the VirtualAlloc
// subset declared earlier.
#define PAGE_WRITECOPY                 0x08
#define PAGE_EXECUTE_WRITECOPY         0x80
#define PAGE_GUARD                     0x100
#define PAGE_NOCACHE                   0x200
#define PAGE_WRITECOMBINE              0x400
#define MEM_FREE                       0x10000
#define MEM_PRIVATE                    0x20000
#define MEM_MAPPED                     0x40000
#define MEM_IMAGE                      0x1000000

// Composite generic file-access masks (winnt.h).
#define FILE_GENERIC_READ              0x00120089
#define FILE_GENERIC_WRITE             0x00120116

// LCMapStringEx mapping flags (winnls.h).
#define LCMAP_LOWERCASE                0x00000100
#define LCMAP_UPPERCASE                0x00000200
#define LCMAP_TITLECASE                0x00000300
#define LCMAP_SORTKEY                  0x00000400
#define LCMAP_BYTEREV                  0x00000800
#define LCMAP_HIRAGANA                 0x00100000
#define LCMAP_KATAKANA                 0x00200000
#define LCMAP_HALFWIDTH                0x00400000
#define LCMAP_FULLWIDTH                0x00800000
#define LCMAP_LINGUISTIC_CASING        0x01000000
#define LCMAP_SIMPLIFIED_CHINESE       0x02000000
#define LCMAP_TRADITIONAL_CHINESE      0x04000000
#define LCMAP_SORTHANDLE               0x20000000
#define LCMAP_HASH                     0x00040000

// Locale-name constants for the *Ex APIs (winnls.h).
#define LOCALE_NAME_USER_DEFAULT       NULL
#define LOCALE_NAME_INVARIANT          L""
#define LOCALE_NAME_SYSTEM_DEFAULT     L"!x-sys-default-locale"

// ProcThreadAttribute identifier for the inherited-handle list
// (processthreadsapi.h). Encoded as ProcThreadAttributeHandleList(2) with
// the THREAD(0x10000) and INPUT(0x20000) flag bits set.
#define PROC_THREAD_ATTRIBUTE_HANDLE_LIST 0x00020002
// The mitigation policies a new process starts under: two 64-bit words
// (winbase.h), each policy a 4-bit field whose value 1 is ALWAYS_ON.
#define PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY 0x00020007
#define PROCESS_CREATION_MITIGATION_POLICY_CONTROL_FLOW_GUARD_ALWAYS_ON (0x00000001ULL << 40)
#define PROCESS_CREATION_MITIGATION_POLICY2_STRICT_CONTROL_FLOW_GUARD_ALWAYS_ON (0x00000001ULL << 8)

// CopyFile2 dwCopyFlags (winbase.h).
#define COPY_FILE_FAIL_IF_EXISTS              0x00000001
#define COPY_FILE_RESTARTABLE                 0x00000002
#define COPY_FILE_OPEN_SOURCE_FOR_WRITE       0x00000004
#define COPY_FILE_ALLOW_DECRYPTED_DESTINATION 0x00000008
#define COPY_FILE_COPY_SYMLINK                0x00000800
#define COPY_FILE_NO_BUFFERING                0x00001000
#define COPY_FILE_REQUEST_SECURITY_PRIVILEGES 0x00002000
#define COPY_FILE_RESUME_FROM_PAUSE           0x00004000
#define COPY_FILE_NO_OFFLOAD                  0x00040000
#define COPY_FILE_REQUEST_COMPRESSED_TRAFFIC  0x10000000
#define COPY_FILE_DIRECTORY                   0x00000080
// COPYFILE2 progress-callback reason and result codes (winbase.h).
#define COPYFILE2_CALLBACK_CHUNK_STARTED   1
#define COPYFILE2_CALLBACK_CHUNK_FINISHED  2
#define COPYFILE2_CALLBACK_STREAM_STARTED  3
#define COPYFILE2_CALLBACK_STREAM_FINISHED 4
#define COPYFILE2_CALLBACK_POLL_CONTINUE   5
#define COPYFILE2_CALLBACK_ERROR           6
#define COPYFILE2_PROGRESS_CONTINUE        0
#define COPYFILE2_PROGRESS_CANCEL          1
#define COPYFILE2_PROGRESS_STOP            2
#define COPYFILE2_PROGRESS_QUIET           3
#define COPYFILE2_PROGRESS_PAUSE           4

#define SE_RESTORE_NAME TEXT("SeRestorePrivilege")

// Exception status codes (winnt.h) and their exception-record aliases
// (minwinbase.h).
#define STATUS_WAIT_0                    ((DWORD)0x00000000L)
#define STATUS_ABANDONED_WAIT_0          ((DWORD)0x00000080L)
#define STATUS_USER_APC                  ((DWORD)0x000000C0L)
#define STATUS_TIMEOUT                   ((DWORD)0x00000102L)
#define STATUS_SEGMENT_NOTIFICATION      ((DWORD)0x40000005L)
#define STATUS_FATAL_APP_EXIT            ((DWORD)0x40000015L)
#define STATUS_GUARD_PAGE_VIOLATION      ((DWORD)0x80000001L)
#define STATUS_DATATYPE_MISALIGNMENT     ((DWORD)0x80000002L)
#define STATUS_BREAKPOINT                ((DWORD)0x80000003L)
#define STATUS_SINGLE_STEP               ((DWORD)0x80000004L)
#define STATUS_LONGJUMP                  ((DWORD)0x80000026L)
#define STATUS_UNWIND_CONSOLIDATE        ((DWORD)0x80000029L)
#define STATUS_ACCESS_VIOLATION          ((DWORD)0xC0000005L)
#define STATUS_IN_PAGE_ERROR             ((DWORD)0xC0000006L)
#define STATUS_INVALID_HANDLE            ((DWORD)0xC0000008L)
#define STATUS_INVALID_PARAMETER         ((DWORD)0xC000000DL)
#define STATUS_NO_MEMORY                 ((DWORD)0xC0000017L)
#define STATUS_ILLEGAL_INSTRUCTION       ((DWORD)0xC000001DL)
#define STATUS_NONCONTINUABLE_EXCEPTION  ((DWORD)0xC0000025L)
#define STATUS_INVALID_DISPOSITION       ((DWORD)0xC0000026L)
#define STATUS_ARRAY_BOUNDS_EXCEEDED     ((DWORD)0xC000008CL)
#define STATUS_FLOAT_DENORMAL_OPERAND    ((DWORD)0xC000008DL)
#define STATUS_FLOAT_DIVIDE_BY_ZERO      ((DWORD)0xC000008EL)
#define STATUS_FLOAT_INEXACT_RESULT      ((DWORD)0xC000008FL)
#define STATUS_FLOAT_INVALID_OPERATION   ((DWORD)0xC0000090L)
#define STATUS_FLOAT_OVERFLOW            ((DWORD)0xC0000091L)
#define STATUS_FLOAT_STACK_CHECK         ((DWORD)0xC0000092L)
#define STATUS_FLOAT_UNDERFLOW           ((DWORD)0xC0000093L)
#define STATUS_INTEGER_DIVIDE_BY_ZERO    ((DWORD)0xC0000094L)
#define STATUS_INTEGER_OVERFLOW          ((DWORD)0xC0000095L)
#define STATUS_PRIVILEGED_INSTRUCTION    ((DWORD)0xC0000096L)
#define STATUS_STACK_OVERFLOW            ((DWORD)0xC00000FDL)
#define STATUS_DLL_NOT_FOUND             ((DWORD)0xC0000135L)
#define STATUS_ORDINAL_NOT_FOUND         ((DWORD)0xC0000138L)
#define STATUS_ENTRYPOINT_NOT_FOUND      ((DWORD)0xC0000139L)
#define STATUS_DLL_INIT_FAILED           ((DWORD)0xC0000142L)
#define STATUS_POSSIBLE_DEADLOCK         ((DWORD)0xC0000194L)
#define STATUS_CONTROL_STACK_VIOLATION   ((DWORD)0xC00001B2L)
#define STATUS_FLOAT_MULTIPLE_FAULTS     ((DWORD)0xC00002B4L)
#define STATUS_FLOAT_MULTIPLE_TRAPS      ((DWORD)0xC00002B5L)
#define STATUS_REG_NAT_CONSUMPTION       ((DWORD)0xC00002C9L)
#define STATUS_HEAP_CORRUPTION           ((DWORD)0xC0000374L)
#define STATUS_STACK_BUFFER_OVERRUN      ((DWORD)0xC0000409L)
#define STATUS_INVALID_CRUNTIME_PARAMETER ((DWORD)0xC0000417L)
#define STATUS_ASSERTION_FAILURE         ((DWORD)0xC0000420L)
#define STATUS_ENCLAVE_VIOLATION         ((DWORD)0xC00004A2L)
#define STATUS_INTERRUPTED               ((DWORD)0xC0000515L)
#define STATUS_THREAD_NOT_RUNNING        ((DWORD)0xC0000516L)
#define STATUS_ALREADY_REGISTERED        ((DWORD)0xC0000718L)
#define STATUS_SXS_EARLY_DEACTIVATION    ((DWORD)0xC015000FL)
#define STATUS_SXS_INVALID_DEACTIVATION  ((DWORD)0xC0150010L)
#define EXCEPTION_ACCESS_VIOLATION          STATUS_ACCESS_VIOLATION
#define EXCEPTION_DATATYPE_MISALIGNMENT     STATUS_DATATYPE_MISALIGNMENT
#define EXCEPTION_BREAKPOINT                STATUS_BREAKPOINT
#define EXCEPTION_SINGLE_STEP               STATUS_SINGLE_STEP
#define EXCEPTION_ARRAY_BOUNDS_EXCEEDED     STATUS_ARRAY_BOUNDS_EXCEEDED
#define EXCEPTION_FLT_DENORMAL_OPERAND      STATUS_FLOAT_DENORMAL_OPERAND
#define EXCEPTION_FLT_DIVIDE_BY_ZERO        STATUS_FLOAT_DIVIDE_BY_ZERO
#define EXCEPTION_FLT_INEXACT_RESULT        STATUS_FLOAT_INEXACT_RESULT
#define EXCEPTION_FLT_INVALID_OPERATION     STATUS_FLOAT_INVALID_OPERATION
#define EXCEPTION_FLT_OVERFLOW              STATUS_FLOAT_OVERFLOW
#define EXCEPTION_FLT_STACK_CHECK           STATUS_FLOAT_STACK_CHECK
#define EXCEPTION_FLT_UNDERFLOW             STATUS_FLOAT_UNDERFLOW
#define EXCEPTION_INT_DIVIDE_BY_ZERO        STATUS_INTEGER_DIVIDE_BY_ZERO
#define EXCEPTION_INT_OVERFLOW              STATUS_INTEGER_OVERFLOW
#define EXCEPTION_PRIV_INSTRUCTION          STATUS_PRIVILEGED_INSTRUCTION
#define EXCEPTION_IN_PAGE_ERROR             STATUS_IN_PAGE_ERROR
#define EXCEPTION_ILLEGAL_INSTRUCTION       STATUS_ILLEGAL_INSTRUCTION
#define EXCEPTION_NONCONTINUABLE_EXCEPTION  STATUS_NONCONTINUABLE_EXCEPTION
#define EXCEPTION_STACK_OVERFLOW            STATUS_STACK_OVERFLOW
#define EXCEPTION_INVALID_DISPOSITION       STATUS_INVALID_DISPOSITION
#define EXCEPTION_GUARD_PAGE                STATUS_GUARD_PAGE_VIOLATION
#define EXCEPTION_INVALID_HANDLE            STATUS_INVALID_HANDLE
#define EXCEPTION_POSSIBLE_DEADLOCK         STATUS_POSSIBLE_DEADLOCK
#define CONTROL_C_EXIT                      STATUS_CONTROL_C_EXIT
#define EXCEPTION_NONCONTINUABLE         0x1
#define EXCEPTION_MAXIMUM_PARAMETERS     15

typedef struct _EXCEPTION_RECORD {
    DWORD                     ExceptionCode;
    DWORD                     ExceptionFlags;
    struct _EXCEPTION_RECORD *ExceptionRecord;
    PVOID                     ExceptionAddress;
    DWORD                     NumberParameters;
    ULONG_PTR                 ExceptionInformation[EXCEPTION_MAXIMUM_PARAMETERS];
} EXCEPTION_RECORD;
typedef EXCEPTION_RECORD *PEXCEPTION_RECORD;

// CONTEXT (winnt.h): the thread state an exception handler or
// RtlCaptureContext reads, at the SDK's 16-byte alignment.
typedef struct __declspec(align(16)) _M128A {
    ULONGLONG Low;
    LONGLONG  High;
} M128A, *PM128A;

typedef struct __declspec(align(16)) _XSAVE_FORMAT {
    WORD  ControlWord;
    WORD  StatusWord;
    BYTE  TagWord;
    BYTE  Reserved1;
    WORD  ErrorOpcode;
    DWORD ErrorOffset;
    WORD  ErrorSelector;
    WORD  Reserved2;
    DWORD DataOffset;
    WORD  DataSelector;
    WORD  Reserved3;
    DWORD MxCsr;
    DWORD MxCsr_Mask;
    M128A FloatRegisters[8];
    M128A XmmRegisters[16];
    BYTE  Reserved4[96];
} XSAVE_FORMAT, *PXSAVE_FORMAT;
typedef XSAVE_FORMAT XMM_SAVE_AREA32, *PXMM_SAVE_AREA32;

#define CONTEXT_AMD64           0x00100000L
#define CONTEXT_ARM64           0x00400000L
#define CONTEXT_ARM64_CONTROL             (CONTEXT_ARM64 | 0x1L)
#define CONTEXT_ARM64_INTEGER             (CONTEXT_ARM64 | 0x2L)
#define CONTEXT_ARM64_FLOATING_POINT      (CONTEXT_ARM64 | 0x4L)
#define CONTEXT_ARM64_DEBUG_REGISTERS     (CONTEXT_ARM64 | 0x8L)
#define CONTEXT_ARM64_X18                 (CONTEXT_ARM64 | 0x10L)
#define CONTEXT_ARM64_FLOATING_POINT_LOW  (CONTEXT_ARM64 | 0x40L)
#define CONTEXT_ARM64_FLOATING_POINT_HIGH (CONTEXT_ARM64 | 0x80L)
#define CONTEXT_ARM64_FULL (CONTEXT_ARM64_CONTROL | CONTEXT_ARM64_INTEGER | CONTEXT_ARM64_FLOATING_POINT)
#define CONTEXT_ARM64_ALL  (CONTEXT_ARM64_CONTROL | CONTEXT_ARM64_INTEGER | CONTEXT_ARM64_FLOATING_POINT | \
                            CONTEXT_ARM64_DEBUG_REGISTERS | CONTEXT_ARM64_X18)
#ifdef __aarch64__
#define CONTEXT_CONTROL         CONTEXT_ARM64_CONTROL
#define CONTEXT_INTEGER         CONTEXT_ARM64_INTEGER
#define CONTEXT_FLOATING_POINT  CONTEXT_ARM64_FLOATING_POINT
#define CONTEXT_DEBUG_REGISTERS CONTEXT_ARM64_DEBUG_REGISTERS
#define CONTEXT_FULL            CONTEXT_ARM64_FULL
#define CONTEXT_ALL             CONTEXT_ARM64_ALL
#else
#define CONTEXT_CONTROL         (CONTEXT_AMD64 | 0x00000001L)
#define CONTEXT_INTEGER         (CONTEXT_AMD64 | 0x00000002L)
#define CONTEXT_SEGMENTS        (CONTEXT_AMD64 | 0x00000004L)
#define CONTEXT_FLOATING_POINT  (CONTEXT_AMD64 | 0x00000008L)
#define CONTEXT_DEBUG_REGISTERS (CONTEXT_AMD64 | 0x00000010L)
#define CONTEXT_FULL            (CONTEXT_CONTROL | CONTEXT_INTEGER | CONTEXT_FLOATING_POINT)
#define CONTEXT_ALL             (CONTEXT_CONTROL | CONTEXT_INTEGER | CONTEXT_SEGMENTS | \
                                 CONTEXT_FLOATING_POINT | CONTEXT_DEBUG_REGISTERS)
#define CONTEXT_XSTATE          (CONTEXT_AMD64 | 0x00000040L)
#define CONTEXT_KERNEL_CET      (CONTEXT_AMD64 | 0x00000080L)
#endif

#ifndef __aarch64__
typedef struct __declspec(align(16)) _CONTEXT {
    DWORD64 P1Home;
    DWORD64 P2Home;
    DWORD64 P3Home;
    DWORD64 P4Home;
    DWORD64 P5Home;
    DWORD64 P6Home;
    DWORD   ContextFlags;
    DWORD   MxCsr;
    WORD    SegCs;
    WORD    SegDs;
    WORD    SegEs;
    WORD    SegFs;
    WORD    SegGs;
    WORD    SegSs;
    DWORD   EFlags;
    DWORD64 Dr0;
    DWORD64 Dr1;
    DWORD64 Dr2;
    DWORD64 Dr3;
    DWORD64 Dr6;
    DWORD64 Dr7;
    DWORD64 Rax;
    DWORD64 Rcx;
    DWORD64 Rdx;
    DWORD64 Rbx;
    DWORD64 Rsp;
    DWORD64 Rbp;
    DWORD64 Rsi;
    DWORD64 Rdi;
    DWORD64 R8;
    DWORD64 R9;
    DWORD64 R10;
    DWORD64 R11;
    DWORD64 R12;
    DWORD64 R13;
    DWORD64 R14;
    DWORD64 R15;
    DWORD64 Rip;
    union {
        XMM_SAVE_AREA32 FltSave;
        struct {
            M128A Header[2];
            M128A Legacy[8];
            M128A Xmm0;
            M128A Xmm1;
            M128A Xmm2;
            M128A Xmm3;
            M128A Xmm4;
            M128A Xmm5;
            M128A Xmm6;
            M128A Xmm7;
            M128A Xmm8;
            M128A Xmm9;
            M128A Xmm10;
            M128A Xmm11;
            M128A Xmm12;
            M128A Xmm13;
            M128A Xmm14;
            M128A Xmm15;
        };
    };
    M128A   VectorRegister[26];
    DWORD64 VectorControl;
    DWORD64 DebugControl;
    DWORD64 LastBranchToRip;
    DWORD64 LastBranchFromRip;
    DWORD64 LastExceptionToRip;
    DWORD64 LastExceptionFromRip;
} CONTEXT, *PCONTEXT;
#endif

#define ARM64_MAX_BREAKPOINTS 8
#define ARM64_MAX_WATCHPOINTS 2

typedef union _ARM64_NT_NEON128 {
    struct {
        ULONGLONG Low;
        LONGLONG  High;
    };
    double D[2];
    float  S[4];
    WORD   H[8];
    BYTE   B[16];
} ARM64_NT_NEON128, *PARM64_NT_NEON128;

#ifdef __aarch64__
#define _ARM64_NT_CONTEXT _CONTEXT
#endif
typedef struct __declspec(align(16)) _ARM64_NT_CONTEXT {
    DWORD ContextFlags;
    DWORD Cpsr;
    union {
        struct {
            DWORD64 X0;
            DWORD64 X1;
            DWORD64 X2;
            DWORD64 X3;
            DWORD64 X4;
            DWORD64 X5;
            DWORD64 X6;
            DWORD64 X7;
            DWORD64 X8;
            DWORD64 X9;
            DWORD64 X10;
            DWORD64 X11;
            DWORD64 X12;
            DWORD64 X13;
            DWORD64 X14;
            DWORD64 X15;
            DWORD64 X16;
            DWORD64 X17;
            DWORD64 X18;
            DWORD64 X19;
            DWORD64 X20;
            DWORD64 X21;
            DWORD64 X22;
            DWORD64 X23;
            DWORD64 X24;
            DWORD64 X25;
            DWORD64 X26;
            DWORD64 X27;
            DWORD64 X28;
            DWORD64 Fp;
            DWORD64 Lr;
        };
        DWORD64 X[31];
    };
    DWORD64          Sp;
    DWORD64          Pc;
    ARM64_NT_NEON128 V[32];
    DWORD            Fpcr;
    DWORD            Fpsr;
    DWORD            Bcr[ARM64_MAX_BREAKPOINTS];
    DWORD64          Bvr[ARM64_MAX_BREAKPOINTS];
    DWORD            Wcr[ARM64_MAX_WATCHPOINTS];
    DWORD64          Wvr[ARM64_MAX_WATCHPOINTS];
} ARM64_NT_CONTEXT, *PARM64_NT_CONTEXT;
#ifdef __aarch64__
#undef _ARM64_NT_CONTEXT
typedef ARM64_NT_NEON128 NEON128, *PNEON128;
typedef ARM64_NT_CONTEXT CONTEXT, *PCONTEXT;
#endif

typedef struct _EXCEPTION_POINTERS {
    PEXCEPTION_RECORD ExceptionRecord;
    PCONTEXT          ContextRecord;
} EXCEPTION_POINTERS, *PEXCEPTION_POINTERS, *LPEXCEPTION_POINTERS;

#pragma binding(kernel32::RtlCaptureContext, "RtlCaptureContext")
VOID RtlCaptureContext(PCONTEXT ContextRecord);

// winnt.h's table-based unwinding: the function entry covering a code
// address, one frame's unwind from a context, and the image holding an
// address.
#define UNW_FLAG_NHANDLER  0x0
#define UNW_FLAG_EHANDLER  0x1
#define UNW_FLAG_UHANDLER  0x2
#define UNW_FLAG_CHAININFO 0x4
#define UNWIND_HISTORY_TABLE_SIZE 12
typedef struct _UNWIND_HISTORY_TABLE_ENTRY {
    DWORD64 ImageBase;
    PRUNTIME_FUNCTION FunctionEntry;
} UNWIND_HISTORY_TABLE_ENTRY, *PUNWIND_HISTORY_TABLE_ENTRY;
typedef struct _UNWIND_HISTORY_TABLE {
    DWORD Count;
    BYTE LocalHint;
    BYTE GlobalHint;
    BYTE Search;
    BYTE Once;
    DWORD64 LowAddress;
    DWORD64 HighAddress;
    UNWIND_HISTORY_TABLE_ENTRY Entry[UNWIND_HISTORY_TABLE_SIZE];
} UNWIND_HISTORY_TABLE, *PUNWIND_HISTORY_TABLE;
#ifdef __aarch64__
typedef struct _KNONVOLATILE_CONTEXT_POINTERS_ARM64 {
    PDWORD64 X19, X20, X21, X22, X23, X24, X25, X26, X27, X28;
    PDWORD64 Fp, Lr;
    PDWORD64 D8, D9, D10, D11, D12, D13, D14, D15;
} KNONVOLATILE_CONTEXT_POINTERS_ARM64, *PKNONVOLATILE_CONTEXT_POINTERS_ARM64;
typedef KNONVOLATILE_CONTEXT_POINTERS_ARM64 KNONVOLATILE_CONTEXT_POINTERS,
    *PKNONVOLATILE_CONTEXT_POINTERS;
#else
typedef struct _KNONVOLATILE_CONTEXT_POINTERS {
    union {
        PM128A FloatingContext[16];
        struct {
            PM128A Xmm0, Xmm1, Xmm2, Xmm3, Xmm4, Xmm5, Xmm6, Xmm7;
            PM128A Xmm8, Xmm9, Xmm10, Xmm11, Xmm12, Xmm13, Xmm14, Xmm15;
        };
    };
    union {
        PDWORD64 IntegerContext[16];
        struct {
            PDWORD64 Rax, Rcx, Rdx, Rbx, Rsp, Rbp, Rsi, Rdi;
            PDWORD64 R8, R9, R10, R11, R12, R13, R14, R15;
        };
    };
} KNONVOLATILE_CONTEXT_POINTERS, *PKNONVOLATILE_CONTEXT_POINTERS;
#endif
typedef EXCEPTION_DISPOSITION EXCEPTION_ROUTINE(PEXCEPTION_RECORD ExceptionRecord,
                                                PVOID EstablisherFrame,
                                                PCONTEXT ContextRecord,
                                                PVOID DispatcherContext);
typedef EXCEPTION_ROUTINE *PEXCEPTION_ROUTINE;
#pragma binding(kernel32::RtlLookupFunctionEntry, "RtlLookupFunctionEntry")
#pragma binding(kernel32::RtlVirtualUnwind,       "RtlVirtualUnwind")
#pragma binding(kernel32::RtlPcToFileHeader,      "RtlPcToFileHeader")
PRUNTIME_FUNCTION RtlLookupFunctionEntry(DWORD64 ControlPc, PDWORD64 ImageBase,
                                         PUNWIND_HISTORY_TABLE HistoryTable);
PEXCEPTION_ROUTINE RtlVirtualUnwind(DWORD HandlerType, DWORD64 ImageBase, DWORD64 ControlPc,
                                    PRUNTIME_FUNCTION FunctionEntry, PCONTEXT ContextRecord,
                                    PVOID *HandlerData, PDWORD64 EstablisherFrame,
                                    PKNONVOLATILE_CONTEXT_POINTERS ContextPointers);
PVOID RtlPcToFileHeader(PVOID PcValue, PVOID *BaseOfImage);

struct _SYSTEMTIME {
    WORD wYear;
    WORD wMonth;
    WORD wDayOfWeek;
    WORD wDay;
    WORD wHour;
    WORD wMinute;
    WORD wSecond;
    WORD wMilliseconds;
};

typedef struct _TIME_ZONE_INFORMATION {
    LONG       Bias;
    WCHAR      StandardName[32];
    SYSTEMTIME StandardDate;
    LONG       StandardBias;
    WCHAR      DaylightName[32];
    SYSTEMTIME DaylightDate;
    LONG       DaylightBias;
} TIME_ZONE_INFORMATION, *PTIME_ZONE_INFORMATION, *LPTIME_ZONE_INFORMATION;

// WIN32_FILE_ATTRIBUTE_DATA -- output buffer for
// GetFileAttributesEx: the attribute / size pair; the high/low
// DWORD halves of the 64-bit size
// match the Win64 layout. Has to come after FILETIME above
// because c5 needs the inner-struct definition before the
// outer-struct field.
struct _WIN32_FILE_ATTRIBUTE_DATA {
    DWORD    dwFileAttributes;
    FILETIME ftCreationTime;
    FILETIME ftLastAccessTime;
    FILETIME ftLastWriteTime;
    DWORD    nFileSizeHigh;
    DWORD    nFileSizeLow;
};
typedef struct _WIN32_FILE_ATTRIBUTE_DATA WIN32_FILE_ATTRIBUTE_DATA;
typedef struct _WIN32_FILE_ATTRIBUTE_DATA *LPWIN32_FILE_ATTRIBUTE_DATA;

// WIN32_FIND_DATAA / WIN32_FIND_DATAW -- output buffer for
// FindFirstFile / FindNextFile. Layouts pinned to the Win64 ABI;
// the ANSI flavor uses MAX_PATH bytes for the file name, the wide
// flavor uses 260 unsigned shorts.
#define MAX_PATH 260
struct _WIN32_FIND_DATAA {
    DWORD    dwFileAttributes;
    FILETIME ftCreationTime;
    FILETIME ftLastAccessTime;
    FILETIME ftLastWriteTime;
    DWORD    nFileSizeHigh;
    DWORD    nFileSizeLow;
    DWORD    dwReserved0;
    DWORD    dwReserved1;
    char     cFileName[260];
    char     cAlternateFileName[14];
};
typedef struct _WIN32_FIND_DATAA WIN32_FIND_DATAA;
typedef struct _WIN32_FIND_DATAA *LPWIN32_FIND_DATAA;
typedef struct _WIN32_FIND_DATAA *PWIN32_FIND_DATAA;

struct _WIN32_FIND_DATAW {
    DWORD          dwFileAttributes;
    FILETIME       ftCreationTime;
    FILETIME       ftLastAccessTime;
    FILETIME       ftLastWriteTime;
    DWORD          nFileSizeHigh;
    DWORD          nFileSizeLow;
    DWORD          dwReserved0;
    DWORD          dwReserved1;
    unsigned short cFileName[260];
    unsigned short cAlternateFileName[14];
};
typedef struct _WIN32_FIND_DATAW WIN32_FIND_DATAW;
typedef struct _WIN32_FIND_DATAW *LPWIN32_FIND_DATAW;
typedef struct _WIN32_FIND_DATAW *PWIN32_FIND_DATAW;

// Console-info structs a program reads when sniffing whether stdout
// is a terminal vs a redirected pipe. Layouts pinned to the Win64
// SDK so the kernel-emitted records align with c5's reads.
struct _COORD {
    SHORT X;
    SHORT Y;
};
typedef struct _COORD COORD;
typedef struct _COORD *PCOORD;

struct _SMALL_RECT {
    SHORT Left;
    SHORT Top;
    SHORT Right;
    SHORT Bottom;
};
typedef struct _SMALL_RECT SMALL_RECT;
typedef struct _SMALL_RECT *PSMALL_RECT;

struct _CONSOLE_SCREEN_BUFFER_INFO {
    COORD      dwSize;
    COORD      dwCursorPosition;
    WORD       wAttributes;
    SMALL_RECT srWindow;
    COORD      dwMaximumWindowSize;
};
typedef struct _CONSOLE_SCREEN_BUFFER_INFO CONSOLE_SCREEN_BUFFER_INFO;
typedef struct _CONSOLE_SCREEN_BUFFER_INFO *PCONSOLE_SCREEN_BUFFER_INFO;

typedef struct _KEY_EVENT_RECORD {
    BOOL bKeyDown;
    WORD wRepeatCount;
    WORD wVirtualKeyCode;
    WORD wVirtualScanCode;
    union {
        WCHAR UnicodeChar;
        CHAR  AsciiChar;
    } uChar;
    DWORD dwControlKeyState;
} KEY_EVENT_RECORD, *PKEY_EVENT_RECORD;
typedef struct _MOUSE_EVENT_RECORD {
    COORD dwMousePosition;
    DWORD dwButtonState;
    DWORD dwControlKeyState;
    DWORD dwEventFlags;
} MOUSE_EVENT_RECORD, *PMOUSE_EVENT_RECORD;
typedef struct _WINDOW_BUFFER_SIZE_RECORD {
    COORD dwSize;
} WINDOW_BUFFER_SIZE_RECORD, *PWINDOW_BUFFER_SIZE_RECORD;
typedef struct _MENU_EVENT_RECORD {
    UINT dwCommandId;
} MENU_EVENT_RECORD, *PMENU_EVENT_RECORD;
typedef struct _FOCUS_EVENT_RECORD {
    BOOL bSetFocus;
} FOCUS_EVENT_RECORD, *PFOCUS_EVENT_RECORD;
typedef struct _INPUT_RECORD {
    WORD EventType;
    union {
        KEY_EVENT_RECORD          KeyEvent;
        MOUSE_EVENT_RECORD        MouseEvent;
        WINDOW_BUFFER_SIZE_RECORD WindowBufferSizeEvent;
        MENU_EVENT_RECORD         MenuEvent;
        FOCUS_EVENT_RECORD        FocusEvent;
    } Event;
} INPUT_RECORD, *PINPUT_RECORD;
typedef struct _CHAR_INFO {
    union {
        WCHAR UnicodeChar;
        CHAR  AsciiChar;
    } Char;
    WORD Attributes;
} CHAR_INFO, *PCHAR_INFO;
typedef struct _CONSOLE_READCONSOLE_CONTROL {
    ULONG nLength;
    ULONG nInitialChars;
    ULONG dwCtrlWakeupMask;
    ULONG dwControlKeyState;
} CONSOLE_READCONSOLE_CONTROL, *PCONSOLE_READCONSOLE_CONTROL;
#define KEY_EVENT                0x0001
#define MOUSE_EVENT              0x0002
#define WINDOW_BUFFER_SIZE_EVENT 0x0004
#define MENU_EVENT               0x0008
#define FOCUS_EVENT              0x0010

#define STD_INPUT_HANDLE  ((DWORD)-10)
#define STD_OUTPUT_HANDLE ((DWORD)-11)
#define STD_ERROR_HANDLE  ((DWORD)-12)
#define ENABLE_PROCESSED_INPUT          0x0001
#define ENABLE_LINE_INPUT               0x0002
#define ENABLE_ECHO_INPUT               0x0004
#define ENABLE_WINDOW_INPUT             0x0008
#define ENABLE_MOUSE_INPUT              0x0010
#define ENABLE_INSERT_MODE              0x0020
#define ENABLE_QUICK_EDIT_MODE          0x0040
#define ENABLE_EXTENDED_FLAGS           0x0080
#define ENABLE_AUTO_POSITION            0x0100
#define ENABLE_VIRTUAL_TERMINAL_INPUT   0x0200
#define ENABLE_PROCESSED_OUTPUT         0x0001
#define ENABLE_WRAP_AT_EOL_OUTPUT       0x0002
#define ENABLE_VIRTUAL_TERMINAL_PROCESSING 0x0004
#define DISABLE_NEWLINE_AUTO_RETURN     0x0008
#define ENABLE_LVB_GRID_WORLDWIDE       0x0010

// Foreground / background console attribute bits (pinned).
#define FOREGROUND_BLUE                 0x0001
#define FOREGROUND_GREEN                0x0002
#define FOREGROUND_RED                  0x0004
#define FOREGROUND_INTENSITY            0x0008
#define BACKGROUND_BLUE                 0x0010
#define BACKGROUND_GREEN                0x0020
#define BACKGROUND_RED                  0x0040
#define BACKGROUND_INTENSITY            0x0080
#define COMMON_LVB_LEADING_BYTE         0x0100
#define COMMON_LVB_TRAILING_BYTE        0x0200
#define COMMON_LVB_GRID_HORIZONTAL      0x0400
#define COMMON_LVB_GRID_LVERTICAL       0x0800
#define COMMON_LVB_GRID_RVERTICAL       0x1000
#define COMMON_LVB_REVERSE_VIDEO        0x4000
#define COMMON_LVB_UNDERSCORE           0x8000

// Console control-event codes the SetConsoleCtrlHandler callback
// distinguishes between, as a ^C handler does.
#define CTRL_C_EVENT        0
#define CTRL_BREAK_EVENT    1
#define CTRL_CLOSE_EVENT    2
#define CTRL_LOGOFF_EVENT   5
#define CTRL_SHUTDOWN_EVENT 6

LPVOID VirtualAlloc(LPVOID lpAddress, SIZE_T dwSize, DWORD flAllocationType,
                    DWORD flProtect);
BOOL VirtualProtect(LPVOID lpAddress, SIZE_T dwSize, DWORD flNewProtect,
                    PDWORD lpflOldProtect);
BOOL VirtualFree(LPVOID lpAddress, SIZE_T dwSize, DWORD dwFreeType);
BOOL VirtualLock(LPVOID lpAddress, SIZE_T dwSize);
BOOL VirtualUnlock(LPVOID lpAddress, SIZE_T dwSize);
SIZE_T GetLargePageMinimum(void);
DWORD GetCurrentProcessorNumber(void);
/* IsProcessorFeaturePresent features (winnt.h). */
#define PF_ARM_SVE_I8MM_INSTRUCTIONS_AVAILABLE 57
#define PF_ARM_V82_I8MM_INSTRUCTIONS_AVAILABLE 66
BOOL IsProcessorFeaturePresent(DWORD ProcessorFeature);
BOOL GetNumaHighestNodeNumber(PULONG HighestNodeNumber);
BOOL GetNumaNodeProcessorMask(UCHAR Node, PULONGLONG ProcessorMask);
HMODULE LoadLibraryA(LPCSTR lpLibFileName);
// LoadLibraryExA: name, hFile (reserved, must be NULL), dwFlags.
// dwFlags bits (LOAD_*) control search-path and binding semantics.
HMODULE LoadLibraryExA(LPCSTR lpLibFileName, HANDLE hFile, DWORD dwFlags);
HMODULE LoadLibraryExW(LPCWSTR lpLibFileName, HANDLE hFile, DWORD dwFlags);
FARPROC GetProcAddress(HMODULE hModule, LPCSTR lpProcName);
BOOL FreeLibrary(HMODULE hLibModule);
DWORD GetLastError(VOID);
__attribute__((noreturn)) VOID ExitProcess(UINT uExitCode);
VOID Sleep(DWORD dwMilliseconds);
// Function-table registration for SEH-style stack unwinding on
// Win64. `EntryCount` is the number of `RUNTIME_FUNCTION`
// entries; `BaseAddress` is the image base the offsets are
// relative to.
BOOLEAN RtlAddFunctionTable(PRUNTIME_FUNCTION FunctionTable, DWORD EntryCount,
                            DWORD64 BaseAddress);
BOOLEAN RtlDeleteFunctionTable(PRUNTIME_FUNCTION FunctionTable);

// winnt.h's Interlocked names: the compiler's `_Interlocked` intrinsics,
// full barriers on both targets. InterlockedAdd is arm64's intrinsic and,
// on x64, the exchange-add plus the operand, as winnt.h defines it there.
#define InterlockedIncrement _InterlockedIncrement
#define InterlockedIncrement16 _InterlockedIncrement16
#define InterlockedIncrement64 _InterlockedIncrement64
#define InterlockedDecrement _InterlockedDecrement
#define InterlockedDecrement16 _InterlockedDecrement16
#define InterlockedDecrement64 _InterlockedDecrement64
#define InterlockedExchange _InterlockedExchange
#define InterlockedExchange8 _InterlockedExchange8
#define InterlockedExchange16 _InterlockedExchange16
#define InterlockedExchange64 _InterlockedExchange64
#define InterlockedExchangeAdd _InterlockedExchangeAdd
#define InterlockedExchangeAdd8 _InterlockedExchangeAdd8
#define InterlockedExchangeAdd16 _InterlockedExchangeAdd16
#define InterlockedExchangeAdd64 _InterlockedExchangeAdd64
#define InterlockedCompareExchange _InterlockedCompareExchange
#define InterlockedCompareExchange16 _InterlockedCompareExchange16
#define InterlockedCompareExchange64 _InterlockedCompareExchange64
#define InterlockedCompareExchange128 _InterlockedCompareExchange128
#define InterlockedAnd _InterlockedAnd
#define InterlockedAnd8 _InterlockedAnd8
#define InterlockedAnd16 _InterlockedAnd16
#define InterlockedAnd64 _InterlockedAnd64
#define InterlockedOr _InterlockedOr
#define InterlockedOr8 _InterlockedOr8
#define InterlockedOr16 _InterlockedOr16
#define InterlockedOr64 _InterlockedOr64
#define InterlockedXor _InterlockedXor
#define InterlockedXor8 _InterlockedXor8
#define InterlockedXor16 _InterlockedXor16
#define InterlockedXor64 _InterlockedXor64
#define InterlockedExchangePointer _InterlockedExchangePointer
#define InterlockedCompareExchangePointer _InterlockedCompareExchangePointer
#define InterlockedBitTestAndSet _interlockedbittestandset
#define InterlockedBitTestAndReset _interlockedbittestandreset
#define InterlockedBitTestAndSet64 _interlockedbittestandset64
#define InterlockedBitTestAndReset64 _interlockedbittestandreset64
#ifdef __aarch64__
#define InterlockedAdd _InterlockedAdd
#define InterlockedAdd64 _InterlockedAdd64
#else
static __inline LONG InterlockedAdd(LONG volatile *Addend, LONG Value)
{
    return _InterlockedExchangeAdd(Addend, Value) + Value;
}
static __inline LONG64 InterlockedAdd64(LONG64 volatile *Addend, LONG64 Value)
{
    return _InterlockedExchangeAdd64(Addend, Value) + Value;
}
#endif
// winnt.h's Acquire / Release / NoFence spellings: arm64's ordered
// intrinsics, and on x64, where each interlocked operation is a full
// barrier, the plain ones, as winnt.h maps them for each target.
#ifdef __aarch64__
#define __BADC_ORDERED(plain, ordered) ordered
#else
#define __BADC_ORDERED(plain, ordered) plain
#endif
#define InterlockedAddAcquire __BADC_ORDERED(InterlockedAdd, _InterlockedAdd_acq)
#define InterlockedAddAcquire64 __BADC_ORDERED(InterlockedAdd64, _InterlockedAdd64_acq)
#define InterlockedAddNoFence __BADC_ORDERED(InterlockedAdd, _InterlockedAdd_nf)
#define InterlockedAddNoFence64 __BADC_ORDERED(InterlockedAdd64, _InterlockedAdd64_nf)
#define InterlockedAddRelease __BADC_ORDERED(InterlockedAdd, _InterlockedAdd_rel)
#define InterlockedAddRelease64 __BADC_ORDERED(InterlockedAdd64, _InterlockedAdd64_rel)
#define InterlockedAnd64Acquire __BADC_ORDERED(_InterlockedAnd64, _InterlockedAnd64_acq)
#define InterlockedAnd64NoFence __BADC_ORDERED(_InterlockedAnd64, _InterlockedAnd64_nf)
#define InterlockedAnd64Release __BADC_ORDERED(_InterlockedAnd64, _InterlockedAnd64_rel)
#define InterlockedAndAcquire __BADC_ORDERED(_InterlockedAnd, _InterlockedAnd_acq)
#define InterlockedAndAcquire16 __BADC_ORDERED(_InterlockedAnd16, _InterlockedAnd16_acq)
#define InterlockedAndAcquire64 __BADC_ORDERED(_InterlockedAnd64, _InterlockedAnd64_acq)
#define InterlockedAndAcquire8 __BADC_ORDERED(_InterlockedAnd8, _InterlockedAnd8_acq)
#define InterlockedAndNoFence __BADC_ORDERED(_InterlockedAnd, _InterlockedAnd_nf)
#define InterlockedAndNoFence16 __BADC_ORDERED(_InterlockedAnd16, _InterlockedAnd16_nf)
#define InterlockedAndNoFence64 __BADC_ORDERED(_InterlockedAnd64, _InterlockedAnd64_nf)
#define InterlockedAndNoFence8 __BADC_ORDERED(_InterlockedAnd8, _InterlockedAnd8_nf)
#define InterlockedAndRelease __BADC_ORDERED(_InterlockedAnd, _InterlockedAnd_rel)
#define InterlockedAndRelease16 __BADC_ORDERED(_InterlockedAnd16, _InterlockedAnd16_rel)
#define InterlockedAndRelease64 __BADC_ORDERED(_InterlockedAnd64, _InterlockedAnd64_rel)
#define InterlockedAndRelease8 __BADC_ORDERED(_InterlockedAnd8, _InterlockedAnd8_rel)
#define InterlockedBitTestAndReset64Acquire __BADC_ORDERED(_interlockedbittestandreset64, _interlockedbittestandreset64_acq)
#define InterlockedBitTestAndReset64NoFence __BADC_ORDERED(_interlockedbittestandreset64, _interlockedbittestandreset64_nf)
#define InterlockedBitTestAndReset64Release __BADC_ORDERED(_interlockedbittestandreset64, _interlockedbittestandreset64_rel)
#define InterlockedBitTestAndResetAcquire __BADC_ORDERED(_interlockedbittestandreset, _interlockedbittestandreset_acq)
#define InterlockedBitTestAndResetNoFence __BADC_ORDERED(_interlockedbittestandreset, _interlockedbittestandreset_nf)
#define InterlockedBitTestAndResetRelease __BADC_ORDERED(_interlockedbittestandreset, _interlockedbittestandreset_rel)
#define InterlockedBitTestAndSet64Acquire __BADC_ORDERED(_interlockedbittestandset64, _interlockedbittestandset64_acq)
#define InterlockedBitTestAndSet64NoFence __BADC_ORDERED(_interlockedbittestandset64, _interlockedbittestandset64_nf)
#define InterlockedBitTestAndSet64Release __BADC_ORDERED(_interlockedbittestandset64, _interlockedbittestandset64_rel)
#define InterlockedBitTestAndSetAcquire __BADC_ORDERED(_interlockedbittestandset, _interlockedbittestandset_acq)
#define InterlockedBitTestAndSetNoFence __BADC_ORDERED(_interlockedbittestandset, _interlockedbittestandset_nf)
#define InterlockedBitTestAndSetRelease __BADC_ORDERED(_interlockedbittestandset, _interlockedbittestandset_rel)
#define InterlockedCompareExchangeAcquire __BADC_ORDERED(_InterlockedCompareExchange, _InterlockedCompareExchange_acq)
#define InterlockedCompareExchangeAcquire128 __BADC_ORDERED(_InterlockedCompareExchange128, _InterlockedCompareExchange128_acq)
#define InterlockedCompareExchangeAcquire16 __BADC_ORDERED(_InterlockedCompareExchange16, _InterlockedCompareExchange16_acq)
#define InterlockedCompareExchangeAcquire64 __BADC_ORDERED(_InterlockedCompareExchange64, _InterlockedCompareExchange64_acq)
#define InterlockedCompareExchangeNoFence __BADC_ORDERED(_InterlockedCompareExchange, _InterlockedCompareExchange_nf)
#define InterlockedCompareExchangeNoFence128 __BADC_ORDERED(_InterlockedCompareExchange128, _InterlockedCompareExchange128_nf)
#define InterlockedCompareExchangeNoFence16 __BADC_ORDERED(_InterlockedCompareExchange16, _InterlockedCompareExchange16_nf)
#define InterlockedCompareExchangeNoFence64 __BADC_ORDERED(_InterlockedCompareExchange64, _InterlockedCompareExchange64_nf)
#define InterlockedCompareExchangePointerAcquire __BADC_ORDERED(_InterlockedCompareExchangePointer, _InterlockedCompareExchangePointer_acq)
#define InterlockedCompareExchangePointerNoFence __BADC_ORDERED(_InterlockedCompareExchangePointer, _InterlockedCompareExchangePointer_nf)
#define InterlockedCompareExchangePointerRelease __BADC_ORDERED(_InterlockedCompareExchangePointer, _InterlockedCompareExchangePointer_rel)
#define InterlockedCompareExchangeRelease __BADC_ORDERED(_InterlockedCompareExchange, _InterlockedCompareExchange_rel)
#define InterlockedCompareExchangeRelease128 __BADC_ORDERED(_InterlockedCompareExchange128, _InterlockedCompareExchange128_rel)
#define InterlockedCompareExchangeRelease16 __BADC_ORDERED(_InterlockedCompareExchange16, _InterlockedCompareExchange16_rel)
#define InterlockedCompareExchangeRelease64 __BADC_ORDERED(_InterlockedCompareExchange64, _InterlockedCompareExchange64_rel)
#define InterlockedDecrementAcquire __BADC_ORDERED(_InterlockedDecrement, _InterlockedDecrement_acq)
#define InterlockedDecrementAcquire16 __BADC_ORDERED(_InterlockedDecrement16, _InterlockedDecrement16_acq)
#define InterlockedDecrementAcquire64 __BADC_ORDERED(_InterlockedDecrement64, _InterlockedDecrement64_acq)
#define InterlockedDecrementNoFence __BADC_ORDERED(_InterlockedDecrement, _InterlockedDecrement_nf)
#define InterlockedDecrementNoFence16 __BADC_ORDERED(_InterlockedDecrement16, _InterlockedDecrement16_nf)
#define InterlockedDecrementNoFence64 __BADC_ORDERED(_InterlockedDecrement64, _InterlockedDecrement64_nf)
#define InterlockedDecrementRelease __BADC_ORDERED(_InterlockedDecrement, _InterlockedDecrement_rel)
#define InterlockedDecrementRelease16 __BADC_ORDERED(_InterlockedDecrement16, _InterlockedDecrement16_rel)
#define InterlockedDecrementRelease64 __BADC_ORDERED(_InterlockedDecrement64, _InterlockedDecrement64_rel)
#define InterlockedExchangeAcquire __BADC_ORDERED(_InterlockedExchange, _InterlockedExchange_acq)
#define InterlockedExchangeAcquire16 __BADC_ORDERED(_InterlockedExchange16, _InterlockedExchange16_acq)
#define InterlockedExchangeAcquire64 __BADC_ORDERED(_InterlockedExchange64, _InterlockedExchange64_acq)
#define InterlockedExchangeAcquire8 __BADC_ORDERED(_InterlockedExchange8, _InterlockedExchange8_acq)
#define InterlockedExchangeAddAcquire __BADC_ORDERED(_InterlockedExchangeAdd, _InterlockedExchangeAdd_acq)
#define InterlockedExchangeAddAcquire64 __BADC_ORDERED(_InterlockedExchangeAdd64, _InterlockedExchangeAdd64_acq)
#define InterlockedExchangeAddNoFence __BADC_ORDERED(_InterlockedExchangeAdd, _InterlockedExchangeAdd_nf)
#define InterlockedExchangeAddNoFence64 __BADC_ORDERED(_InterlockedExchangeAdd64, _InterlockedExchangeAdd64_nf)
#define InterlockedExchangeAddRelease __BADC_ORDERED(_InterlockedExchangeAdd, _InterlockedExchangeAdd_rel)
#define InterlockedExchangeAddRelease64 __BADC_ORDERED(_InterlockedExchangeAdd64, _InterlockedExchangeAdd64_rel)
#define InterlockedExchangeNoFence __BADC_ORDERED(_InterlockedExchange, _InterlockedExchange_nf)
#define InterlockedExchangeNoFence16 __BADC_ORDERED(_InterlockedExchange16, _InterlockedExchange16_nf)
#define InterlockedExchangeNoFence64 __BADC_ORDERED(_InterlockedExchange64, _InterlockedExchange64_nf)
#define InterlockedExchangeNoFence8 __BADC_ORDERED(_InterlockedExchange8, _InterlockedExchange8_nf)
#define InterlockedExchangePointerAcquire __BADC_ORDERED(_InterlockedExchangePointer, _InterlockedExchangePointer_acq)
#define InterlockedExchangePointerNoFence __BADC_ORDERED(_InterlockedExchangePointer, _InterlockedExchangePointer_nf)
#define InterlockedExchangePointerRelease __BADC_ORDERED(_InterlockedExchangePointer, _InterlockedExchangePointer_rel)
#define InterlockedIncrementAcquire __BADC_ORDERED(_InterlockedIncrement, _InterlockedIncrement_acq)
#define InterlockedIncrementAcquire16 __BADC_ORDERED(_InterlockedIncrement16, _InterlockedIncrement16_acq)
#define InterlockedIncrementAcquire64 __BADC_ORDERED(_InterlockedIncrement64, _InterlockedIncrement64_acq)
#define InterlockedIncrementNoFence __BADC_ORDERED(_InterlockedIncrement, _InterlockedIncrement_nf)
#define InterlockedIncrementNoFence16 __BADC_ORDERED(_InterlockedIncrement16, _InterlockedIncrement16_nf)
#define InterlockedIncrementNoFence64 __BADC_ORDERED(_InterlockedIncrement64, _InterlockedIncrement64_nf)
#define InterlockedIncrementRelease __BADC_ORDERED(_InterlockedIncrement, _InterlockedIncrement_rel)
#define InterlockedIncrementRelease16 __BADC_ORDERED(_InterlockedIncrement16, _InterlockedIncrement16_rel)
#define InterlockedIncrementRelease64 __BADC_ORDERED(_InterlockedIncrement64, _InterlockedIncrement64_rel)
#define InterlockedOr64Acquire __BADC_ORDERED(_InterlockedOr64, _InterlockedOr64_acq)
#define InterlockedOr64NoFence __BADC_ORDERED(_InterlockedOr64, _InterlockedOr64_nf)
#define InterlockedOr64Release __BADC_ORDERED(_InterlockedOr64, _InterlockedOr64_rel)
#define InterlockedOrAcquire __BADC_ORDERED(_InterlockedOr, _InterlockedOr_acq)
#define InterlockedOrAcquire16 __BADC_ORDERED(_InterlockedOr16, _InterlockedOr16_acq)
#define InterlockedOrAcquire64 __BADC_ORDERED(_InterlockedOr64, _InterlockedOr64_acq)
#define InterlockedOrAcquire8 __BADC_ORDERED(_InterlockedOr8, _InterlockedOr8_acq)
#define InterlockedOrNoFence __BADC_ORDERED(_InterlockedOr, _InterlockedOr_nf)
#define InterlockedOrNoFence16 __BADC_ORDERED(_InterlockedOr16, _InterlockedOr16_nf)
#define InterlockedOrNoFence64 __BADC_ORDERED(_InterlockedOr64, _InterlockedOr64_nf)
#define InterlockedOrNoFence8 __BADC_ORDERED(_InterlockedOr8, _InterlockedOr8_nf)
#define InterlockedOrRelease __BADC_ORDERED(_InterlockedOr, _InterlockedOr_rel)
#define InterlockedOrRelease16 __BADC_ORDERED(_InterlockedOr16, _InterlockedOr16_rel)
#define InterlockedOrRelease64 __BADC_ORDERED(_InterlockedOr64, _InterlockedOr64_rel)
#define InterlockedOrRelease8 __BADC_ORDERED(_InterlockedOr8, _InterlockedOr8_rel)
#define InterlockedXor64Acquire __BADC_ORDERED(_InterlockedXor64, _InterlockedXor64_acq)
#define InterlockedXor64NoFence __BADC_ORDERED(_InterlockedXor64, _InterlockedXor64_nf)
#define InterlockedXor64Release __BADC_ORDERED(_InterlockedXor64, _InterlockedXor64_rel)
#define InterlockedXorAcquire __BADC_ORDERED(_InterlockedXor, _InterlockedXor_acq)
#define InterlockedXorAcquire16 __BADC_ORDERED(_InterlockedXor16, _InterlockedXor16_acq)
#define InterlockedXorAcquire64 __BADC_ORDERED(_InterlockedXor64, _InterlockedXor64_acq)
#define InterlockedXorAcquire8 __BADC_ORDERED(_InterlockedXor8, _InterlockedXor8_acq)
#define InterlockedXorNoFence __BADC_ORDERED(_InterlockedXor, _InterlockedXor_nf)
#define InterlockedXorNoFence16 __BADC_ORDERED(_InterlockedXor16, _InterlockedXor16_nf)
#define InterlockedXorNoFence64 __BADC_ORDERED(_InterlockedXor64, _InterlockedXor64_nf)
#define InterlockedXorNoFence8 __BADC_ORDERED(_InterlockedXor8, _InterlockedXor8_nf)
#define InterlockedXorRelease __BADC_ORDERED(_InterlockedXor, _InterlockedXor_rel)
#define InterlockedXorRelease16 __BADC_ORDERED(_InterlockedXor16, _InterlockedXor16_rel)
#define InterlockedXorRelease64 __BADC_ORDERED(_InterlockedXor64, _InterlockedXor64_rel)
#define InterlockedXorRelease8 __BADC_ORDERED(_InterlockedXor8, _InterlockedXor8_rel)
// winnt.h's spin-wait hint, and the current thread's environment block:
// NT_TIB.Self at gs:0x30 on x64, x18 on arm64.
struct _TEB;
#ifdef __aarch64__
#define YieldProcessor __yield
static __inline struct _TEB *NtCurrentTeb(void) { return (struct _TEB *)__getReg(18); }
#else
#define YieldProcessor _mm_pause
static __inline struct _TEB *NtCurrentTeb(void) { return (struct _TEB *)__readgsqword(0x30); }
#endif

// CreateThread returns a thread HANDLE (kernel object). Args
// mirror the Win32 prototype: lpThreadAttributes, dwStackSize,
// lpStartAddress, lpParameter, dwCreationFlags, lpThreadId.
HANDLE CreateThread(LPSECURITY_ATTRIBUTES lpThreadAttributes, SIZE_T dwStackSize,
                    LPTHREAD_START_ROUTINE lpStartAddress, LPVOID lpParameter,
                    DWORD dwCreationFlags, LPDWORD lpThreadId);
DWORD WaitForSingleObject(HANDLE hHandle, DWORD dwMilliseconds);
BOOL CloseHandle(HANDLE hObject);
BOOL GetExitCodeThread(HANDLE hThread, LPDWORD lpExitCode);
BOOL SetThreadPriority(HANDLE hThread, int nPriority);
int GetThreadPriority(HANDLE hThread);
// The levels SetThreadPriority takes (winbase.h).
#define THREAD_PRIORITY_IDLE          (-15)
#define THREAD_PRIORITY_LOWEST        (-2)
#define THREAD_PRIORITY_BELOW_NORMAL  (-1)
#define THREAD_PRIORITY_NORMAL        0
#define THREAD_PRIORITY_ABOVE_NORMAL  1
#define THREAD_PRIORITY_HIGHEST       2
#define THREAD_PRIORITY_TIME_CRITICAL 15
#define THREAD_PRIORITY_ERROR_RETURN  0x7FFFFFFF
__attribute__((noreturn)) VOID ExitThread(DWORD dwExitCode);
DWORD GetCurrentThreadId(VOID);
VOID InitializeCriticalSection(LPCRITICAL_SECTION lpCriticalSection);
// InitializeCriticalSectionEx(cs, spin, flags): the flag word selects debug
// info / no-dynamic-spin; c5 passes 0.
BOOL InitializeCriticalSectionEx(LPCRITICAL_SECTION lpCriticalSection,
                                 DWORD dwSpinCount, DWORD Flags);
VOID EnterCriticalSection(LPCRITICAL_SECTION lpCriticalSection);
VOID LeaveCriticalSection(LPCRITICAL_SECTION lpCriticalSection);
VOID DeleteCriticalSection(LPCRITICAL_SECTION lpCriticalSection);
DWORD TlsAlloc(VOID);
LPVOID TlsGetValue(DWORD dwTlsIndex);
BOOL TlsSetValue(DWORD dwTlsIndex, LPVOID lpTlsValue);
BOOL TlsFree(DWORD dwTlsIndex);
typedef VOID (WINAPI *PFLS_CALLBACK_FUNCTION)(PVOID lpFlsData);
DWORD FlsAlloc(PFLS_CALLBACK_FUNCTION lpCallback);
PVOID FlsGetValue(DWORD dwFlsIndex);
BOOL FlsSetValue(DWORD dwFlsIndex, PVOID lpFlsData);
BOOL FlsFree(DWORD dwFlsIndex);
VOID InitializeSRWLock(PSRWLOCK SRWLock);
VOID AcquireSRWLockExclusive(PSRWLOCK SRWLock);
VOID ReleaseSRWLockExclusive(PSRWLOCK SRWLock);
VOID AcquireSRWLockShared(PSRWLOCK SRWLock);
VOID ReleaseSRWLockShared(PSRWLOCK SRWLock);
BOOLEAN TryAcquireSRWLockExclusive(PSRWLOCK SRWLock);
BOOLEAN TryAcquireSRWLockShared(PSRWLOCK SRWLock);
VOID InitializeConditionVariable(PCONDITION_VARIABLE ConditionVariable);
BOOL SleepConditionVariableSRW(PCONDITION_VARIABLE ConditionVariable, PSRWLOCK SRWLock,
                               DWORD dwMilliseconds, ULONG Flags);
BOOL SleepConditionVariableCS(PCONDITION_VARIABLE ConditionVariable,
                              PCRITICAL_SECTION CriticalSection, DWORD dwMilliseconds);
VOID WakeConditionVariable(PCONDITION_VARIABLE ConditionVariable);
VOID WakeAllConditionVariable(PCONDITION_VARIABLE ConditionVariable);
HANDLE CreateSemaphoreW(LPSECURITY_ATTRIBUTES lpSemaphoreAttributes, LONG lInitialCount,
                        LONG lMaximumCount, LPCWSTR lpName);
HANDLE CreateSemaphoreA(LPSECURITY_ATTRIBUTES lpSemaphoreAttributes, LONG lInitialCount,
                        LONG lMaximumCount, LPCSTR lpName);
BOOL ReleaseSemaphore(HANDLE hSemaphore, LONG lReleaseCount, LPLONG lpPreviousCount);
HANDLE GetCurrentThread(VOID);
BOOL GetProcessTimes(HANDLE hProcess, LPFILETIME lpCreationTime, LPFILETIME lpExitTime,
                     LPFILETIME lpKernelTime, LPFILETIME lpUserTime);
BOOL CancelIoEx(HANDLE hFile, LPOVERLAPPED lpOverlapped);
BOOL GetNumberOfConsoleInputEvents(HANDLE hConsoleInput, LPDWORD lpNumberOfEvents);

// The SDK inlines SecureZeroMemory so the clear is not elided. badc does
// no dead-store elimination at -O0 (the build default), so a plain clear
// matches. A volatile form is the follow-up if the image is built -O.
#define SecureZeroMemory(ptr, cnt) memset((ptr), 0, (cnt))
// winbase.h block-memory aliases over the C library primitives.
#define ZeroMemory(dst, len)      memset((dst), 0, (len))
#define FillMemory(dst, len, val) memset((dst), (val), (len))
#define CopyMemory(dst, src, len) memcpy((dst), (src), (len))
#define MoveMemory(dst, src, len) memmove((dst), (src), (len))

typedef UINT_PTR SOCKET;
#define FAILED(hr) (((HRESULT)(hr)) < 0)
UINT SetErrorMode(UINT uMode);
UINT GetErrorMode(VOID);
DWORD WaitForMultipleObjects(DWORD nCount, const HANDLE *lpHandles, BOOL bWaitAll,
                             DWORD dwMilliseconds);
BOOL GetThreadTimes(HANDLE hThread, LPFILETIME lpCreationTime, LPFILETIME lpExitTime,
                    LPFILETIME lpKernelTime, LPFILETIME lpUserTime);
HANDLE OpenThread(DWORD dwDesiredAccess, BOOL bInheritHandle, DWORD dwThreadId);
int CompareStringOrdinal(LPCWCH lpString1, int cchCount1, LPCWCH lpString2,
                         int cchCount2, BOOL bIgnoreCase);

// String comparison, folding and classification (stringapiset.h, and the A
// forms winnls.h adds), from kernel32.dll.
#pragma binding(kernel32::CompareStringA,   "CompareStringA")
#pragma binding(kernel32::CompareStringW,   "CompareStringW")
#pragma binding(kernel32::CompareStringEx,  "CompareStringEx")
#pragma binding(kernel32::FoldStringA,      "FoldStringA")
#pragma binding(kernel32::FoldStringW,      "FoldStringW")
#pragma binding(kernel32::GetStringTypeA,   "GetStringTypeA")
#pragma binding(kernel32::GetStringTypeExA, "GetStringTypeExA")
#pragma binding(kernel32::GetStringTypeExW, "GetStringTypeExW")
typedef const CHAR  *PCNZCH;
typedef const WCHAR *PCNZWCH;
int CompareStringA(LCID Locale, DWORD dwCmpFlags, PCNZCH lpString1, int cchCount1,
                   PCNZCH lpString2, int cchCount2);
int CompareStringW(LCID Locale, DWORD dwCmpFlags, PCNZWCH lpString1, int cchCount1,
                   PCNZWCH lpString2, int cchCount2);
int CompareStringEx(LPCWSTR lpLocaleName, DWORD dwCmpFlags, LPCWCH lpString1, int cchCount1,
                    LPCWCH lpString2, int cchCount2, LPNLSVERSIONINFO lpVersionInformation,
                    LPVOID lpReserved, LPARAM lParam);
int FoldStringA(DWORD dwMapFlags, LPCSTR lpSrcStr, int cchSrc, LPSTR lpDestStr, int cchDest);
int FoldStringW(DWORD dwMapFlags, LPCWCH lpSrcStr, int cchSrc, LPWSTR lpDestStr, int cchDest);
BOOL GetStringTypeA(LCID Locale, DWORD dwInfoType, LPCSTR lpSrcStr, int cchSrc,
                    LPWORD lpCharType);
BOOL GetStringTypeExA(LCID Locale, DWORD dwInfoType, LPCSTR lpSrcStr, int cchSrc,
                      LPWORD lpCharType);
BOOL GetStringTypeExW(LCID Locale, DWORD dwInfoType, LPCWCH lpSrcStr, int cchSrc,
                      LPWORD lpCharType);
#define NORM_IGNORECASE            0x00000001
#define NORM_IGNORENONSPACE        0x00000002
#define NORM_IGNORESYMBOLS         0x00000004
#define LINGUISTIC_IGNORECASE      0x00000010
#define LINGUISTIC_IGNOREDIACRITIC 0x00000020
#define NORM_IGNOREKANATYPE        0x00010000
#define NORM_IGNOREWIDTH           0x00020000
#define NORM_LINGUISTIC_CASING     0x08000000
#define SORT_DIGITSASNUMBERS       0x00000008
#define SORT_STRINGSORT            0x00001000
#define MAP_FOLDCZONE              0x00000010
#define MAP_PRECOMPOSED            0x00000020
#define MAP_COMPOSITE              0x00000040
#define MAP_FOLDDIGITS             0x00000080
#define MAP_EXPAND_LIGATURES       0x00002000
#define C1_UPPER   0x0001
#define C1_LOWER   0x0002
#define C1_DIGIT   0x0004
#define C1_SPACE   0x0008
#define C1_PUNCT   0x0010
#define C1_CNTRL   0x0020
#define C1_BLANK   0x0040
#define C1_XDIGIT  0x0080
#define C1_ALPHA   0x0100
#define C1_DEFINED 0x0200
#define C2_LEFTTORIGHT      0x0001
#define C2_RIGHTTOLEFT      0x0002
#define C2_EUROPENUMBER     0x0003
#define C2_EUROPESEPARATOR  0x0004
#define C2_EUROPETERMINATOR 0x0005
#define C2_ARABICNUMBER     0x0006
#define C2_COMMONSEPARATOR  0x0007
#define C2_BLOCKSEPARATOR   0x0008
#define C2_SEGMENTSEPARATOR 0x0009
#define C2_WHITESPACE       0x000a
#define C2_OTHERNEUTRAL     0x000b
#define C2_NOTAPPLICABLE    0x0000
#define LANG_INVARIANT  0x7f
#define SUBLANG_NEUTRAL 0x00
#define SORT_DEFAULT    0x0
#define MAKELCID(lgid, srtid) ((DWORD)((((DWORD)((WORD)(srtid))) << 16) | ((DWORD)((WORD)(lgid)))))
#define LOCALE_INVARIANT (MAKELCID(MAKELANGID(LANG_INVARIANT, SUBLANG_NEUTRAL), SORT_DEFAULT))
BOOL GetOverlappedResult(HANDLE hFile, LPOVERLAPPED lpOverlapped,
                         LPDWORD lpNumberOfBytesTransferred, BOOL bWait);
NTSTATUS BCryptGenRandom(BCRYPT_ALG_HANDLE hAlgorithm, PUCHAR pbBuffer, ULONG cbBuffer,
                         ULONG dwFlags);
UINT GetACP(VOID);
UINT GetOEMCP(VOID);
int GetLocaleInfoA(LCID Locale, LCTYPE LCType, LPSTR lpLCData, int cchData);
DWORD GetFinalPathNameByHandleW(HANDLE hFile, LPWSTR lpszFilePath, DWORD cchFilePath,
                                DWORD dwFlags);
DWORD GetFinalPathNameByHandleA(HANDLE hFile, LPSTR lpszFilePath, DWORD cchFilePath,
                                DWORD dwFlags);
HANDLE CreateWaitableTimerExW(LPSECURITY_ATTRIBUTES lpTimerAttributes,
                              LPCWSTR lpTimerName, DWORD dwFlags, DWORD dwDesiredAccess);
BOOL ConnectNamedPipe(HANDLE hNamedPipe, LPOVERLAPPED lpOverlapped);
VOID GetCurrentThreadStackLimits(PULONG_PTR LowLimit, PULONG_PTR HighLimit);
BOOL SetThreadStackGuarantee(PULONG StackSizeInBytes);
DWORD GetModuleFileNameW(HMODULE hModule, LPWSTR lpFilename, DWORD nSize);
DWORD GetFileType(HANDLE hFile);
BOOL GetFileInformationByHandle(HANDLE hFile,
                                LPBY_HANDLE_FILE_INFORMATION lpFileInformation);
BOOL GetFileInformationByHandleEx(HANDLE hFile,
                                  FILE_INFO_BY_HANDLE_CLASS FileInformationClass,
                                  LPVOID lpFileInformation, DWORD dwBufferSize);
BOOL SetFileInformationByHandle(HANDLE hFile,
                                FILE_INFO_BY_HANDLE_CLASS FileInformationClass,
                                LPVOID lpFileInformation, DWORD dwBufferSize);
BOOL GetHandleInformation(HANDLE hObject, LPDWORD lpdwFlags);
BOOL SetHandleInformation(HANDLE hObject, DWORD dwMask, DWORD dwFlags);
BOOL GetNamedPipeHandleStateW(HANDLE hNamedPipe, LPDWORD lpState,
                              LPDWORD lpCurInstances, LPDWORD lpMaxCollectionCount,
                              LPDWORD lpCollectDataTimeout, LPWSTR lpUserName,
                              DWORD nMaxUserNameSize);
BOOL GetNamedPipeHandleStateA(HANDLE hNamedPipe, LPDWORD lpState,
                              LPDWORD lpCurInstances, LPDWORD lpMaxCollectionCount,
                              LPDWORD lpCollectDataTimeout, LPSTR lpUserName,
                              DWORD nMaxUserNameSize);
BOOL SetNamedPipeHandleState(HANDLE hNamedPipe, LPDWORD lpMode,
                             LPDWORD lpMaxCollectionCount, LPDWORD lpCollectDataTimeout);
BOOL CreatePipe(PHANDLE hReadPipe, PHANDLE hWritePipe,
                LPSECURITY_ATTRIBUTES lpPipeAttributes, DWORD nSize);
BOOL DeviceIoControl(HANDLE hDevice, DWORD dwIoControlCode, LPVOID lpInBuffer,
                     DWORD nInBufferSize, LPVOID lpOutBuffer, DWORD nOutBufferSize,
                     LPDWORD lpBytesReturned, LPOVERLAPPED lpOverlapped);
BOOL CreateHardLinkW(LPCWSTR lpFileName, LPCWSTR lpExistingFileName,
                     LPSECURITY_ATTRIBUTES lpSecurityAttributes);
BOOL CreateHardLinkA(LPCSTR lpFileName, LPCSTR lpExistingFileName,
                     LPSECURITY_ATTRIBUTES lpSecurityAttributes);
BOOLEAN CreateSymbolicLinkW(LPCWSTR lpSymlinkFileName, LPCWSTR lpTargetFileName,
                            DWORD dwFlags);
BOOLEAN CreateSymbolicLinkA(LPCSTR lpSymlinkFileName, LPCSTR lpTargetFileName,
                            DWORD dwFlags);
BOOL MoveFileW(LPCWSTR lpExistingFileName, LPCWSTR lpNewFileName);
BOOL MoveFileA(LPCSTR lpExistingFileName, LPCSTR lpNewFileName);
BOOL MoveFileExW(LPCWSTR lpExistingFileName, LPCWSTR lpNewFileName, DWORD dwFlags);
BOOL MoveFileExA(LPCSTR lpExistingFileName, LPCSTR lpNewFileName, DWORD dwFlags);
BOOL CopyFileW(LPCWSTR lpExistingFileName, LPCWSTR lpNewFileName, BOOL bFailIfExists);
BOOL CopyFileA(LPCSTR lpExistingFileName, LPCSTR lpNewFileName, BOOL bFailIfExists);
BOOL GlobalMemoryStatusEx(LPMEMORYSTATUSEX lpBuffer);
BOOL SetEnvironmentVariableW(LPCWSTR lpName, LPCWSTR lpValue);
BOOL SetEnvironmentVariableA(LPCSTR lpName, LPCSTR lpValue);
UINT GetDriveTypeW(LPCWSTR lpRootPathName);
UINT GetDriveTypeA(LPCSTR lpRootPathName);
BOOL GetDiskFreeSpaceExW(LPCWSTR lpDirectoryName,
                         PULARGE_INTEGER lpFreeBytesAvailableToCaller,
                         PULARGE_INTEGER lpTotalNumberOfBytes,
                         PULARGE_INTEGER lpTotalNumberOfFreeBytes);
BOOL GetDiskFreeSpaceExA(LPCSTR lpDirectoryName,
                         PULARGE_INTEGER lpFreeBytesAvailableToCaller,
                         PULARGE_INTEGER lpTotalNumberOfBytes,
                         PULARGE_INTEGER lpTotalNumberOfFreeBytes);
DWORD GetLogicalDriveStringsW(DWORD nBufferLength, LPWSTR lpBuffer);
BOOL GetVolumePathNameW(LPCWSTR lpszFileName, LPWSTR lpszVolumePathName,
                        DWORD cchBufferLength);
BOOL GetVolumePathNamesForVolumeNameW(LPCWSTR lpszVolumeName, LPWCH lpszVolumePathNames,
                                      DWORD cchBufferLength, PDWORD lpcchReturnLength);
HANDLE FindFirstVolumeW(LPWSTR lpszVolumeName, DWORD cchBufferLength);
BOOL FindNextVolumeW(HANDLE hFindVolume, LPWSTR lpszVolumeName, DWORD cchBufferLength);
BOOL FindVolumeClose(HANDLE hFindVolume);
DWORD GetActiveProcessorCount(WORD GroupNumber);
HANDLE OpenProcess(DWORD dwDesiredAccess, BOOL bInheritHandle, DWORD dwProcessId);
DLL_DIRECTORY_COOKIE AddDllDirectory(PCWSTR NewDirectory);
BOOL RemoveDllDirectory(DLL_DIRECTORY_COOKIE Cookie);
BOOL SetWaitableTimer(HANDLE hTimer, const LARGE_INTEGER *lpDueTime, LONG lPeriod,
                      PTIMERAPCROUTINE pfnCompletionRoutine,
                      LPVOID lpArgToCompletionRoutine, BOOL fResume);
BOOL SetWaitableTimerEx(HANDLE hTimer, const LARGE_INTEGER *lpDueTime, LONG lPeriod,
                        PTIMERAPCROUTINE pfnCompletionRoutine,
                        LPVOID lpArgToCompletionRoutine, PREASON_CONTEXT WakeContext,
                        ULONG TolerableDelay);
BOOL GetStringTypeW(DWORD dwInfoType, LPCWCH lpSrcStr, int cchSrc, LPWORD lpCharType);
DWORD PssCaptureSnapshot(HANDLE ProcessHandle, PSS_CAPTURE_FLAGS CaptureFlags,
                         DWORD ThreadContextFlags, HPSS *SnapshotHandle);
DWORD PssFreeSnapshot(HANDLE ProcessHandle, HPSS SnapshotHandle);
DWORD PssQuerySnapshot(HPSS SnapshotHandle,
                       PSS_QUERY_INFORMATION_CLASS InformationClass, void *Buffer,
                       DWORD BufferLength);
BOOL GetUserNameW(LPWSTR lpBuffer, LPDWORD pcbBuffer);
BOOL GetUserNameA(LPSTR lpBuffer, LPDWORD pcbBuffer);
BOOL ConvertStringSecurityDescriptorToSecurityDescriptorW(LPCWSTR StringSecurityDescriptor,
                                                          DWORD StringSDRevision,
                                                          PSECURITY_DESCRIPTOR *SecurityDescriptor,
                                                          PULONG SecurityDescriptorSize);
BOOL ConvertStringSecurityDescriptorToSecurityDescriptorA(LPCSTR StringSecurityDescriptor,
                                                          DWORD StringSDRevision,
                                                          PSECURITY_DESCRIPTOR *SecurityDescriptor,
                                                          PULONG SecurityDescriptorSize);
HRESULT PathCchSkipRoot(PCWSTR pszPath, PCWSTR *ppszRootEnd);
HRESULT PathCchCombineEx(PWSTR pszPathOut, size_t cchPathOut, PCWSTR pszPathIn,
                         PCWSTR pszMore, ULONG dwFlags);
DWORD GetFileVersionInfoSizeW(LPCWSTR lptstrFilename, LPDWORD lpdwHandle);
DWORD GetFileVersionInfoSizeA(LPCSTR lptstrFilename, LPDWORD lpdwHandle);
BOOL GetFileVersionInfoW(LPCWSTR lptstrFilename, DWORD dwHandle, DWORD dwLen,
                         LPVOID lpData);
BOOL GetFileVersionInfoA(LPCSTR lptstrFilename, DWORD dwHandle, DWORD dwLen,
                         LPVOID lpData);
BOOL VerQueryValueW(LPCVOID pBlock, LPCWSTR lpSubBlock, LPVOID *lplpBuffer, PUINT puLen);
BOOL VerQueryValueA(LPCVOID pBlock, LPCSTR lpSubBlock, LPVOID *lplpBuffer, PUINT puLen);

// advapi32 registry API (winreg.h). Each returns a LONG status
// (ERROR_SUCCESS on success); signatures track the Win32 wide forms.
LSTATUS RegCloseKey(HKEY hKey);
LSTATUS RegConnectRegistryW(LPCWSTR lpMachineName, HKEY hKey, PHKEY phkResult);
LSTATUS RegConnectRegistryA(LPCSTR lpMachineName, HKEY hKey, PHKEY phkResult);
LSTATUS RegCreateKeyW(HKEY hKey, LPCWSTR lpSubKey, PHKEY phkResult);
LSTATUS RegCreateKeyA(HKEY hKey, LPCSTR lpSubKey, PHKEY phkResult);
LSTATUS RegCreateKeyExW(HKEY hKey, LPCWSTR lpSubKey, DWORD Reserved, LPWSTR lpClass,
                        DWORD dwOptions, REGSAM samDesired,
                        const LPSECURITY_ATTRIBUTES lpSecurityAttributes,
                        PHKEY phkResult, LPDWORD lpdwDisposition);
LSTATUS RegCreateKeyExA(HKEY hKey, LPCSTR lpSubKey, DWORD Reserved, LPSTR lpClass,
                        DWORD dwOptions, REGSAM samDesired,
                        const LPSECURITY_ATTRIBUTES lpSecurityAttributes,
                        PHKEY phkResult, LPDWORD lpdwDisposition);
LSTATUS RegDeleteKeyW(HKEY hKey, LPCWSTR lpSubKey);
LSTATUS RegDeleteKeyA(HKEY hKey, LPCSTR lpSubKey);
LSTATUS RegDeleteKeyExW(HKEY hKey, LPCWSTR lpSubKey, REGSAM samDesired, DWORD Reserved);
LSTATUS RegDeleteKeyExA(HKEY hKey, LPCSTR lpSubKey, REGSAM samDesired, DWORD Reserved);
LSTATUS RegDeleteValueW(HKEY hKey, LPCWSTR lpValueName);
LSTATUS RegDeleteValueA(HKEY hKey, LPCSTR lpValueName);
LSTATUS RegDeleteTreeA(HKEY hKey, LPCSTR lpSubKey);
LSTATUS RegDeleteTreeW(HKEY hKey, LPCWSTR lpSubKey);
// Event-log sources (winbase.h) and the event types they report (winnt.h).
HANDLE RegisterEventSourceA(LPCSTR lpUNCServerName, LPCSTR lpSourceName);
HANDLE RegisterEventSourceW(LPCWSTR lpUNCServerName, LPCWSTR lpSourceName);
BOOL DeregisterEventSource(HANDLE hEventLog);
BOOL ReportEventA(HANDLE hEventLog, WORD wType, WORD wCategory, DWORD dwEventID,
                  PSID lpUserSid, WORD wNumStrings, DWORD dwDataSize, LPCSTR *lpStrings,
                  LPVOID lpRawData);
BOOL ReportEventW(HANDLE hEventLog, WORD wType, WORD wCategory, DWORD dwEventID,
                  PSID lpUserSid, WORD wNumStrings, DWORD dwDataSize, LPCWSTR *lpStrings,
                  LPVOID lpRawData);
#define EVENTLOG_SEQUENTIAL_READ       0x0001
#define EVENTLOG_SEEK_READ             0x0002
#define EVENTLOG_FORWARDS_READ         0x0004
#define EVENTLOG_BACKWARDS_READ        0x0008
#define EVENTLOG_SUCCESS               0x0000
#define EVENTLOG_ERROR_TYPE            0x0001
#define EVENTLOG_WARNING_TYPE          0x0002
#define EVENTLOG_INFORMATION_TYPE      0x0004
#define EVENTLOG_AUDIT_SUCCESS         0x0008
#define EVENTLOG_AUDIT_FAILURE         0x0010
#define EVENTLOG_START_PAIRED_EVENT    0x0001
#define EVENTLOG_END_PAIRED_EVENT      0x0002
#define EVENTLOG_END_ALL_PAIRED_EVENTS 0x0004
#define EVENTLOG_PAIRED_EVENT_ACTIVE   0x0008
#define EVENTLOG_PAIRED_EVENT_INACTIVE 0x0010
LSTATUS RegEnumKeyExW(HKEY hKey, DWORD dwIndex, LPWSTR lpName, LPDWORD lpcchName,
                      LPDWORD lpReserved, LPWSTR lpClass, LPDWORD lpcchClass,
                      PFILETIME lpftLastWriteTime);
LSTATUS RegEnumKeyExA(HKEY hKey, DWORD dwIndex, LPSTR lpName, LPDWORD lpcchName,
                      LPDWORD lpReserved, LPSTR lpClass, LPDWORD lpcchClass,
                      PFILETIME lpftLastWriteTime);
LSTATUS RegEnumValueW(HKEY hKey, DWORD dwIndex, LPWSTR lpValueName,
                      LPDWORD lpcchValueName, LPDWORD lpReserved, LPDWORD lpType,
                      LPBYTE lpData, LPDWORD lpcbData);
LSTATUS RegEnumValueA(HKEY hKey, DWORD dwIndex, LPSTR lpValueName,
                      LPDWORD lpcchValueName, LPDWORD lpReserved, LPDWORD lpType,
                      LPBYTE lpData, LPDWORD lpcbData);
LSTATUS RegFlushKey(HKEY hKey);
LSTATUS RegLoadKeyW(HKEY hKey, LPCWSTR lpSubKey, LPCWSTR lpFile);
LSTATUS RegLoadKeyA(HKEY hKey, LPCSTR lpSubKey, LPCSTR lpFile);
LSTATUS RegOpenKeyExW(HKEY hKey, LPCWSTR lpSubKey, DWORD ulOptions, REGSAM samDesired,
                      PHKEY phkResult);
LSTATUS RegOpenKeyExA(HKEY hKey, LPCSTR lpSubKey, DWORD ulOptions, REGSAM samDesired,
                      PHKEY phkResult);
LSTATUS RegQueryInfoKeyW(HKEY hKey, LPWSTR lpClass, LPDWORD lpcchClass,
                         LPDWORD lpReserved, LPDWORD lpcSubKeys,
                         LPDWORD lpcbMaxSubKeyLen, LPDWORD lpcbMaxClassLen,
                         LPDWORD lpcValues, LPDWORD lpcbMaxValueNameLen,
                         LPDWORD lpcbMaxValueLen, LPDWORD lpcbSecurityDescriptor,
                         PFILETIME lpftLastWriteTime);
LSTATUS RegQueryInfoKeyA(HKEY hKey, LPSTR lpClass, LPDWORD lpcchClass,
                         LPDWORD lpReserved, LPDWORD lpcSubKeys,
                         LPDWORD lpcbMaxSubKeyLen, LPDWORD lpcbMaxClassLen,
                         LPDWORD lpcValues, LPDWORD lpcbMaxValueNameLen,
                         LPDWORD lpcbMaxValueLen, LPDWORD lpcbSecurityDescriptor,
                         PFILETIME lpftLastWriteTime);
LSTATUS RegQueryValueExW(HKEY hKey, LPCWSTR lpValueName, LPDWORD lpReserved,
                         LPDWORD lpType, LPBYTE lpData, LPDWORD lpcbData);
LSTATUS RegQueryValueExA(HKEY hKey, LPCSTR lpValueName, LPDWORD lpReserved,
                         LPDWORD lpType, LPBYTE lpData, LPDWORD lpcbData);
LSTATUS RegSaveKeyW(HKEY hKey, LPCWSTR lpFile,
                    const LPSECURITY_ATTRIBUTES lpSecurityAttributes);
LSTATUS RegSaveKeyA(HKEY hKey, LPCSTR lpFile,
                    const LPSECURITY_ATTRIBUTES lpSecurityAttributes);
LSTATUS RegSetValueExW(HKEY hKey, LPCWSTR lpValueName, DWORD Reserved, DWORD dwType,
                       const BYTE *lpData, DWORD cbData);
LSTATUS RegSetValueExA(HKEY hKey, LPCSTR lpValueName, DWORD Reserved, DWORD dwType,
                       const BYTE *lpData, DWORD cbData);

// kernel32 surface a static table of function pointers may take the
// address of; each binding puts the import in scope for the static
// initializer.
#pragma binding(kernel32::AreFileApisANSI,         "AreFileApisANSI")
#pragma binding(kernel32::CancelIo,                "CancelIo")
#pragma binding(kernel32::CreateEventA,            "CreateEventA")
#pragma binding(kernel32::FlushViewOfFile,         "FlushViewOfFile")
#pragma binding(kernel32::GetModuleHandleA,        "GetModuleHandleA")
#pragma binding(kernel32::GetModuleHandleW,        "GetModuleHandleW")
#pragma binding(kernel32::GetModuleHandleExA,      "GetModuleHandleExA")
#pragma binding(kernel32::GetModuleHandleExW,      "GetModuleHandleExW")
#pragma binding(kernel32::GetNativeSystemInfo,     "GetNativeSystemInfo")
#pragma binding(kernel32::GetProcessHeap,          "GetProcessHeap")
#pragma binding(kernel32::GetProcAddressA,         "GetProcAddress")
// CharLowerW / CharUpperW are user32.dll exports (winuser.h).
#pragma dylib(user32, "user32.dll")
#pragma binding(user32::CharLowerW,                "CharLowerW")
#pragma binding(user32::CharLowerA,                "CharLowerA")
#pragma binding(user32::CharUpperW,                "CharUpperW")
#pragma binding(user32::CharUpperA,                "CharUpperA")
#pragma binding(kernel32::CreateFileA,             "CreateFileA")
#pragma binding(kernel32::CreateFileTransactedA,   "CreateFileTransactedA")
#pragma binding(kernel32::CreateFileTransactedW,   "CreateFileTransactedW")
#pragma binding(kernel32::CreateFileMappingA,      "CreateFileMappingA")
#pragma binding(kernel32::CreateFileMappingW,      "CreateFileMappingW")
#pragma binding(kernel32::CreateFileW,             "CreateFileW")
#pragma binding(kernel32::CreateMutexW,            "CreateMutexW")
#pragma binding(kernel32::DeleteFileA,             "DeleteFileA")
#pragma binding(kernel32::DeleteFileW,             "DeleteFileW")
#pragma binding(kernel32::FileTimeToLocalFileTime, "FileTimeToLocalFileTime")
#pragma binding(kernel32::FileTimeToSystemTime,    "FileTimeToSystemTime")
#pragma binding(kernel32::FlushFileBuffers,        "FlushFileBuffers")
#pragma binding(kernel32::FormatMessageA,          "FormatMessageA")
#pragma binding(kernel32::FormatMessageW,          "FormatMessageW")
#pragma binding(kernel32::GetCurrentProcessId,     "GetCurrentProcessId")
#pragma binding(kernel32::GetProcessId,            "GetProcessId")
#pragma binding(kernel32::lstrcpyA,                "lstrcpyA")
#pragma binding(kernel32::lstrcpyW,                "lstrcpyW")
#pragma binding(kernel32::lstrlenA,                "lstrlenA")
#pragma binding(kernel32::lstrlenW,                "lstrlenW")
#pragma binding(kernel32::GetDiskFreeSpaceA,       "GetDiskFreeSpaceA")
#pragma binding(kernel32::GetDiskFreeSpaceW,       "GetDiskFreeSpaceW")
#pragma binding(kernel32::GetFileAttributesA,      "GetFileAttributesA")
#pragma binding(kernel32::GetFileAttributesExW,    "GetFileAttributesExW")
#pragma binding(kernel32::GetFileAttributesExA,    "GetFileAttributesExA")
#pragma binding(kernel32::GetFileAttributesW,      "GetFileAttributesW")
#pragma binding(kernel32::GetFileSize,             "GetFileSize")
#pragma binding(kernel32::GetFullPathNameA,        "GetFullPathNameA")
#pragma binding(kernel32::GetFullPathNameW,        "GetFullPathNameW")
#pragma binding(kernel32::GetSystemInfo,           "GetSystemInfo")
#pragma binding(kernel32::GetSystemTime,           "GetSystemTime")
#pragma binding(kernel32::GetSystemTimeAsFileTime, "GetSystemTimeAsFileTime")
#pragma binding(kernel32::GetTempPathA,            "GetTempPathA")
#pragma binding(kernel32::GetTempPathW,            "GetTempPathW")
#pragma binding(kernel32::GetTickCount,            "GetTickCount")
#pragma binding(kernel32::GetVersionExA,           "GetVersionExA")
#pragma binding(kernel32::GetVersionExW,           "GetVersionExW")
#pragma binding(kernel32::VerifyVersionInfoA,      "VerifyVersionInfoA")
#pragma binding(kernel32::VerifyVersionInfoW,      "VerifyVersionInfoW")
#pragma binding(kernel32::VerSetConditionMask,     "VerSetConditionMask")
#pragma binding(kernel32::GetComputerNameExW,      "GetComputerNameExW")
#pragma binding(kernel32::GetComputerNameExA,      "GetComputerNameExA")
#pragma binding(kernel32::HeapAlloc,               "HeapAlloc")
#pragma binding(kernel32::HeapCompact,             "HeapCompact")
#pragma binding(kernel32::HeapCreate,              "HeapCreate")
#pragma binding(kernel32::HeapDestroy,             "HeapDestroy")
#pragma binding(kernel32::HeapFree,                "HeapFree")
#pragma binding(kernel32::HeapReAlloc,             "HeapReAlloc")
#pragma binding(kernel32::HeapSize,                "HeapSize")
#pragma binding(kernel32::HeapValidate,            "HeapValidate")
#pragma binding(kernel32::LoadLibraryW,            "LoadLibraryW")
#pragma binding(kernel32::LocalFree,               "LocalFree")
#pragma binding(kernel32::LockFile,                "LockFile")
#pragma binding(kernel32::LockFileEx,              "LockFileEx")
#pragma binding(kernel32::MapViewOfFile,           "MapViewOfFile")
#pragma binding(kernel32::MultiByteToWideChar,     "MultiByteToWideChar")
#pragma binding(kernel32::OutputDebugStringA,      "OutputDebugStringA")
#pragma binding(kernel32::OutputDebugStringW,      "OutputDebugStringW")
#pragma binding(kernel32::QueryPerformanceCounter, "QueryPerformanceCounter")
#pragma binding(kernel32::ReadFile,                "ReadFile")
#pragma binding(kernel32::SetEndOfFile,            "SetEndOfFile")
#pragma binding(kernel32::SetFilePointer,          "SetFilePointer")
#pragma binding(kernel32::SystemTimeToFileTime,    "SystemTimeToFileTime")
#pragma binding(kernel32::UnlockFile,              "UnlockFile")
#pragma binding(kernel32::UnlockFileEx,            "UnlockFileEx")
#pragma binding(kernel32::UnmapViewOfFile,         "UnmapViewOfFile")
#pragma binding(kernel32::WaitForSingleObjectEx,   "WaitForSingleObjectEx")
#pragma binding(kernel32::WideCharToMultiByte,     "WideCharToMultiByte")
#pragma binding(kernel32::WriteFile,               "WriteFile")
#pragma binding(kernel32::FindFirstFileA,          "FindFirstFileA")
#pragma binding(kernel32::FindFirstFileW,          "FindFirstFileW")
#pragma binding(kernel32::FindNextFileA,           "FindNextFileA")
#pragma binding(kernel32::FindNextFileW,           "FindNextFileW")
#pragma binding(kernel32::FindClose,               "FindClose")
#pragma binding(kernel32::SetCurrentDirectoryA,    "SetCurrentDirectoryA")
#pragma binding(kernel32::SetCurrentDirectoryW,    "SetCurrentDirectoryW")
#pragma binding(kernel32::GetCurrentDirectoryA,    "GetCurrentDirectoryA")
#pragma binding(kernel32::GetCurrentDirectoryW,    "GetCurrentDirectoryW")
#pragma binding(kernel32::CreateDirectoryA,        "CreateDirectoryA")
#pragma binding(kernel32::CreateDirectoryW,        "CreateDirectoryW")
#pragma binding(kernel32::RemoveDirectoryA,        "RemoveDirectoryA")
#pragma binding(kernel32::RemoveDirectoryW,        "RemoveDirectoryW")
#pragma binding(kernel32::SetFileAttributesA,      "SetFileAttributesA")
#pragma binding(kernel32::SetFileAttributesW,      "SetFileAttributesW")
#pragma binding(kernel32::GetEnvironmentVariableA, "GetEnvironmentVariableA")
#pragma binding(kernel32::GetEnvironmentVariableW, "GetEnvironmentVariableW")
#pragma binding(kernel32::SetFileTime,             "SetFileTime")
#pragma binding(kernel32::GetFileTime,             "GetFileTime")
#pragma binding(kernel32::GetTempFileNameA,        "GetTempFileNameA")
#pragma binding(kernel32::GetTempFileNameW,        "GetTempFileNameW")
#pragma binding(kernel32::GetCurrentProcess,       "GetCurrentProcess")
#pragma binding(kernel32::FlushInstructionCache,   "FlushInstructionCache")
#pragma binding(kernel32::DuplicateHandle,         "DuplicateHandle")
#pragma binding(kernel32::SetFilePointerEx,        "SetFilePointerEx")
#pragma binding(kernel32::GetFileSizeEx,           "GetFileSizeEx")
#pragma binding(kernel32::CreateMutexA,            "CreateMutexA")
#pragma binding(kernel32::CreateEventW,            "CreateEventW")
#pragma binding(kernel32::ReleaseMutex,            "ReleaseMutex")
#pragma binding(kernel32::SetEvent,                "SetEvent")
#pragma binding(kernel32::ResetEvent,              "ResetEvent")
#pragma binding(kernel32::CreateIoCompletionPort,  "CreateIoCompletionPort")
#pragma binding(kernel32::GetQueuedCompletionStatus, "GetQueuedCompletionStatus")
#pragma binding(kernel32::PostQueuedCompletionStatus, "PostQueuedCompletionStatus")
#pragma binding(kernel32::RegisterWaitForSingleObject, "RegisterWaitForSingleObject")
#pragma binding(kernel32::UnregisterWait,          "UnregisterWait")
#pragma binding(kernel32::UnregisterWaitEx,        "UnregisterWaitEx")
#pragma binding(kernel32::OpenMutexA,              "OpenMutexA")
#pragma binding(kernel32::OpenMutexW,              "OpenMutexW")
#pragma binding(kernel32::OpenEventA,              "OpenEventA")
#pragma binding(kernel32::OpenEventW,              "OpenEventW")
#pragma binding(kernel32::RaiseException,          "RaiseException")
#pragma binding(kernel32::IsDebuggerPresent,       "IsDebuggerPresent")
#pragma binding(kernel32::DebugBreak,              "DebugBreak")
#pragma binding(kernel32::SetUnhandledExceptionFilter, "SetUnhandledExceptionFilter")
#pragma binding(kernel32::AddVectoredExceptionHandler, "AddVectoredExceptionHandler")
#pragma binding(kernel32::RemoveVectoredExceptionHandler, "RemoveVectoredExceptionHandler")
#pragma binding(kernel32::TerminateProcess,        "TerminateProcess")
#pragma binding(kernel32::GetSystemDirectoryA,     "GetSystemDirectoryA")
#pragma binding(kernel32::GetSystemDirectoryW,     "GetSystemDirectoryW")
#pragma binding(kernel32::GetWindowsDirectoryA,    "GetWindowsDirectoryA")
#pragma binding(kernel32::GetWindowsDirectoryW,    "GetWindowsDirectoryW")
#pragma binding(kernel32::ExpandEnvironmentStringsA, "ExpandEnvironmentStringsA")
#pragma binding(kernel32::ExpandEnvironmentStringsW, "ExpandEnvironmentStringsW")
#pragma binding(kernel32::SearchPathA,             "SearchPathA")
#pragma binding(kernel32::SearchPathW,             "SearchPathW")
#pragma binding(kernel32::CreateProcessA,          "CreateProcessA")
#pragma binding(kernel32::CreateProcessW,          "CreateProcessW")
#pragma binding(kernel32::GetStdHandle,            "GetStdHandle")
#pragma binding(kernel32::SetStdHandle,            "SetStdHandle")
#pragma binding(kernel32::GetConsoleMode,          "GetConsoleMode")
#pragma binding(kernel32::SetConsoleMode,          "SetConsoleMode")
#pragma binding(kernel32::GetConsoleOutputCP,      "GetConsoleOutputCP")
#pragma binding(kernel32::SetConsoleOutputCP,      "SetConsoleOutputCP")
#pragma binding(kernel32::GetConsoleCP,            "GetConsoleCP")
#pragma binding(kernel32::SetConsoleCP,            "SetConsoleCP")
#pragma binding(kernel32::WriteConsoleW,           "WriteConsoleW")
#pragma binding(kernel32::WriteConsoleA,           "WriteConsoleA")
#pragma binding(kernel32::ReadConsoleW,            "ReadConsoleW")
#pragma binding(kernel32::ReadConsoleA,            "ReadConsoleA")
#pragma binding(kernel32::FlushConsoleInputBuffer, "FlushConsoleInputBuffer")
#pragma binding(kernel32::GetConsoleScreenBufferInfo, "GetConsoleScreenBufferInfo")
#pragma binding(kernel32::SetConsoleScreenBufferSize, "SetConsoleScreenBufferSize")
#pragma binding(kernel32::SetConsoleCursorPosition, "SetConsoleCursorPosition")
#pragma binding(kernel32::SetConsoleTextAttribute, "SetConsoleTextAttribute")
#pragma binding(kernel32::FillConsoleOutputCharacterA, "FillConsoleOutputCharacterA")
#pragma binding(kernel32::FillConsoleOutputCharacterW, "FillConsoleOutputCharacterW")
#pragma binding(kernel32::FillConsoleOutputAttribute, "FillConsoleOutputAttribute")
#pragma binding(kernel32::ScrollConsoleScreenBufferA, "ScrollConsoleScreenBufferA")
#pragma binding(kernel32::ScrollConsoleScreenBufferW, "ScrollConsoleScreenBufferW")
#pragma binding(kernel32::SetConsoleTitleA,        "SetConsoleTitleA")
#pragma binding(kernel32::SetConsoleTitleW,        "SetConsoleTitleW")
#pragma binding(kernel32::GetConsoleTitleA,        "GetConsoleTitleA")
#pragma binding(kernel32::GetConsoleTitleW,        "GetConsoleTitleW")
#pragma binding(kernel32::PeekConsoleInputA,       "PeekConsoleInputA")
#pragma binding(kernel32::PeekConsoleInputW,       "PeekConsoleInputW")
#pragma binding(kernel32::ReadConsoleInputA,       "ReadConsoleInputA")
#pragma binding(kernel32::ReadConsoleInputW,       "ReadConsoleInputW")
#pragma binding(kernel32::WriteConsoleInputA,      "WriteConsoleInputA")
#pragma binding(kernel32::WriteConsoleInputW,      "WriteConsoleInputW")
#pragma binding(kernel32::SetConsoleCtrlHandler,   "SetConsoleCtrlHandler")
#pragma binding(kernel32::GenerateConsoleCtrlEvent,"GenerateConsoleCtrlEvent")
#pragma binding(kernel32::AllocConsole,            "AllocConsole")
#pragma binding(kernel32::FreeConsole,             "FreeConsole")
#pragma binding(kernel32::AttachConsole,           "AttachConsole")
#pragma binding(kernel32::GetConsoleProcessList,   "GetConsoleProcessList")
#pragma binding(kernel32::GetConsoleWindow,        "GetConsoleWindow")
#pragma binding(kernel32::GetSystemTimePreciseAsFileTime, "GetSystemTimePreciseAsFileTime")
#pragma binding(kernel32::QueryPerformanceFrequency, "QueryPerformanceFrequency")
#pragma binding(kernel32::GetSystemTimeAdjustment, "GetSystemTimeAdjustment")
#pragma binding(kernel32::SetSystemTime,           "SetSystemTime")
#pragma binding(kernel32::GetTickCount64,          "GetTickCount64")
#pragma binding(kernel32::SwitchToThread,          "SwitchToThread")
#pragma binding(kernel32::SleepEx,                 "SleepEx")
#pragma binding(kernel32::GetTimeZoneInformation,  "GetTimeZoneInformation")
#pragma binding(kernel32::SystemTimeToTzSpecificLocalTime, "SystemTimeToTzSpecificLocalTime")
#pragma binding(kernel32::TzSpecificLocalTimeToSystemTime, "TzSpecificLocalTimeToSystemTime")
#pragma binding(kernel32::GetLocalTime,            "GetLocalTime")
#pragma binding(kernel32::SetLastError,            "SetLastError")
// UuidCreate / UuidCreateSequential are rpcrt4.dll exports (rpcdce.h);
// binding them to kernel32 fails at load.
#pragma dylib(rpcrt4, "rpcrt4.dll")
#pragma binding(rpcrt4::UuidCreate,                "UuidCreate")
#pragma binding(rpcrt4::UuidCreateSequential,      "UuidCreateSequential")

// Prototypes carry the SDK's types: a program that declares one of these
// functions itself, as the SDK spells it, redeclares the same type.
BOOL AreFileApisANSI(VOID);
BOOL CancelIo(HANDLE hFile);
HANDLE CreateEventA(LPSECURITY_ATTRIBUTES lpEventAttributes, BOOL bManualReset,
                    BOOL bInitialState, LPCSTR lpName);
BOOL FlushViewOfFile(LPCVOID lpBaseAddress, SIZE_T dwNumberOfBytesToFlush);
HMODULE GetModuleHandleA(LPCSTR lpModuleName);
HMODULE GetModuleHandleW(LPCWSTR lpModuleName);
#define GET_MODULE_HANDLE_EX_FLAG_PIN                0x1
#define GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT 0x2
#define GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS       0x4
BOOL GetModuleHandleExA(DWORD dwFlags, LPCSTR lpModuleName, HMODULE *phModule);
BOOL GetModuleHandleExW(DWORD dwFlags, LPCWSTR lpModuleName, HMODULE *phModule);
VOID GetNativeSystemInfo(LPSYSTEM_INFO lpSystemInfo);
HANDLE GetProcessHeap(VOID);
FARPROC GetProcAddressA(HMODULE hModule, LPCSTR lpProcName);
LPWSTR CharLowerW(LPWSTR lpsz);
LPSTR CharLowerA(LPSTR lpsz);
LPWSTR CharUpperW(LPWSTR lpsz);
LPSTR CharUpperA(LPSTR lpsz);
HANDLE CreateFileA(LPCSTR lpFileName, DWORD dwDesiredAccess, DWORD dwShareMode,
                   LPSECURITY_ATTRIBUTES lpSecurityAttributes,
                   DWORD dwCreationDisposition, DWORD dwFlagsAndAttributes,
                   HANDLE hTemplateFile);
HANDLE CreateFileMappingA(HANDLE hFile, LPSECURITY_ATTRIBUTES lpFileMappingAttributes,
                          DWORD flProtect, DWORD dwMaximumSizeHigh,
                          DWORD dwMaximumSizeLow, LPCSTR lpName);
HANDLE CreateFileMappingW(HANDLE hFile, LPSECURITY_ATTRIBUTES lpFileMappingAttributes,
                          DWORD flProtect, DWORD dwMaximumSizeHigh,
                          DWORD dwMaximumSizeLow, LPCWSTR lpName);
HANDLE CreateFileW(LPCWSTR lpFileName, DWORD dwDesiredAccess, DWORD dwShareMode,
                   LPSECURITY_ATTRIBUTES lpSecurityAttributes,
                   DWORD dwCreationDisposition, DWORD dwFlagsAndAttributes,
                   HANDLE hTemplateFile);
HANDLE CreateFileTransactedA(LPCSTR lpFileName, DWORD dwDesiredAccess,
                             DWORD dwShareMode,
                             LPSECURITY_ATTRIBUTES lpSecurityAttributes,
                             DWORD dwCreationDisposition, DWORD dwFlagsAndAttributes,
                             HANDLE hTemplateFile, HANDLE hTransaction,
                             PUSHORT pusMiniVersion, PVOID lpExtendedParameter);
HANDLE CreateFileTransactedW(LPCWSTR lpFileName, DWORD dwDesiredAccess,
                             DWORD dwShareMode,
                             LPSECURITY_ATTRIBUTES lpSecurityAttributes,
                             DWORD dwCreationDisposition, DWORD dwFlagsAndAttributes,
                             HANDLE hTemplateFile, HANDLE hTransaction,
                             PUSHORT pusMiniVersion, PVOID lpExtendedParameter);
DWORD GetProcessId(HANDLE Process);
LPSTR lstrcpyA(LPSTR lpString1, LPCSTR lpString2);
LPWSTR lstrcpyW(LPWSTR lpString1, LPCWSTR lpString2);
int lstrlenA(LPCSTR lpString);
int lstrlenW(LPCWSTR lpString);
HANDLE CreateMutexW(LPSECURITY_ATTRIBUTES lpMutexAttributes, BOOL bInitialOwner,
                    LPCWSTR lpName);
BOOL DeleteFileA(LPCSTR lpFileName);
BOOL DeleteFileW(LPCWSTR lpFileName);
BOOL FileTimeToLocalFileTime(const FILETIME *lpFileTime, LPFILETIME lpLocalFileTime);
BOOL FileTimeToSystemTime(const FILETIME *lpFileTime, LPSYSTEMTIME lpSystemTime);
BOOL FlushFileBuffers(HANDLE hFile);
DWORD FormatMessageA(DWORD dwFlags, LPCVOID lpSource, DWORD dwMessageId,
                     DWORD dwLanguageId, LPSTR lpBuffer, DWORD nSize, va_list *Arguments);
DWORD FormatMessageW(DWORD dwFlags, LPCVOID lpSource, DWORD dwMessageId,
                     DWORD dwLanguageId, LPWSTR lpBuffer, DWORD nSize,
                     va_list *Arguments);
DWORD GetCurrentProcessId(VOID);
BOOL GetDiskFreeSpaceA(LPCSTR lpRootPathName, LPDWORD lpSectorsPerCluster,
                       LPDWORD lpBytesPerSector, LPDWORD lpNumberOfFreeClusters,
                       LPDWORD lpTotalNumberOfClusters);
BOOL GetDiskFreeSpaceW(LPCWSTR lpRootPathName, LPDWORD lpSectorsPerCluster,
                       LPDWORD lpBytesPerSector, LPDWORD lpNumberOfFreeClusters,
                       LPDWORD lpTotalNumberOfClusters);
DWORD GetFileAttributesA(LPCSTR lpFileName);
BOOL GetFileAttributesExW(LPCWSTR lpFileName, GET_FILEEX_INFO_LEVELS fInfoLevelId,
                          LPVOID lpFileInformation);
BOOL GetFileAttributesExA(LPCSTR lpFileName, GET_FILEEX_INFO_LEVELS fInfoLevelId,
                          LPVOID lpFileInformation);
DWORD GetFileAttributesW(LPCWSTR lpFileName);
DWORD GetFileSize(HANDLE hFile, LPDWORD lpFileSizeHigh);
DWORD GetFullPathNameA(LPCSTR lpFileName, DWORD nBufferLength, LPSTR lpBuffer,
                       LPSTR *lpFilePart);
DWORD GetFullPathNameW(LPCWSTR lpFileName, DWORD nBufferLength, LPWSTR lpBuffer,
                       LPWSTR *lpFilePart);
VOID GetSystemInfo(LPSYSTEM_INFO lpSystemInfo);
VOID GetSystemTime(LPSYSTEMTIME lpSystemTime);
VOID GetSystemTimeAsFileTime(LPFILETIME lpSystemTimeAsFileTime);
DWORD GetTempPathA(DWORD nBufferLength, LPSTR lpBuffer);
DWORD GetTempPathW(DWORD nBufferLength, LPWSTR lpBuffer);
DWORD GetTickCount(VOID);
BOOL GetVersionExA(LPOSVERSIONINFOA lpVersionInformation);
BOOL GetVersionExW(LPOSVERSIONINFOW lpVersionInformation);
BOOL VerifyVersionInfoA(LPOSVERSIONINFOEXA lpVersionInformation, DWORD dwTypeMask,
                        DWORDLONG dwlConditionMask);
BOOL VerifyVersionInfoW(LPOSVERSIONINFOEXW lpVersionInformation, DWORD dwTypeMask,
                        DWORDLONG dwlConditionMask);
ULONGLONG VerSetConditionMask(ULONGLONG ConditionMask, ULONG TypeMask, UCHAR Condition);
BOOL GetComputerNameExW(COMPUTER_NAME_FORMAT NameType, LPWSTR lpBuffer, LPDWORD nSize);
BOOL GetComputerNameExA(COMPUTER_NAME_FORMAT NameType, LPSTR lpBuffer, LPDWORD nSize);
LPVOID HeapAlloc(HANDLE hHeap, DWORD dwFlags, SIZE_T dwBytes);
SIZE_T HeapCompact(HANDLE hHeap, DWORD dwFlags);
HANDLE HeapCreate(DWORD flOptions, SIZE_T dwInitialSize, SIZE_T dwMaximumSize);
BOOL HeapDestroy(HANDLE hHeap);
BOOL HeapFree(HANDLE hHeap, DWORD dwFlags, LPVOID lpMem);
LPVOID HeapReAlloc(HANDLE hHeap, DWORD dwFlags, LPVOID lpMem, SIZE_T dwBytes);
SIZE_T HeapSize(HANDLE hHeap, DWORD dwFlags, LPCVOID lpMem);
BOOL HeapValidate(HANDLE hHeap, DWORD dwFlags, LPCVOID lpMem);
HMODULE LoadLibraryW(LPCWSTR lpLibFileName);
HLOCAL LocalFree(HLOCAL hMem);
BOOL LockFile(HANDLE hFile, DWORD dwFileOffsetLow, DWORD dwFileOffsetHigh,
              DWORD nNumberOfBytesToLockLow, DWORD nNumberOfBytesToLockHigh);
BOOL LockFileEx(HANDLE hFile, DWORD dwFlags, DWORD dwReserved,
                DWORD nNumberOfBytesToLockLow, DWORD nNumberOfBytesToLockHigh,
                LPOVERLAPPED lpOverlapped);
LPVOID MapViewOfFile(HANDLE hFileMappingObject, DWORD dwDesiredAccess,
                     DWORD dwFileOffsetHigh, DWORD dwFileOffsetLow,
                     SIZE_T dwNumberOfBytesToMap);
int MultiByteToWideChar(UINT CodePage, DWORD dwFlags, LPCCH lpMultiByteStr,
                        int cbMultiByte, LPWSTR lpWideCharStr, int cchWideChar);
VOID OutputDebugStringA(LPCSTR lpOutputString);
VOID OutputDebugStringW(LPCWSTR lpOutputString);
BOOL QueryPerformanceCounter(LARGE_INTEGER *lpPerformanceCount);
BOOL ReadFile(HANDLE hFile, LPVOID lpBuffer, DWORD nNumberOfBytesToRead,
              LPDWORD lpNumberOfBytesRead, LPOVERLAPPED lpOverlapped);
BOOL SetEndOfFile(HANDLE hFile);
DWORD SetFilePointer(HANDLE hFile, LONG lDistanceToMove, PLONG lpDistanceToMoveHigh,
                     DWORD dwMoveMethod);
BOOL SystemTimeToFileTime(const SYSTEMTIME *lpSystemTime, LPFILETIME lpFileTime);
BOOL UnlockFile(HANDLE hFile, DWORD dwFileOffsetLow, DWORD dwFileOffsetHigh,
                DWORD nNumberOfBytesToUnlockLow, DWORD nNumberOfBytesToUnlockHigh);
BOOL UnlockFileEx(HANDLE hFile, DWORD dwReserved, DWORD nNumberOfBytesToUnlockLow,
                  DWORD nNumberOfBytesToUnlockHigh, LPOVERLAPPED lpOverlapped);
BOOL UnmapViewOfFile(LPCVOID lpBaseAddress);
DWORD WaitForSingleObjectEx(HANDLE hHandle, DWORD dwMilliseconds, BOOL bAlertable);
int WideCharToMultiByte(UINT CodePage, DWORD dwFlags, LPCWCH lpWideCharStr,
                        int cchWideChar, LPSTR lpMultiByteStr, int cbMultiByte,
                        LPCCH lpDefaultChar, LPBOOL lpUsedDefaultChar);
BOOL WriteFile(HANDLE hFile, LPCVOID lpBuffer, DWORD nNumberOfBytesToWrite,
               LPDWORD lpNumberOfBytesWritten, LPOVERLAPPED lpOverlapped);
HANDLE FindFirstFileA(LPCSTR lpFileName, LPWIN32_FIND_DATAA lpFindFileData);
HANDLE FindFirstFileW(LPCWSTR lpFileName, LPWIN32_FIND_DATAW lpFindFileData);
BOOL FindNextFileA(HANDLE hFindFile, LPWIN32_FIND_DATAA lpFindFileData);
BOOL FindNextFileW(HANDLE hFindFile, LPWIN32_FIND_DATAW lpFindFileData);
BOOL FindClose(HANDLE hFindFile);
BOOL SetCurrentDirectoryA(LPCSTR lpPathName);
BOOL SetCurrentDirectoryW(LPCWSTR lpPathName);
DWORD GetCurrentDirectoryA(DWORD nBufferLength, LPSTR lpBuffer);
DWORD GetCurrentDirectoryW(DWORD nBufferLength, LPWSTR lpBuffer);
BOOL CreateDirectoryA(LPCSTR lpPathName, LPSECURITY_ATTRIBUTES lpSecurityAttributes);
BOOL CreateDirectoryW(LPCWSTR lpPathName, LPSECURITY_ATTRIBUTES lpSecurityAttributes);
BOOL RemoveDirectoryA(LPCSTR lpPathName);
BOOL RemoveDirectoryW(LPCWSTR lpPathName);
BOOL SetFileAttributesA(LPCSTR lpFileName, DWORD dwFileAttributes);
BOOL SetFileAttributesW(LPCWSTR lpFileName, DWORD dwFileAttributes);
DWORD GetEnvironmentVariableA(LPCSTR lpName, LPSTR lpBuffer, DWORD nSize);
DWORD GetEnvironmentVariableW(LPCWSTR lpName, LPWSTR lpBuffer, DWORD nSize);
BOOL SetFileTime(HANDLE hFile, const FILETIME *lpCreationTime,
                 const FILETIME *lpLastAccessTime, const FILETIME *lpLastWriteTime);
BOOL GetFileTime(HANDLE hFile, LPFILETIME lpCreationTime, LPFILETIME lpLastAccessTime,
                 LPFILETIME lpLastWriteTime);
UINT GetTempFileNameA(LPCSTR lpPathName, LPCSTR lpPrefixString, UINT uUnique,
                      LPSTR lpTempFileName);
UINT GetTempFileNameW(LPCWSTR lpPathName, LPCWSTR lpPrefixString, UINT uUnique,
                      LPWSTR lpTempFileName);
HANDLE GetCurrentProcess(VOID);
BOOL FlushInstructionCache(HANDLE hProcess, LPCVOID lpBaseAddress, SIZE_T dwSize);
BOOL DuplicateHandle(HANDLE hSourceProcessHandle, HANDLE hSourceHandle,
                     HANDLE hTargetProcessHandle, LPHANDLE lpTargetHandle,
                     DWORD dwDesiredAccess, BOOL bInheritHandle, DWORD dwOptions);
BOOL SetFilePointerEx(HANDLE hFile, LARGE_INTEGER liDistanceToMove,
                      PLARGE_INTEGER lpNewFilePointer, DWORD dwMoveMethod);
BOOL GetFileSizeEx(HANDLE hFile, PLARGE_INTEGER lpFileSize);
HANDLE CreateMutexA(LPSECURITY_ATTRIBUTES lpMutexAttributes, BOOL bInitialOwner,
                    LPCSTR lpName);
HANDLE CreateEventW(LPSECURITY_ATTRIBUTES lpEventAttributes, BOOL bManualReset,
                    BOOL bInitialState, LPCWSTR lpName);
BOOL ReleaseMutex(HANDLE hMutex);
BOOL SetEvent(HANDLE hEvent);
BOOL ResetEvent(HANDLE hEvent);

// I/O completion ports and thread-pool waits (synchapi.h / ioapiset.h).
// RegisterWaitForSingleObject queues a callback of this shape when the
// object signals; the BOOLEAN reports whether the wait timed out.
typedef void (CALLBACK *WAITORTIMERCALLBACK)(PVOID lpParameter,
                                             BOOLEAN TimerOrWaitFired);

// dwFlags for RegisterWaitForSingleObject (winnt.h).
#define WT_EXECUTEDEFAULT       0x00000000
#define WT_EXECUTEINIOTHREAD    0x00000001
#define WT_EXECUTEINWAITTHREAD  0x00000004
#define WT_EXECUTEONLYONCE      0x00000008
#define WT_EXECUTELONGFUNCTION  0x00000010
#define WT_EXECUTEINTIMERTHREAD 0x00000020
#define WT_EXECUTEINPERSISTENTTHREAD 0x00000080

// True once the kernel has finished the overlapped request (winbase.h):
// the Internal status word is no longer STATUS_PENDING.
#define HasOverlappedIoCompleted(lpOverlapped) \
    (((DWORD)(lpOverlapped)->Internal) != STATUS_PENDING)

HANDLE CreateIoCompletionPort(HANDLE FileHandle, HANDLE ExistingCompletionPort,
                              ULONG_PTR CompletionKey, DWORD NumberOfConcurrentThreads);
BOOL GetQueuedCompletionStatus(HANDLE CompletionPort,
                               LPDWORD lpNumberOfBytesTransferred,
                               PULONG_PTR lpCompletionKey, LPOVERLAPPED *lpOverlapped,
                               DWORD dwMilliseconds);
BOOL PostQueuedCompletionStatus(HANDLE CompletionPort, DWORD dwNumberOfBytesTransferred,
                                ULONG_PTR dwCompletionKey, LPOVERLAPPED lpOverlapped);
BOOL RegisterWaitForSingleObject(PHANDLE phNewWaitObject, HANDLE hObject,
                                 WAITORTIMERCALLBACK Callback, PVOID Context,
                                 ULONG dwMilliseconds, ULONG dwFlags);
BOOL UnregisterWait(HANDLE WaitHandle);
BOOL UnregisterWaitEx(HANDLE WaitHandle, HANDLE CompletionEvent);

HANDLE OpenMutexA(DWORD dwDesiredAccess, BOOL bInheritHandle, LPCSTR lpName);
HANDLE OpenMutexW(DWORD dwDesiredAccess, BOOL bInheritHandle, LPCWSTR lpName);
HANDLE OpenEventA(DWORD dwDesiredAccess, BOOL bInheritHandle, LPCSTR lpName);
HANDLE OpenEventW(DWORD dwDesiredAccess, BOOL bInheritHandle, LPCWSTR lpName);
VOID RaiseException(DWORD dwExceptionCode, DWORD dwExceptionFlags,
                    DWORD nNumberOfArguments, const ULONG_PTR *lpArguments);
BOOL IsDebuggerPresent(VOID);
VOID DebugBreak(VOID);
LPTOP_LEVEL_EXCEPTION_FILTER SetUnhandledExceptionFilter(LPTOP_LEVEL_EXCEPTION_FILTER lpTopLevelExceptionFilter);
PVOID AddVectoredExceptionHandler(ULONG First, PVECTORED_EXCEPTION_HANDLER Handler);
ULONG RemoveVectoredExceptionHandler(PVOID Handle);
BOOL TerminateProcess(HANDLE hProcess, UINT uExitCode);
UINT GetSystemDirectoryA(LPSTR lpBuffer, UINT uSize);
UINT GetSystemDirectoryW(LPWSTR lpBuffer, UINT uSize);
UINT GetWindowsDirectoryA(LPSTR lpBuffer, UINT uSize);
UINT GetWindowsDirectoryW(LPWSTR lpBuffer, UINT uSize);
DWORD ExpandEnvironmentStringsA(LPCSTR lpSrc, LPSTR lpDst, DWORD nSize);
DWORD ExpandEnvironmentStringsW(LPCWSTR lpSrc, LPWSTR lpDst, DWORD nSize);
DWORD SearchPathA(LPCSTR lpPath, LPCSTR lpFileName, LPCSTR lpExtension,
                  DWORD nBufferLength, LPSTR lpBuffer, LPSTR *lpFilePart);
DWORD GetModuleFileNameA(HMODULE hModule, LPSTR lpFilename, DWORD nSize);
LPSTR GetCommandLineA(VOID);
LPWSTR GetCommandLineW(VOID);
DWORD SearchPathW(LPCWSTR lpPath, LPCWSTR lpFileName, LPCWSTR lpExtension,
                  DWORD nBufferLength, LPWSTR lpBuffer, LPWSTR *lpFilePart);
BOOL CreateProcessA(LPCSTR lpApplicationName, LPSTR lpCommandLine,
                    LPSECURITY_ATTRIBUTES lpProcessAttributes,
                    LPSECURITY_ATTRIBUTES lpThreadAttributes, BOOL bInheritHandles,
                    DWORD dwCreationFlags, LPVOID lpEnvironment,
                    LPCSTR lpCurrentDirectory, LPSTARTUPINFOA lpStartupInfo,
                    LPPROCESS_INFORMATION lpProcessInformation);
BOOL CreateProcessW(LPCWSTR lpApplicationName, LPWSTR lpCommandLine,
                    LPSECURITY_ATTRIBUTES lpProcessAttributes,
                    LPSECURITY_ATTRIBUTES lpThreadAttributes, BOOL bInheritHandles,
                    DWORD dwCreationFlags, LPVOID lpEnvironment,
                    LPCWSTR lpCurrentDirectory, LPSTARTUPINFOW lpStartupInfo,
                    LPPROCESS_INFORMATION lpProcessInformation);
HANDLE GetStdHandle(DWORD nStdHandle);
BOOL SetStdHandle(DWORD nStdHandle, HANDLE hHandle);
BOOL GetConsoleMode(HANDLE hConsoleHandle, LPDWORD lpMode);
BOOL SetConsoleMode(HANDLE hConsoleHandle, DWORD dwMode);
UINT GetConsoleOutputCP(VOID);
BOOL SetConsoleOutputCP(UINT wCodePageID);
UINT GetConsoleCP(VOID);
BOOL SetConsoleCP(UINT wCodePageID);
BOOL WriteConsoleW(HANDLE hConsoleOutput, const VOID *lpBuffer,
                   DWORD nNumberOfCharsToWrite, LPDWORD lpNumberOfCharsWritten,
                   LPVOID lpReserved);
BOOL WriteConsoleA(HANDLE hConsoleOutput, const VOID *lpBuffer,
                   DWORD nNumberOfCharsToWrite, LPDWORD lpNumberOfCharsWritten,
                   LPVOID lpReserved);
BOOL ReadConsoleW(HANDLE hConsoleInput, LPVOID lpBuffer, DWORD nNumberOfCharsToRead,
                  LPDWORD lpNumberOfCharsRead,
                  PCONSOLE_READCONSOLE_CONTROL pInputControl);
BOOL ReadConsoleA(HANDLE hConsoleInput, LPVOID lpBuffer, DWORD nNumberOfCharsToRead,
                  LPDWORD lpNumberOfCharsRead,
                  PCONSOLE_READCONSOLE_CONTROL pInputControl);
BOOL FlushConsoleInputBuffer(HANDLE hConsoleInput);
BOOL GetConsoleScreenBufferInfo(HANDLE hConsoleOutput,
                                PCONSOLE_SCREEN_BUFFER_INFO lpConsoleScreenBufferInfo);
BOOL SetConsoleScreenBufferSize(HANDLE hConsoleOutput, COORD dwSize);
BOOL SetConsoleCursorPosition(HANDLE hConsoleOutput, COORD dwCursorPosition);
BOOL SetConsoleTextAttribute(HANDLE hConsoleOutput, WORD wAttributes);
BOOL FillConsoleOutputCharacterA(HANDLE hConsoleOutput, CHAR cCharacter, DWORD nLength,
                                 COORD dwWriteCoord, LPDWORD lpNumberOfCharsWritten);
BOOL FillConsoleOutputCharacterW(HANDLE hConsoleOutput, WCHAR cCharacter, DWORD nLength,
                                 COORD dwWriteCoord, LPDWORD lpNumberOfCharsWritten);
BOOL FillConsoleOutputAttribute(HANDLE hConsoleOutput, WORD wAttribute, DWORD nLength,
                                COORD dwWriteCoord, LPDWORD lpNumberOfAttrsWritten);
BOOL ScrollConsoleScreenBufferA(HANDLE hConsoleOutput,
                                const SMALL_RECT *lpScrollRectangle,
                                const SMALL_RECT *lpClipRectangle,
                                COORD dwDestinationOrigin, const CHAR_INFO *lpFill);
BOOL ScrollConsoleScreenBufferW(HANDLE hConsoleOutput,
                                const SMALL_RECT *lpScrollRectangle,
                                const SMALL_RECT *lpClipRectangle,
                                COORD dwDestinationOrigin, const CHAR_INFO *lpFill);
BOOL SetConsoleTitleA(LPCSTR lpConsoleTitle);
BOOL SetConsoleTitleW(LPCWSTR lpConsoleTitle);
DWORD GetConsoleTitleA(LPSTR lpConsoleTitle, DWORD nSize);
DWORD GetConsoleTitleW(LPWSTR lpConsoleTitle, DWORD nSize);
BOOL PeekConsoleInputA(HANDLE hConsoleInput, PINPUT_RECORD lpBuffer, DWORD nLength,
                       LPDWORD lpNumberOfEventsRead);
BOOL PeekConsoleInputW(HANDLE hConsoleInput, PINPUT_RECORD lpBuffer, DWORD nLength,
                       LPDWORD lpNumberOfEventsRead);
BOOL ReadConsoleInputA(HANDLE hConsoleInput, PINPUT_RECORD lpBuffer, DWORD nLength,
                       LPDWORD lpNumberOfEventsRead);
BOOL ReadConsoleInputW(HANDLE hConsoleInput, PINPUT_RECORD lpBuffer, DWORD nLength,
                       LPDWORD lpNumberOfEventsRead);
BOOL WriteConsoleInputA(HANDLE hConsoleInput, const INPUT_RECORD *lpBuffer,
                        DWORD nLength, LPDWORD lpNumberOfEventsWritten);
BOOL WriteConsoleInputW(HANDLE hConsoleInput, const INPUT_RECORD *lpBuffer,
                        DWORD nLength, LPDWORD lpNumberOfEventsWritten);
BOOL SetConsoleCtrlHandler(PHANDLER_ROUTINE HandlerRoutine, BOOL Add);
BOOL GenerateConsoleCtrlEvent(DWORD dwCtrlEvent, DWORD dwProcessGroupId);
BOOL AllocConsole(VOID);
BOOL FreeConsole(VOID);
BOOL AttachConsole(DWORD dwProcessId);
DWORD GetConsoleProcessList(LPDWORD lpdwProcessList, DWORD dwProcessCount);
HWND GetConsoleWindow(VOID);
VOID GetSystemTimePreciseAsFileTime(LPFILETIME lpSystemTimeAsFileTime);
BOOL QueryPerformanceFrequency(LARGE_INTEGER *lpFrequency);
BOOL GetSystemTimeAdjustment(PDWORD lpTimeAdjustment, PDWORD lpTimeIncrement,
                             PBOOL lpTimeAdjustmentDisabled);
BOOL SetSystemTime(const SYSTEMTIME *lpSystemTime);
ULONGLONG GetTickCount64(VOID);
BOOL SwitchToThread(VOID);
DWORD SleepEx(DWORD dwMilliseconds, BOOL bAlertable);
DWORD GetTimeZoneInformation(LPTIME_ZONE_INFORMATION lpTimeZoneInformation);
BOOL SystemTimeToTzSpecificLocalTime(const TIME_ZONE_INFORMATION *lpTimeZoneInformation,
                                     const SYSTEMTIME *lpUniversalTime,
                                     LPSYSTEMTIME lpLocalTime);
BOOL TzSpecificLocalTimeToSystemTime(const TIME_ZONE_INFORMATION *lpTimeZoneInformation,
                                     const SYSTEMTIME *lpLocalTime,
                                     LPSYSTEMTIME lpUniversalTime);
VOID GetLocalTime(LPSYSTEMTIME lpSystemTime);
VOID SetLastError(DWORD dwErrCode);
RPC_STATUS UuidCreate(UUID *Uuid);
RPC_STATUS UuidCreateSequential(UUID *Uuid);

// Process / named-pipe / synchronization surface (processthreadsapi.h,
// namedpipeapi.h, memoryapi.h, fileapi.h, winbase.h). Struct-by-pointer
// parameters use the typedefs declared earlier; the kernel reads/writes
// the bytes at the native field offsets.
HANDLE CreateNamedPipeW(LPCWSTR lpName, DWORD dwOpenMode, DWORD dwPipeMode,
                        DWORD nMaxInstances, DWORD nOutBufferSize, DWORD nInBufferSize,
                        DWORD nDefaultTimeOut,
                        LPSECURITY_ATTRIBUTES lpSecurityAttributes);
BOOL WaitNamedPipeW(LPCWSTR lpNamedPipeName, DWORD nTimeOut);
BOOL PeekNamedPipe(HANDLE hNamedPipe, LPVOID lpBuffer, DWORD nBufferSize,
                   LPDWORD lpBytesRead, LPDWORD lpTotalBytesAvail,
                   LPDWORD lpBytesLeftThisMessage);
BOOL GetExitCodeProcess(HANDLE hProcess, LPDWORD lpExitCode);
DWORD ResumeThread(HANDLE hThread);
BOOL TerminateThread(HANDLE hThread, DWORD dwExitCode);
DWORD GetVersion(VOID);
DWORD GetLongPathNameW(LPCWSTR lpszShortPath, LPWSTR lpszLongPath, DWORD cchBuffer);
DWORD GetLongPathNameA(LPCSTR lpszShortPath, LPSTR lpszLongPath, DWORD cchBuffer);
DWORD GetShortPathNameW(LPCWSTR lpszLongPath, LPWSTR lpszShortPath, DWORD cchBuffer);
HANDLE OpenFileMappingW(DWORD dwDesiredAccess, BOOL bInheritHandle, LPCWSTR lpName);
SIZE_T VirtualQuery(LPCVOID lpAddress, PMEMORY_BASIC_INFORMATION lpBuffer,
                    SIZE_T dwLength);
HRESULT CopyFile2(PCWSTR pwszExistingFileName, PCWSTR pwszNewFileName,
                  COPYFILE2_EXTENDED_PARAMETERS *pExtendedParameters);
BOOL NeedCurrentDirectoryForExePathW(LPCWSTR ExeName);
BOOL NeedCurrentDirectoryForExePathA(LPCSTR ExeName);
int LCMapStringEx(LPCWSTR lpLocaleName, DWORD dwMapFlags, LPCWSTR lpSrcStr, int cchSrc,
                  LPWSTR lpDestStr, int cchDest, LPNLSVERSIONINFO lpVersionInformation,
                  LPVOID lpReserved, LPARAM sortHandle);
BOOL InitializeProcThreadAttributeList(LPPROC_THREAD_ATTRIBUTE_LIST lpAttributeList,
                                       DWORD dwAttributeCount, DWORD dwFlags,
                                       PSIZE_T lpSize);
BOOL UpdateProcThreadAttribute(LPPROC_THREAD_ATTRIBUTE_LIST lpAttributeList,
                               DWORD dwFlags, DWORD_PTR Attribute, PVOID lpValue,
                               SIZE_T cbSize, PVOID lpPreviousValue,
                               PSIZE_T lpReturnSize);
VOID DeleteProcThreadAttributeList(LPPROC_THREAD_ATTRIBUTE_LIST lpAttributeList);

// Token-privilege surface (processthreadsapi.h / securitybaseapi.h).
BOOL OpenProcessToken(HANDLE ProcessHandle, DWORD DesiredAccess, PHANDLE TokenHandle);
BOOL LookupPrivilegeValueA(LPCSTR lpSystemName, LPCSTR lpName, PLUID lpLuid);
BOOL LookupPrivilegeValueW(LPCWSTR lpSystemName, LPCWSTR lpName, PLUID lpLuid);
BOOL AdjustTokenPrivileges(HANDLE TokenHandle, BOOL DisableAllPrivileges,
                           PTOKEN_PRIVILEGES NewState, DWORD BufferLength,
                           PTOKEN_PRIVILEGES PreviousState, PDWORD ReturnLength);

// ---------------------------------------------------------------------------
// PE image format (winnt.h). The DOS header is 2-byte packed and the rest
// 4-byte packed, the 64-bit thunk 8, as the SDK packs them.
// ---------------------------------------------------------------------------

#define IMAGE_DOS_SIGNATURE                 0x5A4D
#define IMAGE_OS2_SIGNATURE                 0x454E
#define IMAGE_OS2_SIGNATURE_LE              0x454C
#define IMAGE_VXD_SIGNATURE                 0x454C
#define IMAGE_NT_SIGNATURE                  0x00004550

#pragma pack(push, 2)
typedef struct _IMAGE_DOS_HEADER {
    WORD  e_magic;
    WORD  e_cblp;
    WORD  e_cp;
    WORD  e_crlc;
    WORD  e_cparhdr;
    WORD  e_minalloc;
    WORD  e_maxalloc;
    WORD  e_ss;
    WORD  e_sp;
    WORD  e_csum;
    WORD  e_ip;
    WORD  e_cs;
    WORD  e_lfarlc;
    WORD  e_ovno;
    WORD  e_res[4];
    WORD  e_oemid;
    WORD  e_oeminfo;
    WORD  e_res2[10];
    LONG  e_lfanew;
} IMAGE_DOS_HEADER, *PIMAGE_DOS_HEADER;
#pragma pack(pop)

#pragma pack(push, 4)
typedef struct _IMAGE_FILE_HEADER {
    WORD  Machine;
    WORD  NumberOfSections;
    DWORD TimeDateStamp;
    DWORD PointerToSymbolTable;
    DWORD NumberOfSymbols;
    WORD  SizeOfOptionalHeader;
    WORD  Characteristics;
} IMAGE_FILE_HEADER, *PIMAGE_FILE_HEADER;

#define IMAGE_SIZEOF_FILE_HEADER             20

#define IMAGE_FILE_RELOCS_STRIPPED           0x0001
#define IMAGE_FILE_EXECUTABLE_IMAGE          0x0002
#define IMAGE_FILE_LINE_NUMS_STRIPPED        0x0004
#define IMAGE_FILE_LOCAL_SYMS_STRIPPED       0x0008
#define IMAGE_FILE_AGGRESIVE_WS_TRIM         0x0010
#define IMAGE_FILE_LARGE_ADDRESS_AWARE       0x0020
#define IMAGE_FILE_BYTES_REVERSED_LO         0x0080
#define IMAGE_FILE_32BIT_MACHINE             0x0100
#define IMAGE_FILE_DEBUG_STRIPPED            0x0200
#define IMAGE_FILE_REMOVABLE_RUN_FROM_SWAP   0x0400
#define IMAGE_FILE_NET_RUN_FROM_SWAP         0x0800
#define IMAGE_FILE_SYSTEM                    0x1000
#define IMAGE_FILE_DLL                       0x2000
#define IMAGE_FILE_UP_SYSTEM_ONLY            0x4000
#define IMAGE_FILE_BYTES_REVERSED_HI         0x8000

#define IMAGE_FILE_MACHINE_UNKNOWN           0
#define IMAGE_FILE_MACHINE_TARGET_HOST       0x0001
#define IMAGE_FILE_MACHINE_I386              0x014c
#define IMAGE_FILE_MACHINE_R3000             0x0162
#define IMAGE_FILE_MACHINE_R4000             0x0166
#define IMAGE_FILE_MACHINE_R10000            0x0168
#define IMAGE_FILE_MACHINE_WCEMIPSV2         0x0169
#define IMAGE_FILE_MACHINE_ALPHA             0x0184
#define IMAGE_FILE_MACHINE_SH3               0x01a2
#define IMAGE_FILE_MACHINE_SH3DSP            0x01a3
#define IMAGE_FILE_MACHINE_SH3E              0x01a4
#define IMAGE_FILE_MACHINE_SH4               0x01a6
#define IMAGE_FILE_MACHINE_SH5               0x01a8
#define IMAGE_FILE_MACHINE_ARM               0x01c0
#define IMAGE_FILE_MACHINE_THUMB             0x01c2
#define IMAGE_FILE_MACHINE_ARMNT             0x01c4
#define IMAGE_FILE_MACHINE_AM33              0x01d3
#define IMAGE_FILE_MACHINE_POWERPC           0x01F0
#define IMAGE_FILE_MACHINE_POWERPCFP         0x01f1
#define IMAGE_FILE_MACHINE_IA64              0x0200
#define IMAGE_FILE_MACHINE_MIPS16            0x0266
#define IMAGE_FILE_MACHINE_ALPHA64           0x0284
#define IMAGE_FILE_MACHINE_MIPSFPU           0x0366
#define IMAGE_FILE_MACHINE_MIPSFPU16         0x0466
#define IMAGE_FILE_MACHINE_AXP64             IMAGE_FILE_MACHINE_ALPHA64
#define IMAGE_FILE_MACHINE_TRICORE           0x0520
#define IMAGE_FILE_MACHINE_CEF               0x0CEF
#define IMAGE_FILE_MACHINE_EBC               0x0EBC
#define IMAGE_FILE_MACHINE_AMD64             0x8664
#define IMAGE_FILE_MACHINE_M32R              0x9041
#define IMAGE_FILE_MACHINE_ARM64             0xAA64
#define IMAGE_FILE_MACHINE_CEE               0xC0EE

typedef struct _IMAGE_DATA_DIRECTORY {
    DWORD VirtualAddress;
    DWORD Size;
} IMAGE_DATA_DIRECTORY, *PIMAGE_DATA_DIRECTORY;

#define IMAGE_NUMBEROF_DIRECTORY_ENTRIES    16

typedef struct _IMAGE_OPTIONAL_HEADER {
    WORD  Magic;
    BYTE  MajorLinkerVersion;
    BYTE  MinorLinkerVersion;
    DWORD SizeOfCode;
    DWORD SizeOfInitializedData;
    DWORD SizeOfUninitializedData;
    DWORD AddressOfEntryPoint;
    DWORD BaseOfCode;
    DWORD BaseOfData;
    DWORD ImageBase;
    DWORD SectionAlignment;
    DWORD FileAlignment;
    WORD  MajorOperatingSystemVersion;
    WORD  MinorOperatingSystemVersion;
    WORD  MajorImageVersion;
    WORD  MinorImageVersion;
    WORD  MajorSubsystemVersion;
    WORD  MinorSubsystemVersion;
    DWORD Win32VersionValue;
    DWORD SizeOfImage;
    DWORD SizeOfHeaders;
    DWORD CheckSum;
    WORD  Subsystem;
    WORD  DllCharacteristics;
    DWORD SizeOfStackReserve;
    DWORD SizeOfStackCommit;
    DWORD SizeOfHeapReserve;
    DWORD SizeOfHeapCommit;
    DWORD LoaderFlags;
    DWORD NumberOfRvaAndSizes;
    IMAGE_DATA_DIRECTORY DataDirectory[IMAGE_NUMBEROF_DIRECTORY_ENTRIES];
} IMAGE_OPTIONAL_HEADER32, *PIMAGE_OPTIONAL_HEADER32;

typedef struct _IMAGE_OPTIONAL_HEADER64 {
    WORD      Magic;
    BYTE      MajorLinkerVersion;
    BYTE      MinorLinkerVersion;
    DWORD     SizeOfCode;
    DWORD     SizeOfInitializedData;
    DWORD     SizeOfUninitializedData;
    DWORD     AddressOfEntryPoint;
    DWORD     BaseOfCode;
    ULONGLONG ImageBase;
    DWORD     SectionAlignment;
    DWORD     FileAlignment;
    WORD      MajorOperatingSystemVersion;
    WORD      MinorOperatingSystemVersion;
    WORD      MajorImageVersion;
    WORD      MinorImageVersion;
    WORD      MajorSubsystemVersion;
    WORD      MinorSubsystemVersion;
    DWORD     Win32VersionValue;
    DWORD     SizeOfImage;
    DWORD     SizeOfHeaders;
    DWORD     CheckSum;
    WORD      Subsystem;
    WORD      DllCharacteristics;
    ULONGLONG SizeOfStackReserve;
    ULONGLONG SizeOfStackCommit;
    ULONGLONG SizeOfHeapReserve;
    ULONGLONG SizeOfHeapCommit;
    DWORD     LoaderFlags;
    DWORD     NumberOfRvaAndSizes;
    IMAGE_DATA_DIRECTORY DataDirectory[IMAGE_NUMBEROF_DIRECTORY_ENTRIES];
} IMAGE_OPTIONAL_HEADER64, *PIMAGE_OPTIONAL_HEADER64;

#define IMAGE_NT_OPTIONAL_HDR32_MAGIC      0x10b
#define IMAGE_NT_OPTIONAL_HDR64_MAGIC      0x20b
#define IMAGE_ROM_OPTIONAL_HDR_MAGIC       0x107

typedef IMAGE_OPTIONAL_HEADER64  IMAGE_OPTIONAL_HEADER;
typedef PIMAGE_OPTIONAL_HEADER64 PIMAGE_OPTIONAL_HEADER;
#define IMAGE_NT_OPTIONAL_HDR_MAGIC        IMAGE_NT_OPTIONAL_HDR64_MAGIC

typedef struct _IMAGE_NT_HEADERS64 {
    DWORD Signature;
    IMAGE_FILE_HEADER FileHeader;
    IMAGE_OPTIONAL_HEADER64 OptionalHeader;
} IMAGE_NT_HEADERS64, *PIMAGE_NT_HEADERS64;

typedef struct _IMAGE_NT_HEADERS {
    DWORD Signature;
    IMAGE_FILE_HEADER FileHeader;
    IMAGE_OPTIONAL_HEADER32 OptionalHeader;
} IMAGE_NT_HEADERS32, *PIMAGE_NT_HEADERS32;

typedef IMAGE_NT_HEADERS64  IMAGE_NT_HEADERS;
typedef PIMAGE_NT_HEADERS64 PIMAGE_NT_HEADERS;

#define IMAGE_FIRST_SECTION(ntheader) ((PIMAGE_SECTION_HEADER)        \
    ((ULONG_PTR)(ntheader) +                                          \
     FIELD_OFFSET(IMAGE_NT_HEADERS, OptionalHeader) +                 \
     ((ntheader))->FileHeader.SizeOfOptionalHeader))

#define IMAGE_SUBSYSTEM_UNKNOWN              0
#define IMAGE_SUBSYSTEM_NATIVE               1
#define IMAGE_SUBSYSTEM_WINDOWS_GUI          2
#define IMAGE_SUBSYSTEM_WINDOWS_CUI          3
#define IMAGE_SUBSYSTEM_OS2_CUI              5
#define IMAGE_SUBSYSTEM_POSIX_CUI            7
#define IMAGE_SUBSYSTEM_NATIVE_WINDOWS       8
#define IMAGE_SUBSYSTEM_WINDOWS_CE_GUI       9
#define IMAGE_SUBSYSTEM_EFI_APPLICATION      10
#define IMAGE_SUBSYSTEM_EFI_BOOT_SERVICE_DRIVER 11
#define IMAGE_SUBSYSTEM_EFI_RUNTIME_DRIVER   12
#define IMAGE_SUBSYSTEM_EFI_ROM              13
#define IMAGE_SUBSYSTEM_XBOX                 14
#define IMAGE_SUBSYSTEM_WINDOWS_BOOT_APPLICATION 16
#define IMAGE_SUBSYSTEM_XBOX_CODE_CATALOG    17

#define IMAGE_DLLCHARACTERISTICS_HIGH_ENTROPY_VA    0x0020
#define IMAGE_DLLCHARACTERISTICS_DYNAMIC_BASE       0x0040
#define IMAGE_DLLCHARACTERISTICS_FORCE_INTEGRITY    0x0080
#define IMAGE_DLLCHARACTERISTICS_NX_COMPAT          0x0100
#define IMAGE_DLLCHARACTERISTICS_NO_ISOLATION       0x0200
#define IMAGE_DLLCHARACTERISTICS_NO_SEH             0x0400
#define IMAGE_DLLCHARACTERISTICS_NO_BIND            0x0800
#define IMAGE_DLLCHARACTERISTICS_APPCONTAINER       0x1000
#define IMAGE_DLLCHARACTERISTICS_WDM_DRIVER         0x2000
#define IMAGE_DLLCHARACTERISTICS_GUARD_CF           0x4000
#define IMAGE_DLLCHARACTERISTICS_TERMINAL_SERVER_AWARE 0x8000

#define IMAGE_DIRECTORY_ENTRY_EXPORT          0
#define IMAGE_DIRECTORY_ENTRY_IMPORT          1
#define IMAGE_DIRECTORY_ENTRY_RESOURCE        2
#define IMAGE_DIRECTORY_ENTRY_EXCEPTION       3
#define IMAGE_DIRECTORY_ENTRY_SECURITY        4
#define IMAGE_DIRECTORY_ENTRY_BASERELOC       5
#define IMAGE_DIRECTORY_ENTRY_DEBUG           6
#define IMAGE_DIRECTORY_ENTRY_ARCHITECTURE    7
#define IMAGE_DIRECTORY_ENTRY_GLOBALPTR       8
#define IMAGE_DIRECTORY_ENTRY_TLS             9
#define IMAGE_DIRECTORY_ENTRY_LOAD_CONFIG    10
#define IMAGE_DIRECTORY_ENTRY_BOUND_IMPORT   11
#define IMAGE_DIRECTORY_ENTRY_IAT            12
#define IMAGE_DIRECTORY_ENTRY_DELAY_IMPORT   13
#define IMAGE_DIRECTORY_ENTRY_COM_DESCRIPTOR 14

#define IMAGE_SIZEOF_SHORT_NAME              8

typedef struct _IMAGE_SECTION_HEADER {
    BYTE  Name[IMAGE_SIZEOF_SHORT_NAME];
    union {
        DWORD PhysicalAddress;
        DWORD VirtualSize;
    } Misc;
    DWORD VirtualAddress;
    DWORD SizeOfRawData;
    DWORD PointerToRawData;
    DWORD PointerToRelocations;
    DWORD PointerToLinenumbers;
    WORD  NumberOfRelocations;
    WORD  NumberOfLinenumbers;
    DWORD Characteristics;
} IMAGE_SECTION_HEADER, *PIMAGE_SECTION_HEADER;

#define IMAGE_SIZEOF_SECTION_HEADER          40

#define IMAGE_SCN_TYPE_NO_PAD                0x00000008
#define IMAGE_SCN_CNT_CODE                   0x00000020
#define IMAGE_SCN_CNT_INITIALIZED_DATA       0x00000040
#define IMAGE_SCN_CNT_UNINITIALIZED_DATA     0x00000080
#define IMAGE_SCN_LNK_OTHER                  0x00000100
#define IMAGE_SCN_LNK_INFO                   0x00000200
#define IMAGE_SCN_LNK_REMOVE                 0x00000800
#define IMAGE_SCN_LNK_COMDAT                 0x00001000
#define IMAGE_SCN_NO_DEFER_SPEC_EXC          0x00004000
#define IMAGE_SCN_GPREL                      0x00008000
#define IMAGE_SCN_MEM_FARDATA                0x00008000
#define IMAGE_SCN_MEM_PURGEABLE              0x00020000
#define IMAGE_SCN_MEM_16BIT                  0x00020000
#define IMAGE_SCN_MEM_LOCKED                 0x00040000
#define IMAGE_SCN_MEM_PRELOAD                0x00080000
#define IMAGE_SCN_ALIGN_1BYTES               0x00100000
#define IMAGE_SCN_ALIGN_2BYTES               0x00200000
#define IMAGE_SCN_ALIGN_4BYTES               0x00300000
#define IMAGE_SCN_ALIGN_8BYTES               0x00400000
#define IMAGE_SCN_ALIGN_16BYTES              0x00500000
#define IMAGE_SCN_ALIGN_32BYTES              0x00600000
#define IMAGE_SCN_ALIGN_64BYTES              0x00700000
#define IMAGE_SCN_ALIGN_128BYTES             0x00800000
#define IMAGE_SCN_ALIGN_256BYTES             0x00900000
#define IMAGE_SCN_ALIGN_512BYTES             0x00A00000
#define IMAGE_SCN_ALIGN_1024BYTES            0x00B00000
#define IMAGE_SCN_ALIGN_2048BYTES            0x00C00000
#define IMAGE_SCN_ALIGN_4096BYTES            0x00D00000
#define IMAGE_SCN_ALIGN_8192BYTES            0x00E00000
#define IMAGE_SCN_ALIGN_MASK                 0x00F00000
#define IMAGE_SCN_LNK_NRELOC_OVFL            0x01000000
#define IMAGE_SCN_MEM_DISCARDABLE            0x02000000
#define IMAGE_SCN_MEM_NOT_CACHED             0x04000000
#define IMAGE_SCN_MEM_NOT_PAGED              0x08000000
#define IMAGE_SCN_MEM_SHARED                 0x10000000
#define IMAGE_SCN_MEM_EXECUTE                0x20000000
#define IMAGE_SCN_MEM_READ                   0x40000000
#define IMAGE_SCN_MEM_WRITE                  0x80000000
#define IMAGE_SCN_SCALE_INDEX                0x00000001

typedef struct _IMAGE_BASE_RELOCATION {
    DWORD VirtualAddress;
    DWORD SizeOfBlock;
} IMAGE_BASE_RELOCATION, *PIMAGE_BASE_RELOCATION;

#define IMAGE_SIZEOF_BASE_RELOCATION         8

#define IMAGE_REL_BASED_ABSOLUTE             0
#define IMAGE_REL_BASED_HIGH                 1
#define IMAGE_REL_BASED_LOW                  2
#define IMAGE_REL_BASED_HIGHLOW              3
#define IMAGE_REL_BASED_HIGHADJ              4
#define IMAGE_REL_BASED_MACHINE_SPECIFIC_5   5
#define IMAGE_REL_BASED_RESERVED             6
#define IMAGE_REL_BASED_MACHINE_SPECIFIC_7   7
#define IMAGE_REL_BASED_MACHINE_SPECIFIC_8   8
#define IMAGE_REL_BASED_MACHINE_SPECIFIC_9   9
#define IMAGE_REL_BASED_DIR64                10
#define IMAGE_REL_BASED_IA64_IMM64           9
#define IMAGE_REL_BASED_MIPS_JMPADDR         5
#define IMAGE_REL_BASED_MIPS_JMPADDR16       9
#define IMAGE_REL_BASED_ARM_MOV32            5
#define IMAGE_REL_BASED_THUMB_MOV32          7

typedef struct _IMAGE_EXPORT_DIRECTORY {
    DWORD Characteristics;
    DWORD TimeDateStamp;
    WORD  MajorVersion;
    WORD  MinorVersion;
    DWORD Name;
    DWORD Base;
    DWORD NumberOfFunctions;
    DWORD NumberOfNames;
    DWORD AddressOfFunctions;
    DWORD AddressOfNames;
    DWORD AddressOfNameOrdinals;
} IMAGE_EXPORT_DIRECTORY, *PIMAGE_EXPORT_DIRECTORY;

typedef struct _IMAGE_IMPORT_BY_NAME {
    WORD Hint;
    CHAR Name[1];
} IMAGE_IMPORT_BY_NAME, *PIMAGE_IMPORT_BY_NAME;

#pragma pack(push, 8)
typedef struct _IMAGE_THUNK_DATA64 {
    union {
        ULONGLONG ForwarderString;
        ULONGLONG Function;
        ULONGLONG Ordinal;
        ULONGLONG AddressOfData;
    } u1;
} IMAGE_THUNK_DATA64, *PIMAGE_THUNK_DATA64;
#pragma pack(pop)

typedef struct _IMAGE_THUNK_DATA32 {
    union {
        DWORD ForwarderString;
        DWORD Function;
        DWORD Ordinal;
        DWORD AddressOfData;
    } u1;
} IMAGE_THUNK_DATA32, *PIMAGE_THUNK_DATA32;

#define IMAGE_ORDINAL_FLAG64 0x8000000000000000
#define IMAGE_ORDINAL_FLAG32 0x80000000
#define IMAGE_ORDINAL64(Ordinal) ((Ordinal) & 0xffff)
#define IMAGE_ORDINAL32(Ordinal) ((Ordinal) & 0xffff)
#define IMAGE_SNAP_BY_ORDINAL64(Ordinal) (((Ordinal) & IMAGE_ORDINAL_FLAG64) != 0)
#define IMAGE_SNAP_BY_ORDINAL32(Ordinal) (((Ordinal) & IMAGE_ORDINAL_FLAG32) != 0)

typedef VOID (WINAPI *PIMAGE_TLS_CALLBACK)(PVOID DllHandle, DWORD Reason, PVOID Reserved);

// The reason a DLL entry point or a TLS callback is called for.
#define DLL_PROCESS_DETACH   0
#define DLL_PROCESS_ATTACH   1
#define DLL_THREAD_ATTACH    2
#define DLL_THREAD_DETACH    3
#define DLL_PROCESS_VERIFIER 4

typedef struct _IMAGE_TLS_DIRECTORY64 {
    ULONGLONG StartAddressOfRawData;
    ULONGLONG EndAddressOfRawData;
    ULONGLONG AddressOfIndex;
    ULONGLONG AddressOfCallBacks;
    DWORD     SizeOfZeroFill;
    union {
        DWORD Characteristics;
        struct {
            DWORD Reserved0 : 20;
            DWORD Alignment : 4;
            DWORD Reserved1 : 8;
        };
    };
} IMAGE_TLS_DIRECTORY64, *PIMAGE_TLS_DIRECTORY64;

typedef struct _IMAGE_TLS_DIRECTORY32 {
    DWORD StartAddressOfRawData;
    DWORD EndAddressOfRawData;
    DWORD AddressOfIndex;
    DWORD AddressOfCallBacks;
    DWORD SizeOfZeroFill;
    union {
        DWORD Characteristics;
        struct {
            DWORD Reserved0 : 20;
            DWORD Alignment : 4;
            DWORD Reserved1 : 8;
        };
    };
} IMAGE_TLS_DIRECTORY32, *PIMAGE_TLS_DIRECTORY32;

#define IMAGE_ORDINAL_FLAG IMAGE_ORDINAL_FLAG64
#define IMAGE_ORDINAL(Ordinal) IMAGE_ORDINAL64(Ordinal)
typedef IMAGE_THUNK_DATA64  IMAGE_THUNK_DATA;
typedef PIMAGE_THUNK_DATA64 PIMAGE_THUNK_DATA;
#define IMAGE_SNAP_BY_ORDINAL(Ordinal) IMAGE_SNAP_BY_ORDINAL64(Ordinal)
typedef IMAGE_TLS_DIRECTORY64  IMAGE_TLS_DIRECTORY;
typedef PIMAGE_TLS_DIRECTORY64 PIMAGE_TLS_DIRECTORY;

typedef struct _IMAGE_IMPORT_DESCRIPTOR {
    union {
        DWORD Characteristics;
        DWORD OriginalFirstThunk;
    };
    DWORD TimeDateStamp;
    DWORD ForwarderChain;
    DWORD Name;
    DWORD FirstThunk;
} IMAGE_IMPORT_DESCRIPTOR, *PIMAGE_IMPORT_DESCRIPTOR;

typedef struct _IMAGE_RESOURCE_DIRECTORY {
    DWORD Characteristics;
    DWORD TimeDateStamp;
    WORD  MajorVersion;
    WORD  MinorVersion;
    WORD  NumberOfNamedEntries;
    WORD  NumberOfIdEntries;
} IMAGE_RESOURCE_DIRECTORY, *PIMAGE_RESOURCE_DIRECTORY;

#define IMAGE_RESOURCE_NAME_IS_STRING        0x80000000
#define IMAGE_RESOURCE_DATA_IS_DIRECTORY     0x80000000

typedef struct _IMAGE_RESOURCE_DIRECTORY_ENTRY {
    union {
        struct {
            DWORD NameOffset : 31;
            DWORD NameIsString : 1;
        };
        DWORD Name;
        WORD  Id;
    };
    union {
        DWORD OffsetToData;
        struct {
            DWORD OffsetToDirectory : 31;
            DWORD DataIsDirectory : 1;
        };
    };
} IMAGE_RESOURCE_DIRECTORY_ENTRY, *PIMAGE_RESOURCE_DIRECTORY_ENTRY;

typedef struct _IMAGE_RESOURCE_DIRECTORY_STRING {
    WORD Length;
    CHAR NameString[1];
} IMAGE_RESOURCE_DIRECTORY_STRING, *PIMAGE_RESOURCE_DIRECTORY_STRING;

typedef struct _IMAGE_RESOURCE_DIR_STRING_U {
    WORD  Length;
    WCHAR NameString[1];
} IMAGE_RESOURCE_DIR_STRING_U, *PIMAGE_RESOURCE_DIR_STRING_U;

typedef struct _IMAGE_RESOURCE_DATA_ENTRY {
    DWORD OffsetToData;
    DWORD Size;
    DWORD CodePage;
    DWORD Reserved;
} IMAGE_RESOURCE_DATA_ENTRY, *PIMAGE_RESOURCE_DATA_ENTRY;
#pragma pack(pop)

// ---------------------------------------------------------------------------
// Win32 GUI / GDI / WGL surface (user32.dll, gdi32.dll, opengl32.dll,
// shell32.dll). Widths and field order are pinned to the Win64 (LLP64) ABI so
// the structs match what the OS reads/writes on the other side of a call.
// Handles are opaque pointers (8 bytes). Bindings for the entry points below
// live in the consumer's link header; only the declarations are here.
// ---------------------------------------------------------------------------


// Empty error code returned by XInputGetKeystroke / message peeks.
#ifndef ERROR_DEVICE_NOT_CONNECTED
#define ERROR_DEVICE_NOT_CONNECTED 1167
#endif
#ifndef ERROR_EMPTY
#define ERROR_EMPTY 4306
#endif

// Word extraction from message parameters (minwindef.h).
#define LOWORD(l) ((WORD)((DWORD_PTR)(l) & 0xffff))
#define HIWORD(l) ((WORD)(((DWORD_PTR)(l) >> 16) & 0xffff))
#define MAKEINTRESOURCEA(i) ((LPSTR)((ULONG_PTR)((WORD)(i))))
#define MAKEINTRESOURCEW(i) ((LPWSTR)((ULONG_PTR)((WORD)(i))))
#define MAKEINTRESOURCE __MINGW_NAME_AW(MAKEINTRESOURCE)

struct tagPOINT { LONG x; LONG y; };
typedef struct tagPOINT POINT;
typedef struct tagPOINT *LPPOINT;
typedef struct tagPOINT *PPOINT;

struct tagRECT { LONG left; LONG top; LONG right; LONG bottom; };
typedef struct tagRECT RECT;
typedef struct tagRECT *LPRECT;
typedef struct tagRECT *PRECT;
typedef struct tagRECT *NPRECT;
typedef const RECT *LPCRECT;
typedef struct tagPOINT *NPPOINT;

// The other windef.h geometry types.
typedef struct _RECTL {
    LONG left;
    LONG top;
    LONG right;
    LONG bottom;
} RECTL, *PRECTL, *LPRECTL;
typedef const RECTL *LPCRECTL;
typedef struct _POINTL {
    LONG x;
    LONG y;
} POINTL, *PPOINTL;
typedef struct tagSIZE {
    LONG cx;
    LONG cy;
} SIZE, *PSIZE, *LPSIZE;
typedef SIZE SIZEL;
typedef SIZE *PSIZEL, *LPSIZEL;
typedef struct tagPOINTS {
    SHORT x;
    SHORT y;
} POINTS, *PPOINTS, *LPPOINTS;

struct tagMSG {
    HWND   hwnd;
    UINT   message;
    WPARAM wParam;
    LPARAM lParam;
    DWORD  time;
    POINT  pt;
};
typedef struct tagMSG MSG;
typedef struct tagMSG *LPMSG;
typedef struct tagMSG *PMSG;

#ifndef NOGDI
#include <wingdi.h>
#endif

// WndProc and enumeration callback shapes.
typedef LRESULT (*WNDPROC)(HWND, UINT, WPARAM, LPARAM);
typedef BOOL (CALLBACK *MONITORENUMPROC)(HMONITOR, HDC, LPRECT, LPARAM);

struct tagWNDCLASSA {
    UINT    style;
    WNDPROC lpfnWndProc;
    int     cbClsExtra;
    int     cbWndExtra;
    HINSTANCE hInstance;
    HICON   hIcon;
    HCURSOR hCursor;
    HBRUSH  hbrBackground;
    LPCSTR  lpszMenuName;
    LPCSTR  lpszClassName;
};
typedef struct tagWNDCLASSA WNDCLASSA;
typedef struct tagWNDCLASSA *LPWNDCLASSA;

struct tagWNDCLASSW {
    UINT    style;
    WNDPROC lpfnWndProc;
    int     cbClsExtra;
    int     cbWndExtra;
    HINSTANCE hInstance;
    HICON   hIcon;
    HCURSOR hCursor;
    HBRUSH  hbrBackground;
    const WCHAR *lpszMenuName;
    const WCHAR *lpszClassName;
};
typedef struct tagWNDCLASSW WNDCLASSW;
typedef struct tagWNDCLASSW *LPWNDCLASSW;

struct tagMINMAXINFO {
    POINT ptReserved;
    POINT ptMaxSize;
    POINT ptMaxPosition;
    POINT ptMinTrackSize;
    POINT ptMaxTrackSize;
};
typedef struct tagMINMAXINFO MINMAXINFO;
typedef struct tagMINMAXINFO *PMINMAXINFO;

struct tagWINDOWPLACEMENT {
    UINT  length;
    UINT  flags;
    UINT  showCmd;
    POINT ptMinPosition;
    POINT ptMaxPosition;
    RECT  rcNormalPosition;
};
typedef struct tagWINDOWPLACEMENT WINDOWPLACEMENT;
typedef struct tagWINDOWPLACEMENT *PWINDOWPLACEMENT;
typedef struct tagWINDOWPLACEMENT *LPWINDOWPLACEMENT;

struct tagMONITORINFO {
    DWORD cbSize;
    RECT  rcMonitor;
    RECT  rcWork;
    DWORD dwFlags;
};
typedef struct tagMONITORINFO MONITORINFO;
typedef struct tagMONITORINFO *LPMONITORINFO;

#ifndef CCHDEVICENAME
#define CCHDEVICENAME 32
#endif
typedef struct tagMONITORINFOEXW {
    DWORD cbSize;
    RECT  rcMonitor;
    RECT  rcWork;
    DWORD dwFlags;
    WCHAR szDevice[CCHDEVICENAME];
} MONITORINFOEXW, *LPMONITORINFOEXW;
typedef struct tagMONITORINFOEXA {
    DWORD cbSize;
    RECT  rcMonitor;
    RECT  rcWork;
    DWORD dwFlags;
    char  szDevice[CCHDEVICENAME];
} MONITORINFOEXA, *LPMONITORINFOEXA;

// Raw input (winuser.h).
struct tagRAWINPUTHEADER {
    DWORD  dwType;
    DWORD  dwSize;
    HANDLE hDevice;
    WPARAM wParam;
};
typedef struct tagRAWINPUTHEADER RAWINPUTHEADER;

struct tagRAWMOUSE {
    USHORT usFlags;
    USHORT usReserved;
    ULONG  ulButtons;
    ULONG  ulRawButtons;
    LONG   lLastX;
    LONG   lLastY;
    ULONG  ulExtraInformation;
};
typedef struct tagRAWMOUSE RAWMOUSE;

struct tagRAWKEYBOARD {
    USHORT MakeCode;
    USHORT Flags;
    USHORT Reserved;
    USHORT VKey;
    UINT   Message;
    ULONG  ExtraInformation;
};
typedef struct tagRAWKEYBOARD RAWKEYBOARD;

struct tagRAWHID {
    DWORD dwSizeHid;
    DWORD dwCount;
    BYTE  bRawData[1];
};
typedef struct tagRAWHID RAWHID;

struct tagRAWINPUT {
    RAWINPUTHEADER header;
    union {
        RAWMOUSE    mouse;
        RAWKEYBOARD keyboard;
        RAWHID      hid;
    } data;
};
typedef struct tagRAWINPUT RAWINPUT;

struct tagRAWINPUTDEVICE {
    USHORT usUsagePage;
    USHORT usUsage;
    DWORD  dwFlags;
    HWND   hwndTarget;
};
typedef struct tagRAWINPUTDEVICE RAWINPUTDEVICE;
typedef struct tagRAWINPUTDEVICE *PRAWINPUTDEVICE;
typedef const RAWINPUTDEVICE *PCRAWINPUTDEVICE;

// Raw-input device enumeration surface (GetRawInputDeviceList /
// GetRawInputDeviceInfo). Used to identify XInput HID devices.
typedef struct tagRAWINPUTDEVICELIST {
    HANDLE hDevice;
    DWORD  dwType;
} RAWINPUTDEVICELIST, *PRAWINPUTDEVICELIST;

typedef struct tagRID_DEVICE_INFO_MOUSE {
    DWORD dwId;
    DWORD dwNumberOfButtons;
    DWORD dwSampleRate;
    BOOL  fHasHorizontalWheel;
} RID_DEVICE_INFO_MOUSE;

typedef struct tagRID_DEVICE_INFO_KEYBOARD {
    DWORD dwType;
    DWORD dwSubType;
    DWORD dwKeyboardMode;
    DWORD dwNumberOfFunctionKeys;
    DWORD dwNumberOfIndicators;
    DWORD dwNumberOfKeysTotal;
} RID_DEVICE_INFO_KEYBOARD;

typedef struct tagRID_DEVICE_INFO_HID {
    DWORD  dwVendorId;
    DWORD  dwProductId;
    DWORD  dwVersionNumber;
    USHORT usUsagePage;
    USHORT usUsage;
} RID_DEVICE_INFO_HID;

typedef struct tagRID_DEVICE_INFO {
    DWORD cbSize;
    DWORD dwType;
    union {
        RID_DEVICE_INFO_MOUSE    mouse;
        RID_DEVICE_INFO_KEYBOARD keyboard;
        RID_DEVICE_INFO_HID      hid;
    };
} RID_DEVICE_INFO, *PRID_DEVICE_INFO;

#define RIM_TYPEMOUSE    0
#define RIM_TYPEKEYBOARD 1
#define RIM_TYPEHID      2
#define RIDI_DEVICENAME  0x20000007
#define RIDI_DEVICEINFO  0x2000000b

UINT GetRawInputDeviceList(PRAWINPUTDEVICELIST pRawInputDeviceList, PUINT puiNumDevices,
                           UINT cbSize);
UINT GetRawInputDeviceInfoA(HANDLE hDevice, UINT uiCommand, LPVOID pData, PUINT pcbSize);
UINT GetRawInputDeviceInfoW(HANDLE hDevice, UINT uiCommand, LPVOID pData, PUINT pcbSize);

struct _ICONINFO {
    BOOL    fIcon;
    DWORD   xHotspot;
    DWORD   yHotspot;
    HBITMAP hbmMask;
    HBITMAP hbmColor;
};
typedef struct _ICONINFO ICONINFO;
typedef struct _ICONINFO *PICONINFO;


// Window messages (winuser.h).
#define WM_NULL         0x0000
#define WM_DESTROY      0x0002
#define WM_MOVE         0x0003
#define WM_SIZE         0x0005
#define WM_ACTIVATE     0x0006
#define WM_PAINT        0x000F
#define WM_CLOSE        0x0010
#define WM_QUIT         0x0012
#define WM_GETMINMAXINFO 0x0024
#define WM_DEVICECHANGE 0x0219
#define WM_INPUT        0x00FF

// The CreateWindow position and size that picks the default (winuser.h).
#define CW_USEDEFAULT ((int)0x80000000)

// Window class styles (winuser.h).
#define CS_VREDRAW         0x0001
#define CS_HREDRAW         0x0002
#define CS_DBLCLKS         0x0008
#define CS_OWNDC           0x0020
#define CS_CLASSDC         0x0040
#define CS_PARENTDC        0x0080
#define CS_NOCLOSE         0x0200
#define CS_SAVEBITS        0x0800
#define CS_BYTEALIGNCLIENT 0x1000
#define CS_BYTEALIGNWINDOW 0x2000
#define CS_GLOBALCLASS     0x4000
#define CS_IME             0x00010000
#define CS_DROPSHADOW      0x00020000

// Window messages, styles, virtual keys and metrics RGFW's win32 backend
// reads. Canonical Win32 values; guarded so this augments the surface above.
#ifndef WM_MOUSEACTIVATE
#define WM_MOUSEACTIVATE 0x0021
#endif
#ifndef WM_SETICON
#define WM_SETICON 0x0080
#endif
#ifndef WM_NCHITTEST
#define WM_NCHITTEST 0x0084
#endif
#ifndef WM_NCLBUTTONDOWN
#define WM_NCLBUTTONDOWN 0x00A1
#endif
#ifndef WM_CHAR
#define WM_CHAR 0x0102
#endif
#ifndef WM_SYSKEYDOWN
#define WM_SYSKEYDOWN 0x0104
#endif
#ifndef WM_SYSKEYUP
#define WM_SYSKEYUP 0x0105
#endif
#ifndef WM_SYSCHAR
#define WM_SYSCHAR 0x0106
#endif
#ifndef WM_UNICHAR
#define WM_UNICHAR 0x0109
#endif
#ifndef WM_TIMER
#define WM_TIMER 0x0113
#endif
#ifndef WM_SIZING
#define WM_SIZING 0x0214
#endif
#ifndef WM_CAPTURECHANGED
#define WM_CAPTURECHANGED 0x0215
#endif
#ifndef WM_MOUSEHWHEEL
#define WM_MOUSEHWHEEL 0x020E
#endif
#ifndef WM_XBUTTONDOWN
#define WM_XBUTTONDOWN 0x020B
#endif
#ifndef WM_XBUTTONUP
#define WM_XBUTTONUP 0x020C
#endif
#ifndef WM_DISPLAYCHANGE
#define WM_DISPLAYCHANGE 0x007E
#endif
#ifndef WM_ENTERSIZEMOVE
#define WM_ENTERSIZEMOVE 0x0231
#endif
#ifndef WM_EXITSIZEMOVE
#define WM_EXITSIZEMOVE 0x0232
#endif
#ifndef WM_DPICHANGED
#define WM_DPICHANGED 0x02E0
#endif
#ifndef WM_DWMCOMPOSITIONCHANGED
#define WM_DWMCOMPOSITIONCHANGED 0x031E
#endif
#ifndef WM_DWMCOLORIZATIONCOLORCHANGED
#define WM_DWMCOLORIZATIONCOLORCHANGED 0x0320
#endif

#ifndef WS_EX_TOPMOST
#define WS_EX_TOPMOST 0x00000008
#endif
#ifndef WS_EX_APPWINDOW
#define WS_EX_APPWINDOW 0x00040000
#endif
#ifndef SW_MAXIMIZE
#define SW_MAXIMIZE 3
#endif
#ifndef SWP_NOACTIVATE
#define SWP_NOACTIVATE 0x0010
#endif
#ifndef SWP_NOOWNERZORDER
#define SWP_NOOWNERZORDER 0x0200
#endif
#ifndef HWND_TOPMOST
#define HWND_TOPMOST ((HWND)-1)
#endif
#ifndef HWND_NOTOPMOST
#define HWND_NOTOPMOST ((HWND)-2)
#endif
#ifndef SM_XVIRTUALSCREEN
#define SM_XVIRTUALSCREEN 76
#endif
#ifndef SM_YVIRTUALSCREEN
#define SM_YVIRTUALSCREEN 77
#endif
#ifndef SM_CXVIRTUALSCREEN
#define SM_CXVIRTUALSCREEN 78
#endif
#ifndef SM_CYVIRTUALSCREEN
#define SM_CYVIRTUALSCREEN 79
#endif
#ifndef MAPVK_VK_TO_VSC
#define MAPVK_VK_TO_VSC 0
#endif
#ifndef MAPVK_VSC_TO_VK
#define MAPVK_VSC_TO_VK 1
#endif
#ifndef KF_EXTENDED
#define KF_EXTENDED 0x0100
#endif
#ifndef HTCLIENT
#define HTCLIENT 1
#endif
#ifndef HTCAPTION
#define HTCAPTION 2
#endif
#ifndef UNICODE_NOCHAR
#define UNICODE_NOCHAR 0xFFFF
#endif
#ifndef MOUSE_MOVE_ABSOLUTE
#define MOUSE_MOVE_RELATIVE 0
#define MOUSE_MOVE_ABSOLUTE 0x01
#define MOUSE_VIRTUAL_DESKTOP 0x02
#endif
#ifndef XBUTTON1
#define XBUTTON1 0x0001
#define XBUTTON2 0x0002
#endif
#ifndef GET_X_LPARAM
#define GET_X_LPARAM(lp) ((int)(short)LOWORD(lp))
#define GET_Y_LPARAM(lp) ((int)(short)HIWORD(lp))
#define GET_XBUTTON_WPARAM(wp) (HIWORD(wp))
#endif
#ifndef ICON_SMALL
#define ICON_SMALL 0
#define ICON_BIG 1
#endif
#ifndef WMSZ_LEFT
#define WMSZ_LEFT 1
#define WMSZ_RIGHT 2
#define WMSZ_TOP 3
#define WMSZ_TOPLEFT 4
#define WMSZ_TOPRIGHT 5
#define WMSZ_BOTTOM 6
#define WMSZ_BOTTOMLEFT 7
#define WMSZ_BOTTOMRIGHT 8
#endif
#ifndef IMAGE_ICON
#define IMAGE_ICON 1
#endif
#ifndef LR_DEFAULTSIZE
#define LR_DEFAULTSIZE 0x00000040
#endif
#ifndef LR_SHARED
#define LR_SHARED 0x00008000
#endif
#ifndef IDI_APPLICATION
#define IDI_APPLICATION MAKEINTRESOURCE(32512)
#endif
#ifndef MONITORINFOF_PRIMARY
#define MONITORINFOF_PRIMARY 0x00000001
#endif
#ifndef ENUM_CURRENT_SETTINGS
#define ENUM_CURRENT_SETTINGS ((DWORD)-1)
#endif
#ifndef DISP_CHANGE_SUCCESSFUL
#define DISP_CHANGE_SUCCESSFUL 0
#endif
#ifndef CDS_UPDATEREGISTRY
#define CDS_UPDATEREGISTRY 0x00000001
#endif
#ifndef CDS_TEST
#define CDS_TEST 0x00000002
#endif
#ifndef DWMWA_USE_IMMERSIVE_DARK_MODE
#define DWMWA_USE_IMMERSIVE_DARK_MODE 20
#endif
#ifndef FLASHW_STOP
#define FLASHW_STOP 0
#endif
#ifndef FLASHW_TRAY
#define FLASHW_TRAY 0x00000002
#endif
#ifndef FLASHW_TIMERNOFG
#define FLASHW_TIMERNOFG 0x0000000C
#endif

// Virtual-key codes (winuser.h).
#define VK_BACK      0x08
#define VK_TAB       0x09
#define VK_ESCAPE    0x1B
#define VK_DELETE    0x2E
#define VK_SEPARATOR 0x6C
#ifndef VK_RETURN
#define VK_RETURN 0x0D
#endif
#ifndef VK_CONTROL
#define VK_CONTROL 0x11
#endif
#ifndef VK_PAUSE
#define VK_PAUSE 0x13
#endif
#ifndef VK_PRIOR
#define VK_PRIOR 0x21
#endif
#ifndef VK_NEXT
#define VK_NEXT 0x22
#endif
#ifndef VK_END
#define VK_END 0x23
#endif
#ifndef VK_HOME
#define VK_HOME 0x24
#endif
#ifndef VK_LEFT
#define VK_LEFT 0x25
#endif
#ifndef VK_UP
#define VK_UP 0x26
#endif
#ifndef VK_RIGHT
#define VK_RIGHT 0x27
#endif
#ifndef VK_DOWN
#define VK_DOWN 0x28
#endif
#ifndef VK_SNAPSHOT
#define VK_SNAPSHOT 0x2C
#endif
#ifndef VK_INSERT
#define VK_INSERT 0x2D
#endif
#ifndef VK_LWIN
#define VK_LWIN 0x5B
#endif
#ifndef VK_RWIN
#define VK_RWIN 0x5C
#endif
#ifndef VK_APPS
#define VK_APPS 0x5D
#endif
#ifndef VK_NUMPAD0
#define VK_NUMPAD0 0x60
#define VK_NUMPAD1 0x61
#define VK_NUMPAD2 0x62
#define VK_NUMPAD3 0x63
#define VK_NUMPAD4 0x64
#define VK_NUMPAD5 0x65
#define VK_NUMPAD6 0x66
#define VK_NUMPAD7 0x67
#define VK_NUMPAD8 0x68
#define VK_NUMPAD9 0x69
#endif
#ifndef VK_MULTIPLY
#define VK_MULTIPLY 0x6A
#define VK_ADD 0x6B
#define VK_SUBTRACT 0x6D
#define VK_DECIMAL 0x6E
#define VK_DIVIDE 0x6F
#endif
#ifndef VK_F1
#define VK_F1 0x70
#define VK_F2 0x71
#define VK_F3 0x72
#define VK_F4 0x73
#define VK_F5 0x74
#define VK_F6 0x75
#define VK_F7 0x76
#define VK_F8 0x77
#define VK_F9 0x78
#define VK_F10 0x79
#define VK_F11 0x7A
#define VK_F12 0x7B
#define VK_F13 0x7C
#define VK_F14 0x7D
#define VK_F15 0x7E
#define VK_F16 0x7F
#define VK_F17 0x80
#define VK_F18 0x81
#define VK_F19 0x82
#define VK_F20 0x83
#define VK_F21 0x84
#define VK_F22 0x85
#define VK_F23 0x86
#define VK_F24 0x87
#endif
#ifndef VK_SCROLL
#define VK_SCROLL 0x91
#endif
#ifndef VK_LSHIFT
#define VK_LSHIFT 0xA0
#define VK_RSHIFT 0xA1
#define VK_LCONTROL 0xA2
#define VK_RCONTROL 0xA3
#define VK_LMENU 0xA4
#define VK_RMENU 0xA5
#endif
#ifndef MAKELONG
#define MAKELONG(a, b) ((LONG)(((WORD)((a) & 0xffff)) | ((DWORD)((WORD)((b) & 0xffff))) << 16))
#endif
#define WM_KEYDOWN      0x0100
#define WM_KEYUP        0x0101
#define WM_MOUSEMOVE    0x0200
#define WM_LBUTTONDOWN  0x0201
#define WM_LBUTTONUP    0x0202
#define WM_LBUTTONDBLCLK 0x0203
#define WM_RBUTTONDOWN  0x0204
#define WM_RBUTTONUP    0x0205
#define WM_MBUTTONDOWN  0x0207
#define WM_MBUTTONUP    0x0208
#define WM_MOUSEWHEEL   0x020A
#define WM_DROPFILES    0x0233
#define WM_MOUSELEAVE   0x02A3
#define WA_INACTIVE     0

// Window styles.
#define WS_OVERLAPPEDWINDOW 0x00CF0000
#define WS_POPUP            0x80000000
#define WS_VISIBLE         0x10000000
#define WS_CLIPSIBLINGS    0x04000000
#define WS_CLIPCHILDREN    0x02000000
#define WS_CAPTION         0x00C00000
#define WS_BORDER          0x00800000
#define WS_SYSMENU         0x00080000
#define WS_THICKFRAME      0x00040000
#define WS_SIZEBOX         0x00040000
#define WS_MINIMIZEBOX     0x00020000
#define WS_MAXIMIZEBOX     0x00010000
#define WS_EX_TRANSPARENT  0x00000020
#define WS_EX_LAYERED      0x00080000

// Pixel format flags / types (wingdi.h).

#define PM_REMOVE       0x0001
#define SW_HIDE         0
#define SW_SHOWNORMAL   1
#define SW_SHOWMINIMIZED 2
#define SW_SHOWMAXIMIZED 3
#define SW_MINIMIZE     6
#define SW_RESTORE      9
#define GWL_STYLE       (-16)
#define GWL_EXSTYLE     (-20)
#define GCLP_HICON      (-14)
#define GCLP_HCURSOR    (-12)
#define VK_SHIFT        0x10
#define VK_CAPITAL      0x14
#define VK_NUMLOCK      0x90
#define VK_LBUTTON                         0x01
#define VK_RBUTTON                         0x02
#define VK_CANCEL                          0x03
#define VK_MBUTTON                         0x04
#define VK_XBUTTON1                        0x05
#define VK_XBUTTON2                        0x06
#define VK_CLEAR                           0x0C
#define VK_MENU                            0x12
#define VK_KANA                            0x15
#define VK_HANGEUL                         0x15
#define VK_HANGUL                          0x15
#define VK_IME_ON                          0x16
#define VK_JUNJA                           0x17
#define VK_FINAL                           0x18
#define VK_HANJA                           0x19
#define VK_KANJI                           0x19
#define VK_IME_OFF                         0x1A
#define VK_CONVERT                         0x1C
#define VK_NONCONVERT                      0x1D
#define VK_ACCEPT                          0x1E
#define VK_MODECHANGE                      0x1F
#define VK_SPACE                           0x20
#define VK_SELECT                          0x29
#define VK_PRINT                           0x2A
#define VK_EXECUTE                         0x2B
#define VK_HELP                            0x2F
#define VK_SLEEP                           0x5F
#define VK_NAVIGATION_VIEW                 0x88
#define VK_NAVIGATION_MENU                 0x89
#define VK_NAVIGATION_UP                   0x8A
#define VK_NAVIGATION_DOWN                 0x8B
#define VK_NAVIGATION_LEFT                 0x8C
#define VK_NAVIGATION_RIGHT                0x8D
#define VK_NAVIGATION_ACCEPT               0x8E
#define VK_NAVIGATION_CANCEL               0x8F
#define VK_OEM_NEC_EQUAL                   0x92
#define VK_OEM_FJ_JISHO                    0x92
#define VK_OEM_FJ_MASSHOU                  0x93
#define VK_OEM_FJ_TOUROKU                  0x94
#define VK_OEM_FJ_LOYA                     0x95
#define VK_OEM_FJ_ROYA                     0x96
#define VK_BROWSER_BACK                    0xA6
#define VK_BROWSER_FORWARD                 0xA7
#define VK_BROWSER_REFRESH                 0xA8
#define VK_BROWSER_STOP                    0xA9
#define VK_BROWSER_SEARCH                  0xAA
#define VK_BROWSER_FAVORITES               0xAB
#define VK_BROWSER_HOME                    0xAC
#define VK_VOLUME_MUTE                     0xAD
#define VK_VOLUME_DOWN                     0xAE
#define VK_VOLUME_UP                       0xAF
#define VK_MEDIA_NEXT_TRACK                0xB0
#define VK_MEDIA_PREV_TRACK                0xB1
#define VK_MEDIA_STOP                      0xB2
#define VK_MEDIA_PLAY_PAUSE                0xB3
#define VK_LAUNCH_MAIL                     0xB4
#define VK_LAUNCH_MEDIA_SELECT             0xB5
#define VK_LAUNCH_APP1                     0xB6
#define VK_LAUNCH_APP2                     0xB7
#define VK_OEM_1                           0xBA
#define VK_OEM_PLUS                        0xBB
#define VK_OEM_COMMA                       0xBC
#define VK_OEM_MINUS                       0xBD
#define VK_OEM_PERIOD                      0xBE
#define VK_OEM_2                           0xBF
#define VK_OEM_3                           0xC0
#define VK_GAMEPAD_A                       0xC3
#define VK_GAMEPAD_B                       0xC4
#define VK_GAMEPAD_X                       0xC5
#define VK_GAMEPAD_Y                       0xC6
#define VK_GAMEPAD_RIGHT_SHOULDER          0xC7
#define VK_GAMEPAD_LEFT_SHOULDER           0xC8
#define VK_GAMEPAD_LEFT_TRIGGER            0xC9
#define VK_GAMEPAD_RIGHT_TRIGGER           0xCA
#define VK_GAMEPAD_DPAD_UP                 0xCB
#define VK_GAMEPAD_DPAD_DOWN               0xCC
#define VK_GAMEPAD_DPAD_LEFT               0xCD
#define VK_GAMEPAD_DPAD_RIGHT              0xCE
#define VK_GAMEPAD_MENU                    0xCF
#define VK_GAMEPAD_VIEW                    0xD0
#define VK_GAMEPAD_LEFT_THUMBSTICK_BUTTON  0xD1
#define VK_GAMEPAD_RIGHT_THUMBSTICK_BUTTON 0xD2
#define VK_GAMEPAD_LEFT_THUMBSTICK_UP      0xD3
#define VK_GAMEPAD_LEFT_THUMBSTICK_DOWN    0xD4
#define VK_GAMEPAD_LEFT_THUMBSTICK_RIGHT   0xD5
#define VK_GAMEPAD_LEFT_THUMBSTICK_LEFT    0xD6
#define VK_GAMEPAD_RIGHT_THUMBSTICK_UP     0xD7
#define VK_GAMEPAD_RIGHT_THUMBSTICK_DOWN   0xD8
#define VK_GAMEPAD_RIGHT_THUMBSTICK_RIGHT  0xD9
#define VK_GAMEPAD_RIGHT_THUMBSTICK_LEFT   0xDA
#define VK_OEM_4                           0xDB
#define VK_OEM_5                           0xDC
#define VK_OEM_6                           0xDD
#define VK_OEM_7                           0xDE
#define VK_OEM_8                           0xDF
#define VK_OEM_AX                          0xE1
#define VK_OEM_102                         0xE2
#define VK_ICO_HELP                        0xE3
#define VK_ICO_00                          0xE4
#define VK_PROCESSKEY                      0xE5
#define VK_ICO_CLEAR                       0xE6
#define VK_PACKET                          0xE7
#define VK_OEM_RESET                       0xE9
#define VK_OEM_JUMP                        0xEA
#define VK_OEM_PA1                         0xEB
#define VK_OEM_PA2                         0xEC
#define VK_OEM_PA3                         0xED
#define VK_OEM_WSCTRL                      0xEE
#define VK_OEM_CUSEL                       0xEF
#define VK_OEM_ATTN                        0xF0
#define VK_OEM_FINISH                      0xF1
#define VK_OEM_COPY                        0xF2
#define VK_OEM_AUTO                        0xF3
#define VK_OEM_ENLW                        0xF4
#define VK_OEM_BACKTAB                     0xF5
#define VK_ATTN                            0xF6
#define VK_CRSEL                           0xF7
#define VK_EXSEL                           0xF8
#define VK_EREOF                           0xF9
#define VK_PLAY                            0xFA
#define VK_ZOOM                            0xFB
#define VK_NONAME                          0xFC
#define VK_PA1                             0xFD
#define VK_OEM_CLEAR                       0xFE
#define MAPVK_VK_TO_CHAR 2
#define SM_CXSCREEN     0
#define SM_CYSCREEN     1
#define RID_INPUT       0x10000003
#define RIDEV_REMOVE    0x00000001
#define RIM_TYPEMOUSE   0
#define MONITOR_DEFAULTTOPRIMARY 0x00000001
#define WHEEL_DELTA     120
#define IDC_ARROW       MAKEINTRESOURCE(32512)
#define OCR_NORMAL      32512
#define OCR_IBEAM       32513
#define OCR_CROSS       32515
#define OCR_SIZENWSE    32642
#define OCR_SIZENESW    32643
#define OCR_SIZEWE      32644
#define OCR_SIZENS      32645
#define OCR_SIZEALL     32646
#define OCR_NO          32648
#define OCR_HAND        32649
#define OCR_WAIT        32514
#define OCR_UP          32516
#define OCR_APPSTARTING 32650
#define QS_ALLINPUT     0x04FF
#define CF_UNICODETEXT  13
#define CF_DIB          8
#define GMEM_MOVEABLE   0x0002
#define LWA_ALPHA       0x00000002
#define SWP_NOSIZE      0x0001
#define SWP_NOMOVE      0x0002
#define SWP_NOZORDER    0x0004
#define SWP_FRAMECHANGED 0x0020
#define SWP_SHOWWINDOW  0x0040
#define HWND_TOP        ((HWND)0)

// kernel32 movable-memory allocation (used for clipboard transfers).
#pragma binding(kernel32::GlobalAlloc,  "GlobalAlloc")
#pragma binding(kernel32::GlobalFree,   "GlobalFree")
#pragma binding(kernel32::GlobalLock,   "GlobalLock")
#pragma binding(kernel32::GlobalUnlock, "GlobalUnlock")
#pragma binding(kernel32::GlobalSize,   "GlobalSize")
HGLOBAL GlobalAlloc(UINT uFlags, SIZE_T dwBytes);
HGLOBAL GlobalFree(HGLOBAL hMem);
LPVOID GlobalLock(HGLOBAL hMem);
BOOL GlobalUnlock(HGLOBAL hMem);
SIZE_T GlobalSize(HGLOBAL hMem);

// A module's resources (libloaderapi.h) and the predefined types (winuser.h).
#pragma binding(kernel32::FindResourceA,   "FindResourceA")
#pragma binding(kernel32::FindResourceW,   "FindResourceW")
#pragma binding(kernel32::FindResourceExA, "FindResourceExA")
#pragma binding(kernel32::FindResourceExW, "FindResourceExW")
#pragma binding(kernel32::LoadResource,    "LoadResource")
#pragma binding(kernel32::LockResource,    "LockResource")
#pragma binding(kernel32::SizeofResource,  "SizeofResource")
#pragma binding(kernel32::FreeResource,    "FreeResource")
#pragma binding(user32::LoadStringA,       "LoadStringA")
#pragma binding(user32::LoadStringW,       "LoadStringW")
HRSRC FindResourceA(HMODULE hModule, LPCSTR lpName, LPCSTR lpType);
HRSRC FindResourceW(HMODULE hModule, LPCWSTR lpName, LPCWSTR lpType);
HRSRC FindResourceExA(HMODULE hModule, LPCSTR lpType, LPCSTR lpName, WORD wLanguage);
HRSRC FindResourceExW(HMODULE hModule, LPCWSTR lpType, LPCWSTR lpName, WORD wLanguage);
HGLOBAL LoadResource(HMODULE hModule, HRSRC hResInfo);
LPVOID LockResource(HGLOBAL hResData);
DWORD SizeofResource(HMODULE hModule, HRSRC hResInfo);
BOOL FreeResource(HGLOBAL hResData);
int LoadStringA(HINSTANCE hInstance, UINT uID, LPSTR lpBuffer, int cchBufferMax);
int LoadStringW(HINSTANCE hInstance, UINT uID, LPWSTR lpBuffer, int cchBufferMax);
#define FindResource __MINGW_NAME_AW(FindResource)
#define FindResourceEx __MINGW_NAME_AW(FindResourceEx)
#define LoadString __MINGW_NAME_AW(LoadString)
#define RT_CURSOR       MAKEINTRESOURCE(1)
#define RT_BITMAP       MAKEINTRESOURCE(2)
#define RT_ICON         MAKEINTRESOURCE(3)
#define RT_MENU         MAKEINTRESOURCE(4)
#define RT_DIALOG       MAKEINTRESOURCE(5)
#define RT_STRING       MAKEINTRESOURCE(6)
#define RT_FONTDIR      MAKEINTRESOURCE(7)
#define RT_FONT         MAKEINTRESOURCE(8)
#define RT_ACCELERATOR  MAKEINTRESOURCE(9)
#define RT_RCDATA       MAKEINTRESOURCE(10)
#define RT_MESSAGETABLE MAKEINTRESOURCE(11)
#define RT_GROUP_CURSOR MAKEINTRESOURCE(12)
#define RT_GROUP_ICON   MAKEINTRESOURCE(14)
#define RT_VERSION      MAKEINTRESOURCE(16)
#define RT_DLGINCLUDE   MAKEINTRESOURCE(17)
#define RT_PLUGPLAY     MAKEINTRESOURCE(19)
#define RT_VXD          MAKEINTRESOURCE(20)
#define RT_ANICURSOR    MAKEINTRESOURCE(21)
#define RT_ANIICON      MAKEINTRESOURCE(22)
#define RT_HTML         MAKEINTRESOURCE(23)
#define RT_MANIFEST     MAKEINTRESOURCE(24)

// user32.dll window, message, input, monitor, and clipboard entry points.
#pragma binding(user32::AdjustWindowRectEx,         "AdjustWindowRectEx")
#pragma binding(user32::BeginPaint,                 "BeginPaint")
#pragma binding(user32::BringWindowToTop,           "BringWindowToTop")
#pragma binding(user32::ChangeDisplaySettingsExW,   "ChangeDisplaySettingsExW")
#pragma binding(user32::ChangeDisplaySettingsExA,   "ChangeDisplaySettingsExA")
#pragma binding(user32::CharLowerBuffA,             "CharLowerBuffA")
#pragma binding(user32::CharLowerBuffW,             "CharLowerBuffW")
#pragma binding(user32::ClientToScreen,             "ClientToScreen")
#pragma binding(user32::ClipCursor,                 "ClipCursor")
#pragma binding(user32::CloseClipboard,             "CloseClipboard")
#pragma binding(user32::CreateIconIndirect,         "CreateIconIndirect")
#pragma binding(user32::CreateWindowExA,            "CreateWindowExA")
#pragma binding(user32::CreateWindowExW,            "CreateWindowExW")
#pragma binding(user32::DefWindowProcA,             "DefWindowProcA")
#pragma binding(user32::DefWindowProcW,             "DefWindowProcW")
#pragma binding(user32::DestroyCursor,              "DestroyCursor")
#pragma binding(user32::DestroyIcon,                "DestroyIcon")
#pragma binding(user32::DestroyWindow,              "DestroyWindow")
#pragma binding(user32::DispatchMessageA,           "DispatchMessageA")
#pragma binding(user32::DispatchMessageW,           "DispatchMessageW")
#pragma binding(user32::GetMessageA,                "GetMessageA")
#pragma binding(user32::GetMessageW,                "GetMessageW")
#pragma binding(user32::IsClipboardFormatAvailable, "IsClipboardFormatAvailable")
#pragma binding(user32::PeekMessageW,               "PeekMessageW")
#pragma binding(user32::PostQuitMessage,            "PostQuitMessage")
#pragma binding(user32::ReleaseCapture,             "ReleaseCapture")
#pragma binding(user32::SetCapture,                 "SetCapture")
#pragma binding(user32::SetRect,                    "SetRect")
#pragma binding(user32::UnregisterClassA,           "UnregisterClassA")
#pragma binding(user32::UnregisterClassW,           "UnregisterClassW")
#pragma binding(user32::EmptyClipboard,             "EmptyClipboard")
#pragma binding(user32::EndPaint,                   "EndPaint")
#pragma binding(user32::EnumDisplayDevicesA,        "EnumDisplayDevicesA")
#pragma binding(user32::EnumDisplayDevicesW,        "EnumDisplayDevicesW")
#pragma binding(user32::EnumDisplayMonitors,        "EnumDisplayMonitors")
#pragma binding(user32::EnumDisplaySettingsW,       "EnumDisplaySettingsW")
#pragma binding(user32::EnumDisplaySettingsA,       "EnumDisplaySettingsA")
#pragma binding(user32::FlashWindowEx,              "FlashWindowEx")
#pragma binding(user32::GetClientRect,              "GetClientRect")
#pragma binding(user32::GetClipboardData,           "GetClipboardData")
#pragma binding(user32::GetCursorPos,               "GetCursorPos")
#pragma binding(user32::GetDC,                      "GetDC")
#pragma binding(user32::GetForegroundWindow,        "GetForegroundWindow")
#pragma binding(user32::GetKeyNameTextA,            "GetKeyNameTextA")
#pragma binding(user32::GetKeyNameTextW,            "GetKeyNameTextW")
#pragma binding(user32::GetKeyState,                "GetKeyState")
#pragma binding(user32::GetKeyboardLayout,          "GetKeyboardLayout")
#pragma binding(user32::GetKeyboardState,           "GetKeyboardState")
#pragma binding(user32::GetLayeredWindowAttributes, "GetLayeredWindowAttributes")
#pragma binding(user32::GetMonitorInfoA,            "GetMonitorInfoA")
#pragma binding(user32::GetMonitorInfoW,            "GetMonitorInfoW")
#pragma binding(user32::GetPropW,                   "GetPropW")
#pragma binding(user32::GetPropA,                   "GetPropA")
#pragma binding(user32::GetRawInputData,            "GetRawInputData")
#pragma binding(user32::GetRawInputDeviceInfoA,     "GetRawInputDeviceInfoA")
#pragma binding(user32::GetRawInputDeviceInfoW,     "GetRawInputDeviceInfoW")
#pragma binding(user32::GetRawInputDeviceList,      "GetRawInputDeviceList")
#pragma binding(user32::GetSystemMetrics,           "GetSystemMetrics")
#pragma binding(user32::GetUpdateRect,              "GetUpdateRect")
#pragma binding(user32::GetUpdateRgn,               "GetUpdateRgn")
#pragma binding(user32::GetWindowLongA,             "GetWindowLongA")
#pragma binding(user32::GetWindowLongPtrA,          "GetWindowLongPtrA")
#pragma binding(user32::GetWindowLongPtrW,          "GetWindowLongPtrW")
#pragma binding(user32::GetWindowLongW,             "GetWindowLongW")
#pragma binding(user32::GetWindowPlacement,         "GetWindowPlacement")
#pragma binding(user32::GetWindowRect,              "GetWindowRect")
#pragma binding(user32::IsWindow,                   "IsWindow")
#pragma binding(user32::IsWindowVisible,            "IsWindowVisible")
#pragma binding(user32::IsZoomed,                   "IsZoomed")
#pragma binding(user32::KillTimer,                  "KillTimer")
#pragma binding(user32::LoadCursorA,                "LoadCursorA")
#pragma binding(user32::LoadCursorW,                "LoadCursorW")
#pragma binding(user32::LoadIconA,                  "LoadIconA")
#pragma binding(user32::LoadIconW,                  "LoadIconW")
#pragma binding(user32::LoadImageA,                 "LoadImageA")
#pragma binding(user32::LoadImageW,                 "LoadImageW")
#pragma binding(user32::MapVirtualKeyA,             "MapVirtualKeyA")
#pragma binding(user32::MapVirtualKeyW,             "MapVirtualKeyW")
#pragma binding(user32::MessageBoxA,                "MessageBoxA")
#pragma binding(user32::MessageBoxW,                "MessageBoxW")
#pragma binding(user32::MonitorFromPoint,           "MonitorFromPoint")
#pragma binding(user32::MonitorFromWindow,          "MonitorFromWindow")
#pragma binding(user32::MoveWindow,                 "MoveWindow")
#pragma binding(user32::MsgWaitForMultipleObjects,  "MsgWaitForMultipleObjects")
#pragma binding(user32::OpenClipboard,              "OpenClipboard")
#pragma binding(user32::PeekMessageA,               "PeekMessageA")
#pragma binding(user32::PostMessageA,               "PostMessageA")
#pragma binding(user32::PostMessageW,               "PostMessageW")
#pragma binding(user32::RegisterClassA,             "RegisterClassA")
#pragma binding(user32::RegisterClassW,             "RegisterClassW")
#pragma binding(user32::RegisterRawInputDevices,    "RegisterRawInputDevices")
#pragma binding(user32::ReleaseDC,                  "ReleaseDC")
#pragma binding(user32::RemovePropW,                "RemovePropW")
#pragma binding(user32::RemovePropA,                "RemovePropA")
#pragma binding(user32::ScreenToClient,             "ScreenToClient")
#pragma binding(user32::SendMessageA,               "SendMessageA")
#pragma binding(user32::SendMessageW,               "SendMessageW")
#pragma binding(user32::SetClassLongPtrA,           "SetClassLongPtrA")
#pragma binding(user32::SetClassLongPtrW,           "SetClassLongPtrW")
#pragma binding(user32::SetClipboardData,           "SetClipboardData")
#pragma binding(user32::SetCursor,                  "SetCursor")
#pragma binding(user32::SetCursorPos,               "SetCursorPos")
#pragma binding(user32::SetFocus,                   "SetFocus")
#pragma binding(user32::SetForegroundWindow,        "SetForegroundWindow")
#pragma binding(user32::SetLayeredWindowAttributes, "SetLayeredWindowAttributes")
#pragma binding(user32::SetProcessDPIAware,         "SetProcessDPIAware")
#pragma binding(user32::SetPropW,                   "SetPropW")
#pragma binding(user32::SetPropA,                   "SetPropA")
#pragma binding(user32::SetTimer,                   "SetTimer")
#pragma binding(user32::SetWindowLongA,             "SetWindowLongA")
#pragma binding(user32::SetWindowLongPtrA,          "SetWindowLongPtrA")
#pragma binding(user32::SetWindowLongPtrW,          "SetWindowLongPtrW")
#pragma binding(user32::SetWindowLongW,             "SetWindowLongW")
#pragma binding(user32::SetWindowPos,               "SetWindowPos")
#pragma binding(user32::SetWindowTextA,             "SetWindowTextA")
#pragma binding(user32::SetWindowTextW,             "SetWindowTextW")
#pragma binding(user32::ShowWindow,                 "ShowWindow")
#pragma binding(user32::ToAscii,                    "ToAscii")
#pragma binding(user32::ToUnicodeEx,                "ToUnicodeEx")
#pragma binding(user32::TranslateMessage,           "TranslateMessage")
#define CreateWindowA(cls, name, style, x, y, w, h, parent, menu, inst, param) \
    CreateWindowExA(0, cls, name, style, x, y, w, h, parent, menu, inst, param)
HWND CreateWindowExA(DWORD dwExStyle, LPCSTR lpClassName, LPCSTR lpWindowName,
                     DWORD dwStyle, int X, int Y, int nWidth, int nHeight,
                     HWND hWndParent, HMENU hMenu, HINSTANCE hInstance, LPVOID lpParam);
ATOM RegisterClassA(const WNDCLASSA *lpWndClass);
LRESULT DefWindowProcA(HWND hWnd, UINT Msg, WPARAM wParam, LPARAM lParam);

#define CreateWindowW(cls, name, style, x, y, w, h, parent, menu, inst, param) \
    CreateWindowExW(0, cls, name, style, x, y, w, h, parent, menu, inst, param)
HWND CreateWindowExW(DWORD dwExStyle, LPCWSTR lpClassName, LPCWSTR lpWindowName,
                     DWORD dwStyle, int X, int Y, int nWidth, int nHeight,
                     HWND hWndParent, HMENU hMenu, HINSTANCE hInstance, LPVOID lpParam);
ATOM RegisterClassW(const WNDCLASSW *lpWndClass);
LRESULT DefWindowProcW(HWND hWnd, UINT Msg, WPARAM wParam, LPARAM lParam);
HANDLE GetPropW(HWND hWnd, LPCWSTR lpString);
HANDLE GetPropA(HWND hWnd, LPCSTR lpString);
BOOL SetPropW(HWND hWnd, LPCWSTR lpString, HANDLE hData);
BOOL SetPropA(HWND hWnd, LPCSTR lpString, HANDLE hData);
HANDLE RemovePropW(HWND hWnd, LPCWSTR lpString);
HANDLE RemovePropA(HWND hWnd, LPCSTR lpString);

// Registry read used for the Windows dark-mode query.
#pragma binding(advapi32::RegGetValueW, "RegGetValueW")
#pragma binding(advapi32::RegGetValueA, "RegGetValueA")
#define RRF_RT_REG_DWORD 0x00000010
LSTATUS RegGetValueW(HKEY hkey, LPCWSTR lpSubKey, LPCWSTR lpValue, DWORD dwFlags,
                     LPDWORD pdwType, PVOID pvData, LPDWORD pcbData);
LSTATUS RegGetValueA(HKEY hkey, LPCSTR lpSubKey, LPCSTR lpValue, DWORD dwFlags,
                     LPDWORD pdwType, PVOID pvData, LPDWORD pcbData);

// The display, paint and timer surface.
typedef void (CALLBACK *TIMERPROC)(HWND, UINT, UINT_PTR, DWORD);


typedef struct tagPAINTSTRUCT {
    HDC  hdc;
    BOOL fErase;
    RECT rcPaint;
    BOOL fRestore;
    BOOL fIncUpdate;
    BYTE rgbReserved[32];
} PAINTSTRUCT, *LPPAINTSTRUCT;

typedef struct tagFLASHWINFO {
    UINT  cbSize;
    HWND  hwnd;
    DWORD dwFlags;
    UINT  uCount;
    DWORD dwTimeout;
} FLASHWINFO, *PFLASHWINFO;

BOOL GetKeyboardState(PBYTE lpKeyState);
HKL GetKeyboardLayout(DWORD idThread);
UINT MapVirtualKeyW(UINT uCode, UINT uMapType);
int ToUnicodeEx(UINT wVirtKey, UINT wScanCode, const BYTE *lpKeyState, LPWSTR pwszBuff,
                int cchBuff, UINT wFlags, HKL dwhkl);
// The display-mode calls take <wingdi.h>'s structures, as in winuser.h.
#ifndef NOGDI
LONG ChangeDisplaySettingsExW(LPCWSTR lpszDeviceName, DEVMODEW *lpDevMode, HWND hwnd,
                              DWORD dwflags, LPVOID lParam);
LONG ChangeDisplaySettingsExA(LPCSTR lpszDeviceName, DEVMODEA *lpDevMode, HWND hwnd,
                              DWORD dwflags, LPVOID lParam);
BOOL EnumDisplayDevicesW(LPCWSTR lpDevice, DWORD iDevNum,
                         PDISPLAY_DEVICEW lpDisplayDevice, DWORD dwFlags);
BOOL EnumDisplaySettingsW(LPCWSTR lpszDeviceName, DWORD iModeNum, DEVMODEW *lpDevMode);
BOOL EnumDisplaySettingsA(LPCSTR lpszDeviceName, DWORD iModeNum, DEVMODEA *lpDevMode);
#endif
BOOL FlashWindowEx(PFLASHWINFO pfwi);
BOOL GetMonitorInfoW(HMONITOR hMonitor, LPMONITORINFO lpmi);
BOOL IsZoomed(HWND hWnd);
HICON LoadIconA(HINSTANCE hInstance, LPCSTR lpIconName);
HICON LoadIconW(HINSTANCE hInstance, LPCWSTR lpIconName);
HANDLE LoadImageA(HINSTANCE hInst, LPCSTR name, UINT type, int cx, int cy, UINT fuLoad);
HANDLE LoadImageW(HINSTANCE hInst, LPCWSTR name, UINT type, int cx, int cy, UINT fuLoad);
LONG_PTR GetWindowLongPtrA(HWND hWnd, int nIndex);
LONG_PTR GetWindowLongPtrW(HWND hWnd, int nIndex);
LONG_PTR SetWindowLongPtrA(HWND hWnd, int nIndex, LONG_PTR dwNewLong);
LONG_PTR SetWindowLongPtrW(HWND hWnd, int nIndex, LONG_PTR dwNewLong);
BOOL SetWindowTextW(HWND hWnd, LPCWSTR lpString);
LRESULT SendMessageA(HWND hWnd, UINT Msg, WPARAM wParam, LPARAM lParam);
LRESULT SendMessageW(HWND hWnd, UINT Msg, WPARAM wParam, LPARAM lParam);
HWND SetFocus(HWND hWnd);
BOOL SetForegroundWindow(HWND hWnd);
UINT_PTR SetTimer(HWND hWnd, UINT_PTR nIDEvent, UINT uElapse, TIMERPROC lpTimerFunc);
BOOL KillTimer(HWND hWnd, UINT_PTR uIDEvent);
HDC BeginPaint(HWND hWnd, LPPAINTSTRUCT lpPaint);
BOOL EndPaint(HWND hWnd, const PAINTSTRUCT *lpPaint);
BOOL GetUpdateRect(HWND hWnd, LPRECT lpRect, BOOL bErase);
int GetUpdateRgn(HWND hWnd, HRGN hRgn, BOOL bErase);
BOOL BringWindowToTop(HWND hWnd);
BOOL AdjustWindowRectEx(LPRECT lpRect, DWORD dwStyle, BOOL bMenu, DWORD dwExStyle);
BOOL MoveWindow(HWND hWnd, int X, int Y, int nWidth, int nHeight, BOOL bRepaint);

// Message boxes (winuser.h): the button set, the icon, and the button chosen.
#define MB_OK                0x00000000L
#define MB_OKCANCEL          0x00000001L
#define MB_ABORTRETRYIGNORE  0x00000002L
#define MB_YESNOCANCEL       0x00000003L
#define MB_YESNO             0x00000004L
#define MB_RETRYCANCEL       0x00000005L
#define MB_ICONHAND          0x00000010L
#define MB_ICONQUESTION      0x00000020L
#define MB_ICONEXCLAMATION   0x00000030L
#define MB_ICONASTERISK      0x00000040L
#define MB_ICONERROR         MB_ICONHAND
#define MB_ICONSTOP          MB_ICONHAND
#define MB_ICONWARNING       MB_ICONEXCLAMATION
#define MB_ICONINFORMATION   MB_ICONASTERISK
#define IDOK     1
#define IDCANCEL 2
#define IDABORT  3
#define IDRETRY  4
#define IDIGNORE 5
#define IDYES    6
#define IDNO     7
int MessageBoxA(HWND hWnd, LPCSTR lpText, LPCSTR lpCaption, UINT uType);
int MessageBoxW(HWND hWnd, LPCWSTR lpText, LPCWSTR lpCaption, UINT uType);
BOOL ShowWindow(HWND hWnd, int nCmdShow);
HDC GetDC(HWND hWnd);
int ReleaseDC(HWND hWnd, HDC hDC);
BOOL GetWindowRect(HWND hWnd, LPRECT lpRect);
BOOL GetClientRect(HWND hWnd, LPRECT lpRect);
BOOL DestroyWindow(HWND hWnd);
BOOL GetMessageA(LPMSG lpMsg, HWND hWnd, UINT wMsgFilterMin, UINT wMsgFilterMax);
BOOL GetMessageW(LPMSG lpMsg, HWND hWnd, UINT wMsgFilterMin, UINT wMsgFilterMax);
BOOL PeekMessageW(LPMSG lpMsg, HWND hWnd, UINT wMsgFilterMin, UINT wMsgFilterMax,
                  UINT wRemoveMsg);
LRESULT DispatchMessageW(const MSG *lpMsg);
VOID PostQuitMessage(int nExitCode);
HWND SetCapture(HWND hWnd);
BOOL ReleaseCapture(VOID);
BOOL SetRect(LPRECT lprc, int xLeft, int yTop, int xRight, int yBottom);
BOOL IsClipboardFormatAvailable(UINT format);
BOOL UnregisterClassA(LPCSTR lpClassName, HINSTANCE hInstance);
BOOL UnregisterClassW(LPCWSTR lpClassName, HINSTANCE hInstance);
BOOL PeekMessageA(LPMSG lpMsg, HWND hWnd, UINT wMsgFilterMin, UINT wMsgFilterMax,
                  UINT wRemoveMsg);
BOOL TranslateMessage(const MSG *lpMsg);
LRESULT DispatchMessageA(const MSG *lpMsg);
BOOL PostMessageA(HWND hWnd, UINT Msg, WPARAM wParam, LPARAM lParam);
BOOL PostMessageW(HWND hWnd, UINT Msg, WPARAM wParam, LPARAM lParam);
DWORD MsgWaitForMultipleObjects(DWORD nCount, const HANDLE *pHandles, BOOL fWaitAll,
                                DWORD dwMilliseconds, DWORD dwWakeMask);
HCURSOR LoadCursorA(HINSTANCE hInstance, LPCSTR lpCursorName);
HCURSOR LoadCursorW(HINSTANCE hInstance, LPCWSTR lpCursorName);
SHORT GetKeyState(int nVirtKey);
int GetKeyNameTextA(LONG lParam, LPSTR lpString, int cchSize);
int GetKeyNameTextW(LONG lParam, LPWSTR lpString, int cchSize);
UINT MapVirtualKeyA(UINT uCode, UINT uMapType);
int ToAscii(UINT uVirtKey, UINT uScanCode, const BYTE *lpKeyState, LPWORD lpChar,
            UINT uFlags);
UINT GetRawInputData(HRAWINPUT hRawInput, UINT uiCommand, LPVOID pData, PUINT pcbSize,
                     UINT cbSizeHeader);
BOOL RegisterRawInputDevices(PCRAWINPUTDEVICE pRawInputDevices, UINT uiNumDevices,
                             UINT cbSize);
BOOL ClipCursor(const RECT *lpRect);
BOOL GetCursorPos(LPPOINT lpPoint);
BOOL SetCursorPos(int X, int Y);
BOOL ClientToScreen(HWND hWnd, LPPOINT lpPoint);
BOOL ScreenToClient(HWND hWnd, LPPOINT lpPoint);
BOOL IsWindow(HWND hWnd);
BOOL IsWindowVisible(HWND hWnd);
BOOL GetWindowPlacement(HWND hWnd, WINDOWPLACEMENT *lpwndpl);
ULONG_PTR SetClassLongPtrA(HWND hWnd, int nIndex, LONG_PTR dwNewLong);
ULONG_PTR SetClassLongPtrW(HWND hWnd, int nIndex, LONG_PTR dwNewLong);
HCURSOR SetCursor(HCURSOR hCursor);
BOOL DestroyCursor(HCURSOR hCursor);
BOOL DestroyIcon(HICON hIcon);
BOOL SetWindowPos(HWND hWnd, HWND hWndInsertAfter, int X, int Y, int cx, int cy,
                  UINT uFlags);
BOOL SetWindowTextA(HWND hWnd, LPCSTR lpString);
LONG GetWindowLongW(HWND hWnd, int nIndex);
LONG SetWindowLongW(HWND hWnd, int nIndex, LONG dwNewLong);
LONG GetWindowLongA(HWND hWnd, int nIndex);
LONG SetWindowLongA(HWND hWnd, int nIndex, LONG dwNewLong);
BOOL GetLayeredWindowAttributes(HWND hwnd, COLORREF *pcrKey, BYTE *pbAlpha,
                                DWORD *pdwFlags);
BOOL SetLayeredWindowAttributes(HWND hwnd, COLORREF crKey, BYTE bAlpha, DWORD dwFlags);
int GetSystemMetrics(int nIndex);
HMONITOR MonitorFromPoint(POINT pt, DWORD dwFlags);
HMONITOR MonitorFromWindow(HWND hwnd, DWORD dwFlags);
BOOL EnumDisplayMonitors(HDC hdc, LPCRECT lprcClip, MONITORENUMPROC lpfnEnum,
                         LPARAM dwData);
#ifndef NOGDI
BOOL EnumDisplayDevicesA(LPCSTR lpDevice, DWORD iDevNum,
                         PDISPLAY_DEVICEA lpDisplayDevice, DWORD dwFlags);
#endif
BOOL GetMonitorInfoA(HMONITOR hMonitor, LPMONITORINFO lpmi);
BOOL SetProcessDPIAware(VOID);
HWND GetForegroundWindow(VOID);
BOOL OpenClipboard(HWND hWndNewOwner);
BOOL CloseClipboard(VOID);
HANDLE GetClipboardData(UINT uFormat);
BOOL EmptyClipboard(VOID);
HANDLE SetClipboardData(UINT uFormat, HANDLE hMem);
DWORD CharLowerBuffA(LPSTR lpsz, DWORD cchLength);
DWORD CharLowerBuffW(LPWSTR lpsz, DWORD cchLength);

HICON CreateIconIndirect(PICONINFO piconinfo);



// The generic names of the A / W pairs above, as mingw-w64's headers map them.
#define ChangeDisplaySettingsEx __MINGW_NAME_AW(ChangeDisplaySettingsEx)
#define CharLower __MINGW_NAME_AW(CharLower)
#define CharLowerBuff __MINGW_NAME_AW(CharLowerBuff)
#define CharUpper __MINGW_NAME_AW(CharUpper)
#define CompareString __MINGW_NAME_AW(CompareString)
#define ConvertStringSecurityDescriptorToSecurityDescriptor __MINGW_NAME_AW(ConvertStringSecurityDescriptorToSecurityDescriptor)
#define CopyFile __MINGW_NAME_AW(CopyFile)
#define CreateDirectory __MINGW_NAME_AW(CreateDirectory)
#define CreateEvent __MINGW_NAME_AW(CreateEvent)
#define CreateFile __MINGW_NAME_AW(CreateFile)
#define CreateFileTransacted __MINGW_NAME_AW(CreateFileTransacted)
#define CreateHardLink __MINGW_NAME_AW(CreateHardLink)
#define CreateMutex __MINGW_NAME_AW(CreateMutex)
#define CreateProcess __MINGW_NAME_AW(CreateProcess)
#define CreateSemaphore __MINGW_NAME_AW(CreateSemaphore)
#define CreateSymbolicLink __MINGW_NAME_AW(CreateSymbolicLink)
#define CreateWindow __MINGW_NAME_AW(CreateWindow)
#define CreateWindowEx __MINGW_NAME_AW(CreateWindowEx)
#define DefWindowProc __MINGW_NAME_AW(DefWindowProc)
#define DispatchMessage __MINGW_NAME_AW(DispatchMessage)
#define DeleteFile __MINGW_NAME_AW(DeleteFile)
#define EnumDisplayDevices __MINGW_NAME_AW(EnumDisplayDevices)
#define EnumDisplaySettings __MINGW_NAME_AW(EnumDisplaySettings)
#define ExpandEnvironmentStrings __MINGW_NAME_AW(ExpandEnvironmentStrings)
#define FillConsoleOutputCharacter __MINGW_NAME_AW(FillConsoleOutputCharacter)
#define FindFirstFile __MINGW_NAME_AW(FindFirstFile)
#define FindNextFile __MINGW_NAME_AW(FindNextFile)
#define FoldString __MINGW_NAME_AW(FoldString)
#define FormatMessage __MINGW_NAME_AW(FormatMessage)
#define GetComputerNameEx __MINGW_NAME_AW(GetComputerNameEx)
#define GetConsoleTitle __MINGW_NAME_AW(GetConsoleTitle)
#define GetCurrentDirectory __MINGW_NAME_AW(GetCurrentDirectory)
#define GetDiskFreeSpace __MINGW_NAME_AW(GetDiskFreeSpace)
#define GetDiskFreeSpaceEx __MINGW_NAME_AW(GetDiskFreeSpaceEx)
#define GetDriveType __MINGW_NAME_AW(GetDriveType)
#define GetEnvironmentVariable __MINGW_NAME_AW(GetEnvironmentVariable)
#define GetFileAttributes __MINGW_NAME_AW(GetFileAttributes)
#define GetFileAttributesEx __MINGW_NAME_AW(GetFileAttributesEx)
#define GetFileVersionInfo __MINGW_NAME_AW(GetFileVersionInfo)
#define GetFileVersionInfoSize __MINGW_NAME_AW(GetFileVersionInfoSize)
#define GetFinalPathNameByHandle __MINGW_NAME_AW(GetFinalPathNameByHandle)
#define GetFullPathName __MINGW_NAME_AW(GetFullPathName)
#define GetKeyNameText __MINGW_NAME_AW(GetKeyNameText)
#define GetLongPathName __MINGW_NAME_AW(GetLongPathName)
#define GetModuleFileName __MINGW_NAME_AW(GetModuleFileName)
#define GetMessage __MINGW_NAME_AW(GetMessage)
#define GetModuleHandle __MINGW_NAME_AW(GetModuleHandle)
#define GetMonitorInfo __MINGW_NAME_AW(GetMonitorInfo)
#define GetNamedPipeHandleState __MINGW_NAME_AW(GetNamedPipeHandleState)
#define GetProp __MINGW_NAME_AW(GetProp)
#define GetRawInputDeviceInfo __MINGW_NAME_AW(GetRawInputDeviceInfo)
#define GetStringTypeEx __MINGW_NAME_AW(GetStringTypeEx)
#define GetSystemDirectory __MINGW_NAME_AW(GetSystemDirectory)
#define GetTempFileName __MINGW_NAME_AW(GetTempFileName)
#define GetTempPath __MINGW_NAME_AW(GetTempPath)
#define GetUserName __MINGW_NAME_AW(GetUserName)
#define GetVersionEx __MINGW_NAME_AW(GetVersionEx)
#define GetWindowLong __MINGW_NAME_AW(GetWindowLong)
#define GetWindowLongPtr __MINGW_NAME_AW(GetWindowLongPtr)
#define GetWindowsDirectory __MINGW_NAME_AW(GetWindowsDirectory)
#define LoadCursor __MINGW_NAME_AW(LoadCursor)
#define LoadIcon __MINGW_NAME_AW(LoadIcon)
#define LoadImage __MINGW_NAME_AW(LoadImage)
#define LoadLibrary __MINGW_NAME_AW(LoadLibrary)
#define LoadLibraryEx __MINGW_NAME_AW(LoadLibraryEx)
#define LookupPrivilegeValue __MINGW_NAME_AW(LookupPrivilegeValue)
#define MapVirtualKey __MINGW_NAME_AW(MapVirtualKey)
#define MessageBox __MINGW_NAME_AW(MessageBox)
#define MoveFile __MINGW_NAME_AW(MoveFile)
#define MoveFileEx __MINGW_NAME_AW(MoveFileEx)
#define NeedCurrentDirectoryForExePath __MINGW_NAME_AW(NeedCurrentDirectoryForExePath)
#define OpenEvent __MINGW_NAME_AW(OpenEvent)
#define OutputDebugString __MINGW_NAME_AW(OutputDebugString)
#define PeekMessage __MINGW_NAME_AW(PeekMessage)
#define PeekConsoleInput __MINGW_NAME_AW(PeekConsoleInput)
#define PostMessage __MINGW_NAME_AW(PostMessage)
#define ReadConsole __MINGW_NAME_AW(ReadConsole)
#define ReadConsoleInput __MINGW_NAME_AW(ReadConsoleInput)
#define RegConnectRegistry __MINGW_NAME_AW(RegConnectRegistry)
#define RegCreateKey __MINGW_NAME_AW(RegCreateKey)
#define RegCreateKeyEx __MINGW_NAME_AW(RegCreateKeyEx)
#define RegDeleteKey __MINGW_NAME_AW(RegDeleteKey)
#define RegDeleteKeyEx __MINGW_NAME_AW(RegDeleteKeyEx)
#define RegDeleteTree __MINGW_NAME_AW(RegDeleteTree)
#define RegDeleteValue __MINGW_NAME_AW(RegDeleteValue)
#define RegEnumKeyEx __MINGW_NAME_AW(RegEnumKeyEx)
#define RegEnumValue __MINGW_NAME_AW(RegEnumValue)
#define RegGetValue __MINGW_NAME_AW(RegGetValue)
#define RegLoadKey __MINGW_NAME_AW(RegLoadKey)
#define RegOpenKeyEx __MINGW_NAME_AW(RegOpenKeyEx)
#define RegQueryInfoKey __MINGW_NAME_AW(RegQueryInfoKey)
#define RegQueryValueEx __MINGW_NAME_AW(RegQueryValueEx)
#define RegSaveKey __MINGW_NAME_AW(RegSaveKey)
#define RegSetValueEx __MINGW_NAME_AW(RegSetValueEx)
#define RegisterClass __MINGW_NAME_AW(RegisterClass)
#define RegisterEventSource __MINGW_NAME_AW(RegisterEventSource)
#define RemoveDirectory __MINGW_NAME_AW(RemoveDirectory)
#define RemoveProp __MINGW_NAME_AW(RemoveProp)
#define ReportEvent __MINGW_NAME_AW(ReportEvent)
#define ScrollConsoleScreenBuffer __MINGW_NAME_AW(ScrollConsoleScreenBuffer)
#define SearchPath __MINGW_NAME_AW(SearchPath)
#define SendMessage __MINGW_NAME_AW(SendMessage)
#define SetClassLongPtr __MINGW_NAME_AW(SetClassLongPtr)
#define SetConsoleTitle __MINGW_NAME_AW(SetConsoleTitle)
#define SetCurrentDirectory __MINGW_NAME_AW(SetCurrentDirectory)
#define SetEnvironmentVariable __MINGW_NAME_AW(SetEnvironmentVariable)
#define SetFileAttributes __MINGW_NAME_AW(SetFileAttributes)
#define SetProp __MINGW_NAME_AW(SetProp)
#define SetWindowLong __MINGW_NAME_AW(SetWindowLong)
#define SetWindowLongPtr __MINGW_NAME_AW(SetWindowLongPtr)
#define SetWindowText __MINGW_NAME_AW(SetWindowText)
#define UnregisterClass __MINGW_NAME_AW(UnregisterClass)
#define VerQueryValue __MINGW_NAME_AW(VerQueryValue)
#define VerifyVersionInfo __MINGW_NAME_AW(VerifyVersionInfo)
#define WriteConsole __MINGW_NAME_AW(WriteConsole)
#define WriteConsoleInput __MINGW_NAME_AW(WriteConsoleInput)
#define lstrcpy __MINGW_NAME_AW(lstrcpy)
#define lstrlen __MINGW_NAME_AW(lstrlen)
__MINGW_TYPEDEF_AW(MONITORINFOEX)
__MINGW_TYPEDEF_AW(LPMONITORINFOEX)
__MINGW_TYPEDEF_AW(OSVERSIONINFO)
__MINGW_TYPEDEF_AW(POSVERSIONINFO)
__MINGW_TYPEDEF_AW(LPOSVERSIONINFO)
__MINGW_TYPEDEF_AW(OSVERSIONINFOEX)
__MINGW_TYPEDEF_AW(POSVERSIONINFOEX)
__MINGW_TYPEDEF_AW(LPOSVERSIONINFOEX)
__MINGW_TYPEDEF_AW(STARTUPINFO)
__MINGW_TYPEDEF_AW(LPSTARTUPINFO)
__MINGW_TYPEDEF_AW(STARTUPINFOEX)
__MINGW_TYPEDEF_AW(LPSTARTUPINFOEX)
__MINGW_TYPEDEF_AW(WIN32_FIND_DATA)
__MINGW_TYPEDEF_AW(PWIN32_FIND_DATA)
__MINGW_TYPEDEF_AW(LPWIN32_FIND_DATA)
__MINGW_TYPEDEF_AW(WNDCLASS)
__MINGW_TYPEDEF_AW(LPWNDCLASS)

#endif
