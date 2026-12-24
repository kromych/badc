// __badc_crt.h -- on Windows, the assembler name a bundled header gives a
// function that libc/lib defines and a C runtime DLL exports, so that the
// header's callers take libc/lib's definition. The source defines the plain
// name as a weak alias, which answers a program that declares the function
// itself when no library on the line exports it.

#pragma once

#ifdef _WIN32
#define __BADC_CRT(name) __asm__("__c5_" #name)
#else
#define __BADC_CRT(name)
#endif
