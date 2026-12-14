// mach-o/dyld.h -- the subset of Darwin's dynamic-loader surface badc
// programs reach for. macOS only.

#pragma once

#ifdef __APPLE__
#include <stdint.h>
#include <mach-o/loader.h>

#pragma dylib(libc, "/usr/lib/libSystem.B.dylib")
#pragma binding(libc::_NSGetExecutablePath, "__NSGetExecutablePath")
#pragma binding(libc::_dyld_image_count, "__dyld_image_count")
#pragma binding(libc::_dyld_get_image_header, "__dyld_get_image_header")
#pragma binding(libc::_dyld_get_image_vmaddr_slide, "__dyld_get_image_vmaddr_slide")
#pragma binding(libc::_dyld_get_image_name, "__dyld_get_image_name")

// Copy the executable's path into `buf`. On entry `*bufsize` is the
// buffer size; on a too-small buffer it is set to the required size and
// the call returns -1, otherwise 0.
int _NSGetExecutablePath(char *buf, uint32_t *bufsize);

// The loaded images, indexed below _dyld_image_count(): each one's Mach-O
// header, the slide applied to its addresses, and its path.
uint32_t _dyld_image_count(void);
const struct mach_header *_dyld_get_image_header(uint32_t image_index);
intptr_t _dyld_get_image_vmaddr_slide(uint32_t image_index);
const char *_dyld_get_image_name(uint32_t image_index);
#endif
