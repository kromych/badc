/* MSVC directory-management (<direct.h>): underscored POSIX-shaped
** calls over msvcrt. */
#pragma once

#ifdef _WIN32

#include <__badc_wdirect.h>

#pragma dylib(msvcrt, "msvcrt.dll")
#pragma binding(msvcrt::_mkdir,  "_mkdir")
#pragma binding(msvcrt::_rmdir,  "_rmdir")
#pragma binding(msvcrt::_chdir,  "_chdir")
#pragma binding(msvcrt::_getcwd, "_getcwd")
#pragma binding(msvcrt::_getdrive, "_getdrive")
#pragma binding(msvcrt::mkdir,   "_mkdir")
#pragma binding(msvcrt::rmdir,   "_rmdir")
#pragma binding(msvcrt::chdir,   "_chdir")
#pragma binding(msvcrt::getcwd,  "_getcwd")

int   _mkdir(const char *path);
int   _rmdir(const char *path);
int   _chdir(const char *path);
char *_getcwd(char *buf, int size);
int   _getdrive(void);
int   mkdir(const char *path);
int   rmdir(const char *path);
int   chdir(const char *path);
char *getcwd(char *buf, int size);

#endif
