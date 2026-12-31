//! A Windows GUI application, which shows a message box through user32.dll.
//! `windows_subsystem` makes a program without a console window.
#![windows_subsystem = "windows"]

use std::ffi::c_void;
use std::ptr::null_mut;

const MB_ICONINFORMATION: u32 = 0x40;

#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(owner: *mut c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
}

/// The text in UTF-16, with a zero at its end.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn main() {
    let (text, caption) = (wide("Hello from Rust!"), wide("badc GUI"));
    unsafe { MessageBoxW(null_mut(), text.as_ptr(), caption.as_ptr(), MB_ICONINFORMATION) };
}
