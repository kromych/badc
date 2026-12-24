// windows.h -- the Win32 surface (<__badc_windows.h>) and, on x86-64
// outside --msvc, the x86 intrinsics: mingw-w64's winnt.h includes
// <x86intrin.h> there; the SDK's does not.

#pragma once

#include <__badc_windows.h>

#if defined(_WIN32) && defined(__x86_64__) && !defined(_MSC_VER) && !defined(RC_INVOKED)
#include <x86intrin.h>
#endif
