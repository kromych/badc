/* A Windows kernel driver (.sys): the kernel calls DriverEntry with the
   driver's object and its registry path; the driver names its unload
   routine and returns STATUS_SUCCESS. */
#include <stdint.h>

typedef int32_t NTSTATUS;
typedef struct DRIVER_OBJECT DRIVER_OBJECT;
typedef void (*PDRIVER_UNLOAD)(DRIVER_OBJECT *);

struct DRIVER_OBJECT {
    int16_t type;
    int16_t size;
    void *device_object;
    uint32_t flags;
    void *driver_start;
    uint32_t driver_size;
    void *driver_section;
    void *driver_extension;
    uint64_t driver_name[2];
    void *hardware_database;
    void *fast_io_dispatch;
    void *driver_init;
    void *driver_start_io;
    PDRIVER_UNLOAD driver_unload;
};

static volatile uint64_t g_unloads = 0;

static void driver_unload(DRIVER_OBJECT *drv) {
    (void)drv;
    g_unloads++;
}

NTSTATUS DriverEntry(DRIVER_OBJECT *driver_object, void *registry_path) {
    (void)registry_path;
    if (driver_object) {
        driver_object->driver_unload = driver_unload;
    }
    return 0; /* STATUS_SUCCESS */
}
