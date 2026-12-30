// An X11 window: a 480x240 window titled "badc X11 hello" that draws a
// greeting on every Expose event and closes on a key press. xlib.zig loads
// libX11 at run time.
const std = @import("std");
const xlib = @import("xlib.zig");

const EXPOSURE_MASK: c_long = 1 << 15;
const KEY_PRESS_MASK: c_long = 1;
const EXPOSE: c_int = 12;
const KEY_PRESS: c_int = 2;

pub fn main() u8 {
    const io = std.Io.Threaded.global_single_threaded.io();
    var stdout = std.Io.File.stdout().writerStreaming(io, &.{});
    const out = &stdout.interface;
    var x: xlib.Xlib = undefined;
    if (!xlib.load(&x)) {
        out.print("libX11.so.6 is not installed\n", .{}) catch {};
        return 1;
    }
    const dpy = x.open_display(null) orelse {
        out.print("cannot connect to $DISPLAY\n", .{}) catch {};
        return 1;
    };
    const screen = x.default_screen(dpy);
    const win = x.create_simple_window(
        dpy,
        x.root_window(dpy, screen),
        100,
        100,
        480,
        240,
        1,
        x.black_pixel(dpy, screen),
        x.white_pixel(dpy, screen),
    );
    _ = x.select_input(dpy, win, EXPOSURE_MASK | KEY_PRESS_MASK);
    _ = x.store_name(dpy, win, "badc X11 hello");
    _ = x.map_window(dpy, win);

    // An XEvent is a union of 192 bytes whose first member is its type.
    var event: [24]c_ulong = undefined;
    while (true) {
        _ = x.next_event(dpy, @ptrCast(&event));
        const kind: *const c_int = @ptrCast(@alignCast(&event));
        if (kind.* == EXPOSE) {
            const text: []const u8 = "Hello from Zig!";
            _ = x.draw_string(dpy, win, x.default_gc(dpy, screen), 24, 32, text.ptr, @intCast(text.len));
        } else if (kind.* == KEY_PRESS) {
            break;
        }
    }
    _ = x.close_display(dpy);
    return 0;
}
