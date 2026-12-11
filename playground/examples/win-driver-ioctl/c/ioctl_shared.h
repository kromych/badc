/* Shared IOCTL protocol between IOCTL Device Driver (.sys) and
 * IOCTL Control Program (.exe). Both examples include this exact header. */
#ifndef BADC_IOCTL_SHARED_H
#define BADC_IOCTL_SHARED_H

#include <stdint.h>

#define BADC_NT_DEVICE_NAME    L"\\Device\\BadcIoctl"
#define BADC_DOS_SYMLINK_NAME  L"\\DosDevices\\BadcIoctl"
#define BADC_WIN32_DEVICE_NAME "\\\\.\\BadcIoctl"

#define BADC_DEVICE_TYPE       0x00008000u
#define BADC_METHOD_BUFFERED   0u
#define BADC_FILE_READ_ACCESS  1u
#define BADC_FILE_WRITE_ACCESS 2u

#define BADC_CTL_CODE(dev, fn, method, access) \
    (((uint32_t)(dev) << 16) | ((uint32_t)(access) << 14) | ((uint32_t)(fn) << 2) | (uint32_t)(method))

/* Query driver version and accumulated IOCTL statistics. */
#define IOCTL_BADC_GET_INFO \
    BADC_CTL_CODE(BADC_DEVICE_TYPE, 0x800u, BADC_METHOD_BUFFERED, BADC_FILE_READ_ACCESS)

/* Transform a payload in kernel mode by XORing every byte with `key`. */
#define IOCTL_BADC_ECHO_XOR \
    BADC_CTL_CODE(BADC_DEVICE_TYPE, 0x801u, BADC_METHOD_BUFFERED, \
                  BADC_FILE_READ_ACCESS | BADC_FILE_WRITE_ACCESS)

/* Reset request and byte counters inside the driver. */
#define IOCTL_BADC_RESET_STATS \
    BADC_CTL_CODE(BADC_DEVICE_TYPE, 0x802u, BADC_METHOD_BUFFERED, BADC_FILE_WRITE_ACCESS)

#define BADC_DRIVER_VERSION    0x00010000u /* 1.0 */
#define BADC_MAX_PAYLOAD       64u

typedef struct _BADC_DRIVER_INFO {
    uint32_t version;
    uint32_t reserved;
    uint64_t ioctl_count;
    uint64_t bytes_transformed;
} BADC_DRIVER_INFO;

typedef struct _BADC_ECHO_REQUEST {
    uint8_t  key;
    uint8_t  reserved[3];
    uint32_t length;
    uint8_t  data[BADC_MAX_PAYLOAD];
} BADC_ECHO_REQUEST;

typedef struct _BADC_ECHO_RESPONSE {
    uint32_t length;
    uint32_t sequence;
    uint8_t  data[BADC_MAX_PAYLOAD];
} BADC_ECHO_RESPONSE;

#endif /* BADC_IOCTL_SHARED_H */
