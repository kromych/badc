//! A UEFI application: the firmware calls `efi_main` with the handle of the image
//! and the system table, and the program prints through the `OutputString` of
//! the console, which takes UTF-16.
#![no_std]
#![no_main]

use core::ffi::c_void;

#[repr(C)]
struct TextOutput {
    reset: extern "efiapi" fn(&TextOutput, bool) -> usize,
    output_string: unsafe extern "efiapi" fn(&TextOutput, *const u16) -> usize,
}

#[repr(C)]
struct TableHeader {
    signature: u64,
    revision: u32,
    size: u32,
    crc32: u32,
    reserved: u32,
}

#[repr(C)]
struct SystemTable<'a> {
    header: TableHeader,
    firmware_vendor: *const u16,
    firmware_revision: u32,
    console_in_handle: *mut c_void,
    console_in: *mut c_void,
    console_out_handle: *mut c_void,
    console_out: &'a TextOutput,
}

/// A text in ASCII as UTF-16, with zeros behind it.
const fn utf16<const N: usize>(text: &str) -> [u16; N] {
    let mut wide = [0; N];
    let mut i = 0;
    while i < text.len() {
        wide[i] = text.as_bytes()[i] as u16;
        i += 1;
    }
    wide
}

static HELLO: [u16; 19] = utf16("Hello from Rust!\r\n");

#[unsafe(no_mangle)]
extern "efiapi" fn efi_main(_image: *mut c_void, system: &SystemTable) -> usize {
    let console = system.console_out;
    unsafe { (console.output_string)(console, HELLO.as_ptr()) }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
