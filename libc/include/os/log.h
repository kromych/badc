// os/log.h -- unified logging. As the SDK's macros do, a call puts its
// format in __TEXT,__oslogstring, where the log reader finds it, lays
// the arguments out with __builtin_os_log_format, and names the calling
// image by its Mach-O header, `__dso_handle`. Under --jit the format is
// in no image file, and `log show` prints `<compose failure>` for the
// message. macOS only.

#pragma once

#ifdef __APPLE__
#include <stdbool.h>
#include <stdint.h>

typedef struct os_log_s *os_log_t;
typedef uint8_t os_log_type_t;

#define OS_LOG_TYPE_DEFAULT 0x00
#define OS_LOG_TYPE_INFO 0x01
#define OS_LOG_TYPE_DEBUG 0x02
#define OS_LOG_TYPE_ERROR 0x10
#define OS_LOG_TYPE_FAULT 0x11

#pragma dylib(libc, "/usr/lib/libSystem.B.dylib")
#pragma binding(libc::os_log_create, "_os_log_create")
#pragma binding(libc::os_log_type_enabled, "_os_log_type_enabled")
#pragma binding(libc::_os_log_impl, "__os_log_impl")
#pragma binding(libc::_os_log_debug_impl, "__os_log_debug_impl")
#pragma binding(libc::_os_log_error_impl, "__os_log_error_impl")
#pragma binding(libc::_os_log_fault_impl, "__os_log_fault_impl")
#pragma binding(libc::_os_log_internal, "__os_log_internal")
#pragma binding(data libc::_os_log_default, "__os_log_default")
#pragma binding(data libc::_os_log_disabled, "__os_log_disabled")

extern struct os_log_s _os_log_default;
extern struct os_log_s _os_log_disabled;
#define OS_LOG_DEFAULT (&_os_log_default)
#define OS_LOG_DISABLED (&_os_log_disabled)

struct mach_header;
extern struct mach_header __dso_handle;

os_log_t os_log_create(const char *subsystem, const char *category);
bool os_log_type_enabled(os_log_t oslog, os_log_type_t type);
void _os_log_impl(void *dso, os_log_t log, os_log_type_t type, const char *format,
                  uint8_t *buf, uint32_t size);
void _os_log_debug_impl(void *dso, os_log_t log, os_log_type_t type, const char *format,
                        uint8_t *buf, uint32_t size);
void _os_log_error_impl(void *dso, os_log_t log, os_log_type_t type, const char *format,
                        uint8_t *buf, uint32_t size);
void _os_log_fault_impl(void *dso, os_log_t log, os_log_type_t type, const char *format,
                        uint8_t *buf, uint32_t size);
void _os_log_internal(void *dso, os_log_t log, os_log_type_t type, const char *message, ...);

#define os_log_info_enabled(log) os_log_type_enabled(log, OS_LOG_TYPE_INFO)
#define os_log_debug_enabled(log) os_log_type_enabled(log, OS_LOG_TYPE_DEBUG)

// A call of `fun` for a format string literal, when `type` is enabled.
#define __os_log_call(fun, log, type, format, ...) __extension__({                  \
    os_log_t _log_tmp = (log);                                                     \
    os_log_type_t _type_tmp = (type);                                              \
    if (os_log_type_enabled(_log_tmp, _type_tmp)) {                                \
        __attribute__((section("__TEXT,__oslogstring,cstring_literals")))          \
        static const char _os_fmt_str[] = format;                                  \
        uint8_t _Alignas(16)                                                       \
            _os_fmt_buf[__builtin_os_log_format_buffer_size(format, ##__VA_ARGS__)]; \
        fun(&__dso_handle, _log_tmp, _type_tmp, _os_fmt_str,                       \
            (uint8_t *)__builtin_os_log_format(_os_fmt_buf, format, ##__VA_ARGS__), \
            (uint32_t)sizeof(_os_fmt_buf));                                        \
    }                                                                              \
})

#define os_log_with_type(log, type, format, ...) \
    __os_log_call(_os_log_impl, log, type, format, ##__VA_ARGS__)
#define os_log(log, format, ...) \
    __os_log_call(_os_log_impl, log, OS_LOG_TYPE_DEFAULT, format, ##__VA_ARGS__)
#define os_log_info(log, format, ...) \
    __os_log_call(_os_log_impl, log, OS_LOG_TYPE_INFO, format, ##__VA_ARGS__)
#define os_log_debug(log, format, ...) \
    __os_log_call(_os_log_debug_impl, log, OS_LOG_TYPE_DEBUG, format, ##__VA_ARGS__)
#define os_log_error(log, format, ...) \
    __os_log_call(_os_log_error_impl, log, OS_LOG_TYPE_ERROR, format, ##__VA_ARGS__)
#define os_log_fault(log, format, ...) \
    __os_log_call(_os_log_fault_impl, log, OS_LOG_TYPE_FAULT, format, ##__VA_ARGS__)
#endif
