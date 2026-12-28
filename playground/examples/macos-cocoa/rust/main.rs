//! A Cocoa window, 480 x 240; the program ends when it is closed. objc.rs loads
//! the Objective-C runtime and AppKit, whose methods are called by messages.

mod objc;

use objc::{Bool, Id, Objc, Sel, YES};
use std::process::ExitCode;
use std::ptr::null_mut;

const TITLED: usize = 1;
const CLOSABLE: usize = 2;
const RESIZABLE: usize = 8;
const BACKING_BUFFERED: usize = 2;

extern "C" fn should_terminate(_this: Id, _message: Sel, _sender: Id) -> Bool {
    YES
}

/// A class with the one method that an application asks when its last window is closed.
unsafe fn make_delegate(o: &Objc) -> Id {
    unsafe {
        let class = (o.allocate_class_pair)(o.class(c"NSObject"), c"BadcAppDelegate".as_ptr(), 0);
        let message = o.sel(c"applicationShouldTerminateAfterLastWindowClosed:");
        (o.add_method)(class, message, should_terminate, c"B@:@".as_ptr());
        (o.register_class_pair)(class);
        (o.send)((o.send)(class, o.sel(c"alloc")), o.sel(c"init"))
    }
}

fn run() -> Result<(), &'static str> {
    let o = Objc::load().ok_or("AppKit or libobjc does not load")?;
    unsafe {
        let app = (o.send)(o.class(c"NSApplication"), o.sel(c"sharedApplication"));
        (o.send_number)(app, o.sel(c"setActivationPolicy:"), 0);
        (o.send_object)(app, o.sel(c"setDelegate:"), make_delegate(&o));

        let window = (o.send_rect)(
            (o.send)(o.class(c"NSWindow"), o.sel(c"alloc")),
            o.sel(c"initWithContentRect:styleMask:backing:defer:"),
            100.0,
            100.0,
            480.0,
            240.0,
            TITLED | CLOSABLE | RESIZABLE,
            BACKING_BUFFERED,
            false,
        );
        if window.is_null() {
            return Err("NSWindow did not initialize");
        }
        let title = c"badc Cocoa hello".as_ptr().cast_mut().cast();
        let title = (o.send_object)(o.class(c"NSString"), o.sel(c"stringWithUTF8String:"), title);
        (o.send_object)(window, o.sel(c"setTitle:"), title);
        (o.send_object)(window, o.sel(c"makeKeyAndOrderFront:"), null_mut());
        (o.send_number)(app, o.sel(c"activateIgnoringOtherApps:"), 1);
        (o.send)(app, o.sel(c"run"));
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
