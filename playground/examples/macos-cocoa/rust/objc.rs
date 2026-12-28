//! The Objective-C runtime and AppKit are not there to link against in the
//! browser, so the program opens them with `dlopen` and takes the functions of
//! the runtime from `dlsym`.

use std::ffi::{CStr, c_char, c_int, c_void};

unsafe extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
}
const RTLD_NOW: c_int = 2;

pub type Id = *mut c_void;
pub type Sel = *const c_void;
pub type Bool = bool;
pub const YES: Bool = true;
pub type Method = extern "C" fn(Id, Sel, Id) -> Bool;

/// The functions of the runtime. `objc_msgSend` is there once for each kind of message, since
/// its arguments are passed as those of the method.
pub struct Objc {
    get_class: unsafe extern "C" fn(*const c_char) -> Id,
    register_name: unsafe extern "C" fn(*const c_char) -> Sel,
    pub allocate_class_pair: unsafe extern "C" fn(Id, *const c_char, usize) -> Id,
    pub register_class_pair: unsafe extern "C" fn(Id),
    pub add_method: unsafe extern "C" fn(Id, Sel, Method, *const c_char) -> Bool,
    pub send: unsafe extern "C" fn(Id, Sel) -> Id,
    pub send_object: unsafe extern "C" fn(Id, Sel, Id) -> Id,
    pub send_number: unsafe extern "C" fn(Id, Sel, isize) -> Id,
    pub send_rect: unsafe extern "C" fn(Id, Sel, f64, f64, f64, f64, usize, usize, Bool) -> Id,
}

impl Objc {
    /// `None` if a library or a function is missing.
    pub fn load() -> Option<Self> {
        let open = |path: &CStr| {
            let library = unsafe { dlopen(path.as_ptr(), RTLD_NOW) };
            (!library.is_null()).then_some(library)
        };
        open(c"/System/Library/Frameworks/AppKit.framework/AppKit")?;
        let library = open(c"/usr/lib/libobjc.A.dylib")?;
        let function = |name: &CStr| {
            let function = unsafe { dlsym(library, name.as_ptr()) };
            (!function.is_null()).then_some(function)
        };
        let send = function(c"objc_msgSend")?;
        use std::mem::transmute;
        unsafe {
            Some(Self {
                get_class: transmute(function(c"objc_getClass")?),
                register_name: transmute(function(c"sel_registerName")?),
                allocate_class_pair: transmute(function(c"objc_allocateClassPair")?),
                register_class_pair: transmute(function(c"objc_registerClassPair")?),
                add_method: transmute(function(c"class_addMethod")?),
                send: transmute(send),
                send_object: transmute(send),
                send_number: transmute(send),
                send_rect: transmute(send),
            })
        }
    }

    pub fn class(&self, name: &CStr) -> Id {
        unsafe { (self.get_class)(name.as_ptr()) }
    }

    pub fn sel(&self, name: &CStr) -> Sel {
        unsafe { (self.register_name)(name.as_ptr()) }
    }
}
