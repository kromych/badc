//! A window of X11, 480 x 240, that shows a greeting and closes on a key press.
//! xlib.rs loads libX11 when the program runs.

mod xlib;

use std::process::ExitCode;
use std::ptr::null;
use xlib::{Event, Xlib};

const KEY_PRESS_MASK: i64 = 1 << 0;
const EXPOSURE_MASK: i64 = 1 << 15;
const KEY_PRESS: i32 = 2;
const EXPOSE: i32 = 12;

/// Shows the window. The error says what is missing.
fn run() -> Result<(), &'static str> {
    let x = Xlib::load().ok_or("libX11.so.6 is not installed")?;
    let text = "Hello from Rust!";
    unsafe {
        let display = (x.open_display)(null());
        if display.is_null() {
            return Err("cannot connect to $DISPLAY");
        }
        let screen = (x.default_screen)(display);
        let (root, gc) = ((x.root_window)(display, screen), (x.default_gc)(display, screen));
        let (black, white) = ((x.black_pixel)(display, screen), (x.white_pixel)(display, screen));
        let window =
            (x.create_simple_window)(display, root, 100, 100, 480, 240, 1, black, white);
        (x.select_input)(display, window, EXPOSURE_MASK | KEY_PRESS_MASK);
        (x.store_name)(display, window, c"badc X11 hello".as_ptr());
        (x.map_window)(display, window);

        let mut event = Event::new();
        loop {
            (x.next_event)(display, &mut event);
            match event.kind {
                EXPOSE => {
                    let (at, len) = (text.as_ptr().cast(), text.len() as i32);
                    (x.draw_string)(display, window, gc, 24, 32, at, len);
                }
                KEY_PRESS => break,
                _ => {}
            }
        }
        (x.close_display)(display);
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            println!("{message}");
            ExitCode::FAILURE
        }
    }
}
