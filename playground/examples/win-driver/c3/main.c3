// A Windows kernel driver (.sys): the kernel calls DriverEntry with the
// driver's object and its registry path; the driver names its unload
// routine and returns STATUS_SUCCESS.
module driver;

alias DriverUnload = fn void(DriverObject* drv);

struct DriverObject
{
    short type;
    short size;
    void* device_object;
    uint flags;
    void* driver_start;
    uint driver_size;
    void* driver_section;
    void* driver_extension;
    ulong[2] driver_name;
    void* hardware_database;
    void* fast_io_dispatch;
    void* driver_init;
    void* driver_start_io;
    DriverUnload driver_unload;
}

ulong unloads;

fn void driver_unload(DriverObject* drv)
{
    unloads++;
}

fn int driver_entry(DriverObject* drv, void* registry_path) @export("DriverEntry")
{
    if (drv) drv.driver_unload = &driver_unload;
    return 0;
}
