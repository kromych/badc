// An X11 window: a 480x240 window titled "badc X11 hello" that draws a
// greeting on every Expose event and closes on a key press. xlib.ha loads
// libX11 at run time.
@symbol("puts") fn puts(s: *const u8) int;

def EXPOSURE_MASK: i64 = 1 << 15;
def KEY_PRESS_MASK: i64 = 1;
def EXPOSE: int = 12;
def KEY_PRESS: int = 2;

export fn main() void = {
	const x = match (load()) {
	case void =>
		puts(cstr("libX11.so.6 is not installed\0"));
		return;
	case let x: xlib =>
		yield x;
	};
	const dpy = match (x.open_display(null)) {
	case null =>
		puts(cstr("cannot connect to $DISPLAY\0"));
		return;
	case let d: *opaque =>
		yield d;
	};
	const screen = x.default_screen(dpy);
	const win = x.create_simple_window(dpy, x.root_window(dpy, screen),
		100, 100, 480, 240, 1, x.black_pixel(dpy, screen),
		x.white_pixel(dpy, screen));
	x.select_input(dpy, win, EXPOSURE_MASK | KEY_PRESS_MASK);
	x.store_name(dpy, win, cstr("badc X11 hello\0"));
	x.map_window(dpy, win);

	// An XEvent is a union of 192 bytes whose first member is its type.
	let event: [24]u64 = [0...];
	for (true) {
		x.next_event(dpy, &event: *opaque);
		const kind = *(&event: *int);
		if (kind == EXPOSE) {
			const text = "Hello from Hare!";
			x.draw_string(dpy, win, x.default_gc(dpy, screen), 24, 32,
				cstr(text), len(text): int);
		} else if (kind == KEY_PRESS) {
			break;
		};
	};
	x.close_display(dpy);
};
