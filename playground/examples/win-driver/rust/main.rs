//! A Windows kernel driver (.sys): the kernel calls `DriverEntry` with the object
//! of the driver and its registry path. The driver names the function that the
//! kernel calls before it unloads the driver, and returns STATUS_SUCCESS.
#![no_std]
#![no_main]

use core::ffi::c_void;
use core::sync::atomic::{AtomicU64, Ordering};

const STATUS_SUCCESS: i32 = 0;

#[repr(C)]
struct UnicodeString {
    length: u16,
    maximum_length: u16,
    buffer: *mut u16,
}

/// What wdm.h calls `DRIVER_OBJECT`, up to the member that this driver sets.
#[repr(C)]
struct DriverObject {
    kind: i16,
    size: i16,
    device_object: *mut c_void,
    flags: u32,
    driver_start: *mut c_void,
    driver_size: u32,
    driver_section: *mut c_void,
    driver_extension: *mut c_void,
    driver_name: UnicodeString,
    hardware_database: *mut UnicodeString,
    fast_io_dispatch: *mut c_void,
    driver_init: *mut c_void,
    driver_start_io: *mut c_void,
    driver_unload: Option<extern "system" fn(&mut DriverObject)>,
}

static UNLOADS: AtomicU64 = AtomicU64::new(0);

extern "system" fn unload(_: &mut DriverObject) {
    UNLOADS.fetch_add(1, Ordering::Relaxed);
}

#[unsafe(no_mangle)]
extern "system" fn DriverEntry(driver: &mut DriverObject, _registry_path: &UnicodeString) -> i32 {
    driver.driver_unload = Some(unload);
    STATUS_SUCCESS
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
