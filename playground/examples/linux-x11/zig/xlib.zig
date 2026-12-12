// libX11, loaded at run time: there is no libX11 to link against in the
// browser, so the program opens libX11.so.6 with the C library's dlopen and
// takes each function it calls from dlsym, as a pointer of its type.
extern "c" fn dlopen(path: [*:0]const u8, mode: c_int) ?*anyopaque;
extern "c" fn dlsym(handle: *anyopaque, name: [*:0]const u8) ?*anyopaque;

const RTLD_NOW: c_int = 2;

pub const OpenDisplayFn = *const fn (?[*:0]const u8) callconv(.c) ?*anyopaque;
pub const DisplayFn = *const fn (*anyopaque) callconv(.c) c_int;
pub const ScreenValueFn = *const fn (*anyopaque, c_int) callconv(.c) c_ulong;
pub const CreateSimpleWindowFn = *const fn (
    *anyopaque,
    c_ulong,
    c_int,
    c_int,
    c_uint,
    c_uint,
    c_uint,
    c_ulong,
    c_ulong,
) callconv(.c) c_ulong;
pub const SelectInputFn = *const fn (*anyopaque, c_ulong, c_long) callconv(.c) c_int;
pub const StoreNameFn = *const fn (*anyopaque, c_ulong, [*:0]const u8) callconv(.c) c_int;
pub const WindowFn = *const fn (*anyopaque, c_ulong) callconv(.c) c_int;
pub const DefaultGcFn = *const fn (*anyopaque, c_int) callconv(.c) *anyopaque;
pub const DrawStringFn = *const fn (*anyopaque, c_ulong, *anyopaque, c_int, c_int, [*]const u8, c_int) callconv(.c) c_int;
pub const NextEventFn = *const fn (*anyopaque, *anyopaque) callconv(.c) c_int;

pub const Xlib = struct {
    open_display: OpenDisplayFn,
    close_display: DisplayFn,
    default_screen: DisplayFn,
    root_window: ScreenValueFn,
    black_pixel: ScreenValueFn,
    white_pixel: ScreenValueFn,
    create_simple_window: CreateSimpleWindowFn,
    select_input: SelectInputFn,
    store_name: StoreNameFn,
    map_window: WindowFn,
    default_gc: DefaultGcFn,
    draw_string: DrawStringFn,
    next_event: NextEventFn,
};

fn loadSym(comptime T: type, lib: *anyopaque, name: [*:0]const u8) ?T {
    const p = dlsym(lib, name) orelse return null;
    return @ptrCast(@alignCast(p));
}

pub fn load(x: *Xlib) bool {
    const lib = dlopen("libX11.so.6", RTLD_NOW) orelse return false;
    x.open_display = loadSym(OpenDisplayFn, lib, "XOpenDisplay") orelse return false;
    x.close_display = loadSym(DisplayFn, lib, "XCloseDisplay") orelse return false;
    x.default_screen = loadSym(DisplayFn, lib, "XDefaultScreen") orelse return false;
    x.root_window = loadSym(ScreenValueFn, lib, "XRootWindow") orelse return false;
    x.black_pixel = loadSym(ScreenValueFn, lib, "XBlackPixel") orelse return false;
    x.white_pixel = loadSym(ScreenValueFn, lib, "XWhitePixel") orelse return false;
    x.create_simple_window = loadSym(CreateSimpleWindowFn, lib, "XCreateSimpleWindow") orelse return false;
    x.select_input = loadSym(SelectInputFn, lib, "XSelectInput") orelse return false;
    x.store_name = loadSym(StoreNameFn, lib, "XStoreName") orelse return false;
    x.map_window = loadSym(WindowFn, lib, "XMapWindow") orelse return false;
    x.default_gc = loadSym(DefaultGcFn, lib, "XDefaultGC") orelse return false;
    x.draw_string = loadSym(DrawStringFn, lib, "XDrawString") orelse return false;
    x.next_event = loadSym(NextEventFn, lib, "XNextEvent") orelse return false;
    return true;
}
