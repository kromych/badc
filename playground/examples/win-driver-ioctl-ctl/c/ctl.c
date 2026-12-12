/* User-mode Win32 IOCTL Control Program (.exe) for "IOCTL Device Driver (.sys)".
 *
 * Opens `\\.\BadcIoctl` with CreateFileA and exchanges METHOD_BUFFERED IOCTLs
 * defined in `ioctl_shared.h`:
 *   1. IOCTL_BADC_GET_INFO    : reads driver version and statistics
 *   2. IOCTL_BADC_ECHO_XOR    : sends a message twice to demonstrate kernel-mode
 *                               XOR encoding and round-trip decoding
 *   3. IOCTL_BADC_RESET_STATS : resets counters when invoked with `--reset`
 *
 * Usage on Windows (after starting the driver via `sc start`):
 *   badc_ioctl_ctl.exe [message]
 *   badc_ioctl_ctl.exe --reset */

#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <windows.h>
#include "ioctl_shared.h"

static void print_hex(const uint8_t *buf, uint32_t len) {
    for (uint32_t i = 0; i < len; i++) {
        printf("%02x%s", buf[i], (i + 1 < len) ? " " : "");
    }
    putchar('\n');
}

static int query_info(HANDLE hDev) {
    BADC_DRIVER_INFO info;
    DWORD returned = 0;
    memset(&info, 0, sizeof(info));
    if (!DeviceIoControl(hDev, IOCTL_BADC_GET_INFO, NULL, 0,
                         &info, (DWORD)sizeof(info), &returned, NULL)) {
        fprintf(stderr, "IOCTL_BADC_GET_INFO failed (err=%lu)\n",
                (unsigned long)GetLastError());
        return 1;
    }
    printf("Driver v%u.%u  ioctls=%llu  bytes=%llu\n",
           info.version >> 16, info.version & 0xFFFFu,
           (unsigned long long)info.ioctl_count,
           (unsigned long long)info.bytes_transformed);
    return 0;
}

static int send_xor(HANDLE hDev, uint8_t key, const uint8_t *in, uint32_t len,
                    BADC_ECHO_RESPONSE *out) {
    BADC_ECHO_REQUEST req;
    DWORD returned = 0;
    memset(&req, 0, sizeof(req));
    req.key = key;
    req.length = (len > BADC_MAX_PAYLOAD) ? BADC_MAX_PAYLOAD : len;
    memcpy(req.data, in, req.length);
    memset(out, 0, sizeof(*out));
    if (!DeviceIoControl(hDev, IOCTL_BADC_ECHO_XOR,
                         &req, (DWORD)sizeof(req),
                         out, (DWORD)sizeof(*out), &returned, NULL)) {
        fprintf(stderr, "IOCTL_BADC_ECHO_XOR failed (err=%lu)\n",
                (unsigned long)GetLastError());
        return 1;
    }
    return 0;
}

int main(int argc, char **argv) {
    HANDLE hDev = CreateFileA(
        BADC_WIN32_DEVICE_NAME,
        GENERIC_READ | GENERIC_WRITE,
        0,
        NULL,
        OPEN_EXISTING,
        FILE_ATTRIBUTE_NORMAL,
        NULL);
    if (hDev == INVALID_HANDLE_VALUE) {
        fprintf(stderr, "Failed to open %s (err=%lu). Is the IOCTL driver started?\n",
                BADC_WIN32_DEVICE_NAME, (unsigned long)GetLastError());
        return 1;
    }

    if (argc > 1 && strcmp(argv[1], "--reset") == 0) {
        DWORD returned = 0;
        if (!DeviceIoControl(hDev, IOCTL_BADC_RESET_STATS, NULL, 0, NULL, 0, &returned, NULL)) {
            fprintf(stderr, "IOCTL_BADC_RESET_STATS failed (err=%lu)\n",
                    (unsigned long)GetLastError());
            CloseHandle(hDev);
            return 1;
        }
        printf("Driver statistics reset.\n");
        query_info(hDev);
        CloseHandle(hDev);
        return 0;
    }

    const char *msg = (argc > 1) ? argv[1] : "Hello from user mode via badc!";
    uint32_t len = (uint32_t)strlen(msg);
    if (len > BADC_MAX_PAYLOAD) len = BADC_MAX_PAYLOAD;

    query_info(hDev);

    const uint8_t key = 0x5Au;
    BADC_ECHO_RESPONSE encoded, decoded;
    if (send_xor(hDev, key, (const uint8_t *)msg, len, &encoded) != 0) {
        CloseHandle(hDev);
        return 1;
    }
    printf("Encoded (#%u, key=0x%02x): ", encoded.sequence, key);
    print_hex(encoded.data, encoded.length);

    if (send_xor(hDev, key, encoded.data, encoded.length, &decoded) != 0) {
        CloseHandle(hDev);
        return 1;
    }
    printf("Decoded (#%u): %.*s\n", decoded.sequence, (int)decoded.length, (const char *)decoded.data);

    query_info(hDev);
    CloseHandle(hDev);
    return 0;
}
