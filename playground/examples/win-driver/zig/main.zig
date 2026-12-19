// A Windows kernel driver (.sys): the kernel calls DriverEntry with the
// driver's object and its registry path; the driver names its unload
// routine and returns STATUS_SUCCESS.
const std = @import("std");

// A driver has no process to end and no C library: a failed safety check
// traps.
pub const panic = std.debug.no_panic;

const DriverUnloadFn = *const fn (*DriverObject) callconv(.c) void;

const DriverObject = extern struct {
    type: i16,
    size: i16,
    device_object: ?*anyopaque,
    flags: u32,
    driver_start: ?*anyopaque,
    driver_size: u32,
    driver_section: ?*anyopaque,
    driver_extension: ?*anyopaque,
    driver_name: [2]u64,
    hardware_database: ?*anyopaque,
    fast_io_dispatch: ?*anyopaque,
    driver_init: ?*anyopaque,
    driver_start_io: ?*anyopaque,
    driver_unload: ?DriverUnloadFn,
};

var unloads: u64 = 0;

fn driverUnload(drv: *DriverObject) callconv(.c) void {
    _ = drv;
    unloads += 1;
}

pub export fn DriverEntry(drv: ?*DriverObject, registry_path: ?*anyopaque) i32 {
    _ = registry_path;
    if (drv) |d| d.driver_unload = &driverUnload;
    return 0;
}
