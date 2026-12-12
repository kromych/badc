/* Minimal Windows kernel driver (.sys): the kernel calls DriverEntry with the
   driver's object and its registry path; the driver names its unload routine,
   logs load/unload via DbgPrintEx, and returns STATUS_SUCCESS. */
#pragma subsystem(driver)
#pragma entrypoint(DriverEntry)

#include <stdint.h>

typedef int32_t NTSTATUS;
typedef struct DRIVER_OBJECT DRIVER_OBJECT;
typedef void (*PDRIVER_UNLOAD)(DRIVER_OBJECT *);

#define DPFLTR_IHVDRIVER_ID 77u
#define DPFLTR_INFO_LEVEL   3u

typedef struct UNICODE_STRING {
    uint16_t Length;
    uint16_t MaximumLength;
    uint16_t *Buffer;
} UNICODE_STRING;

struct DRIVER_OBJECT {
    int16_t type;
    int16_t size;
    void *device_object;
    uint32_t flags;
    void *driver_start;
    uint32_t driver_size;
    void *driver_section;
    void *driver_extension;
    UNICODE_STRING driver_name;
    void *hardware_database;
    void *fast_io_dispatch;
    void *driver_init;
    void *driver_start_io;
    PDRIVER_UNLOAD driver_unload;
};

#pragma dylib(ntoskrnl, "ntoskrnl.exe")
#pragma binding(ntoskrnl::DbgPrintEx, "DbgPrintEx")
uint32_t DbgPrintEx(uint32_t ComponentId, uint32_t Level, const char *Format, ...);

static volatile uint64_t g_unloads = 0;

static void driver_unload(DRIVER_OBJECT *drv) {
    g_unloads++;
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
               "badc-min: DriverUnload (drv=%p unloads=%llu)\n",
               drv, (unsigned long long)g_unloads);
}

NTSTATUS DriverEntry(DRIVER_OBJECT *driver_object, UNICODE_STRING *registry_path) {
    DbgPrintEx(DPFLTR_IHVDRIVER_ID, DPFLTR_INFO_LEVEL,
               "badc-min: DriverEntry (drv=%p reg=%wZ)\n",
               driver_object, registry_path);
    if (driver_object) {
        driver_object->driver_unload = driver_unload;
    }
    return 0; /* STATUS_SUCCESS */
}
