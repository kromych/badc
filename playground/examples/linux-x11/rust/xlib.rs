//! libX11 is not there to link against in the browser, so the program opens it
//! with `dlopen` and takes each function that it calls from `dlsym`.

use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};

unsafe extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
}
const RTLD_NOW: c_int = 2;

pub type Display = *mut c_void;
pub type Gc = *mut c_void;
type Window = c_ulong;

/// An `XEvent`: a union of 192 bytes, of which all members begin with the type.
#[repr(C, align(8))]
pub struct Event {
    pub kind: c_int,
    others: [u8; 188],
}

impl Event {
    pub fn new() -> Self {
        Self { kind: 0, others: [0; 188] }
    }
}

macro_rules! xlib {
    ($($name:ident = $symbol:literal: ($($arg:ty),*) -> $ret:ty;)*) => {
        pub struct Xlib {
            $(pub $name: unsafe extern "C" fn($($arg),*) -> $ret,)*
        }

        impl Xlib {
            /// `None` if there is no library, or a function is missing.
            pub fn load() -> Option<Self> {
                let library = unsafe { dlopen(c"libX11.so.6".as_ptr(), RTLD_NOW) };
                if library.is_null() {
                    return None;
                }
                Some(Self {
                    $($name: unsafe {
                        let function = dlsym(library, $symbol.as_ptr());
                        if function.is_null() {
                            return None;
                        }
                        std::mem::transmute(function)
                    },)*
                })
            }
        }
    };
}

xlib! {
    open_display = c"XOpenDisplay": (*const c_char) -> Display;
    close_display = c"XCloseDisplay": (Display) -> c_int;
    default_screen = c"XDefaultScreen": (Display) -> c_int;
    root_window = c"XRootWindow": (Display, c_int) -> Window;
    black_pixel = c"XBlackPixel": (Display, c_int) -> c_ulong;
    white_pixel = c"XWhitePixel": (Display, c_int) -> c_ulong;
    create_simple_window = c"XCreateSimpleWindow":
        (Display, Window, c_int, c_int, c_uint, c_uint, c_uint, c_ulong, c_ulong) -> Window;
    select_input = c"XSelectInput": (Display, Window, c_long) -> c_int;
    store_name = c"XStoreName": (Display, Window, *const c_char) -> c_int;
    map_window = c"XMapWindow": (Display, Window) -> c_int;
    default_gc = c"XDefaultGC": (Display, c_int) -> Gc;
    draw_string = c"XDrawString":
        (Display, Window, Gc, c_int, c_int, *const c_char, c_int) -> c_int;
    next_event = c"XNextEvent": (Display, *mut Event) -> c_int;
}
