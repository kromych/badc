// The Objective-C runtime, loaded at run time with AppKit: the program
// opens both with the C library's dlopen and takes each runtime function
// from dlsym. AppKit's classes reach the program only through messages, so
// loading AppKit is all it takes.
extern "c" fn dlopen(path: [*:0]const u8, mode: c_int) ?*anyopaque;
extern "c" fn dlsym(handle: *anyopaque, name: [*:0]const u8) ?*anyopaque;

const RTLD_NOW: c_int = 2;

pub const GetClassFn = *const fn ([*:0]const u8) callconv(.c) ?*anyopaque;
pub const SelFn = *const fn ([*:0]const u8) callconv(.c) ?*anyopaque;
pub const MsgFn = *const fn (?*anyopaque, ?*anyopaque) callconv(.c) ?*anyopaque;
pub const MsgPtrFn = *const fn (?*anyopaque, ?*anyopaque, ?*anyopaque) callconv(.c) ?*anyopaque;
pub const MsgIntFn = *const fn (?*anyopaque, ?*anyopaque, isize) callconv(.c) ?*anyopaque;
pub const MsgRectFn = *const fn (?*anyopaque, ?*anyopaque, f64, f64, f64, f64, usize, usize, bool) callconv(.c) ?*anyopaque;
pub const AllocateClassPairFn = *const fn (?*anyopaque, [*:0]const u8, usize) callconv(.c) ?*anyopaque;
pub const RegisterClassPairFn = *const fn (?*anyopaque) callconv(.c) void;
pub const AddMethodFn = *const fn (?*anyopaque, ?*anyopaque, *const anyopaque, [*:0]const u8) callconv(.c) bool;

pub const Objc = struct {
    get_class: GetClassFn,
    sel: SelFn,
    msg: MsgFn,
    msg_ptr: MsgPtrFn,
    msg_int: MsgIntFn,
    msg_rect: MsgRectFn,
    allocate_class_pair: AllocateClassPairFn,
    register_class_pair: RegisterClassPairFn,
    add_method: AddMethodFn,
};

fn loadSym(comptime T: type, lib: *anyopaque, name: [*:0]const u8) ?T {
    const p = dlsym(lib, name) orelse return null;
    return @ptrCast(@alignCast(p));
}

pub fn load(o: *Objc) bool {
    if (dlopen("/System/Library/Frameworks/AppKit.framework/AppKit", RTLD_NOW) == null) return false;
    const lib = dlopen("/usr/lib/libobjc.A.dylib", RTLD_NOW) orelse return false;
    const send = dlsym(lib, "objc_msgSend") orelse return false;
    o.get_class = loadSym(GetClassFn, lib, "objc_getClass") orelse return false;
    o.sel = loadSym(SelFn, lib, "sel_registerName") orelse return false;
    o.msg = @ptrCast(@alignCast(send));
    o.msg_ptr = @ptrCast(@alignCast(send));
    o.msg_int = @ptrCast(@alignCast(send));
    o.msg_rect = @ptrCast(@alignCast(send));
    o.allocate_class_pair = loadSym(AllocateClassPairFn, lib, "objc_allocateClassPair") orelse return false;
    o.register_class_pair = loadSym(RegisterClassPairFn, lib, "objc_registerClassPair") orelse return false;
    o.add_method = loadSym(AddMethodFn, lib, "class_addMethod") orelse return false;
    return true;
}
