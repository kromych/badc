// mach-o/getsect.h -- the 64-bit section and segment lookups of Darwin's
// runtime. macOS only.

#pragma once

#ifdef __APPLE__
#include <stdint.h>
#include <mach-o/loader.h>

#pragma dylib(libc, "/usr/lib/libSystem.B.dylib")
#pragma binding(libc::getsectbyname,  "_getsectbyname")
#pragma binding(libc::getsectiondata, "_getsectiondata")
#pragma binding(libc::getsegbyname,   "_getsegbyname")
#pragma binding(libc::getsegmentdata, "_getsegmentdata")

// The main executable's section or segment of the given names, or, with
// `mhp`, the image's section or segment contents and their size.
const struct section_64 *getsectbyname(const char *segname, const char *sectname);
uint8_t *getsectiondata(const struct mach_header_64 *mhp, const char *segname,
                        const char *sectname, unsigned long *size);
const struct segment_command_64 *getsegbyname(const char *segname);
uint8_t *getsegmentdata(const struct mach_header_64 *mhp, const char *segname,
                        unsigned long *size);
#endif
