// A Windows kernel driver (.sys): the kernel calls DriverEntry with the
// driver's object and its registry path; the driver names its unload
// routine and returns STATUS_SUCCESS.
export type driver_object = struct {
	kind: i16,
	object_size: i16,
	device_object: nullable *opaque,
	flags: u32,
	driver_start: nullable *opaque,
	driver_size: u32,
	driver_section: nullable *opaque,
	driver_extension: nullable *opaque,
	driver_name: [2]u64,
	hardware_database: nullable *opaque,
	fast_io_dispatch: nullable *opaque,
	driver_init: nullable *opaque,
	driver_start_io: nullable *opaque,
	driver_unload: nullable *fn(drv: *driver_object) void,
};

let unloads: u64 = 0;

fn driver_unload(drv: *driver_object) void = {
	unloads += 1;
};

export @symbol("DriverEntry") fn driver_entry(drv: nullable *driver_object,
		registry_path: nullable *opaque) i32 = {
	match (drv) {
	case null => void;
	case let d: *driver_object =>
		d.driver_unload = &driver_unload;
	};
	return 0;
};
