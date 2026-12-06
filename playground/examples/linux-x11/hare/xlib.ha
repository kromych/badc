// libX11, loaded at run time: there is no libX11 to link against in the
// browser, so the program opens libX11.so.6 with the C library's dlopen and
// takes each function it calls from dlsym, as a pointer of its type.
@symbol("dlopen") fn dlopen(path: *const u8, mode: int) nullable *opaque;
@symbol("dlsym") fn dlsym(handle: *opaque, name: *const u8) nullable *opaque;

def RTLD_NOW: int = 2;

// The address of a string's bytes; a literal passed to C ends in "\0".
fn cstr(s: str) *const u8 = *(&s: **const u8);

type xlib = struct {
	open_display: *fn(name: nullable *const u8) nullable *opaque,
	close_display: *fn(dpy: *opaque) int,
	default_screen: *fn(dpy: *opaque) int,
	root_window: *fn(dpy: *opaque, screen: int) u64,
	black_pixel: *fn(dpy: *opaque, screen: int) u64,
	white_pixel: *fn(dpy: *opaque, screen: int) u64,
	create_simple_window: *fn(dpy: *opaque, parent: u64, x: int, y: int,
		w: uint, h: uint, border_width: uint, border: u64,
		background: u64) u64,
	select_input: *fn(dpy: *opaque, win: u64, mask: i64) int,
	store_name: *fn(dpy: *opaque, win: u64, title: *const u8) int,
	map_window: *fn(dpy: *opaque, win: u64) int,
	default_gc: *fn(dpy: *opaque, screen: int) *opaque,
	draw_string: *fn(dpy: *opaque, win: u64, gc: *opaque, x: int, y: int,
		text: *const u8, n: int) int,
	next_event: *fn(dpy: *opaque, event: *opaque) int,
};

fn sym(lib: *opaque, name: str) *opaque = {
	match (dlsym(lib, cstr(name))) {
	case null =>
		abort("libX11.so.6 lacks a function the program calls");
	case let p: *opaque =>
		return p;
	};
};

// libX11's functions, or void when the library is not installed.
fn load() (xlib | void) = {
	const lib = match (dlopen(cstr("libX11.so.6\0"), RTLD_NOW)) {
	case null =>
		return;
	case let l: *opaque =>
		yield l;
	};
	return xlib {
		open_display = sym(lib, "XOpenDisplay\0"): *fn(name: nullable *const u8) nullable *opaque,
		close_display = sym(lib, "XCloseDisplay\0"): *fn(dpy: *opaque) int,
		default_screen = sym(lib, "XDefaultScreen\0"): *fn(dpy: *opaque) int,
		root_window = sym(lib, "XRootWindow\0"): *fn(dpy: *opaque, screen: int) u64,
		black_pixel = sym(lib, "XBlackPixel\0"): *fn(dpy: *opaque, screen: int) u64,
		white_pixel = sym(lib, "XWhitePixel\0"): *fn(dpy: *opaque, screen: int) u64,
		create_simple_window = sym(lib, "XCreateSimpleWindow\0"): *fn(dpy: *opaque,
			parent: u64, x: int, y: int, w: uint, h: uint,
			border_width: uint, border: u64, background: u64) u64,
		select_input = sym(lib, "XSelectInput\0"): *fn(dpy: *opaque, win: u64, mask: i64) int,
		store_name = sym(lib, "XStoreName\0"): *fn(dpy: *opaque, win: u64, title: *const u8) int,
		map_window = sym(lib, "XMapWindow\0"): *fn(dpy: *opaque, win: u64) int,
		default_gc = sym(lib, "XDefaultGC\0"): *fn(dpy: *opaque, screen: int) *opaque,
		draw_string = sym(lib, "XDrawString\0"): *fn(dpy: *opaque, win: u64, gc: *opaque,
			x: int, y: int, text: *const u8, n: int) int,
		next_event = sym(lib, "XNextEvent\0"): *fn(dpy: *opaque, event: *opaque) int,
	};
};
