// An X11 window: a 480x240 window titled "badc X11 hello" that draws a
// greeting on every Expose event and closes on a key press. xlib.c3 loads
// libX11 at run time.
module x11hello;
import std::io;
import xlib;

const long EXPOSURE_MASK = 1 << 15;
const long KEY_PRESS_MASK = 1;
const int EXPOSE = 12;
const int KEY_PRESS = 2;

fn int main()
{
    Xlib x;
    if (!xlib::load(&x))
    {
        io::printn("libX11.so.6 is not installed");
        return 1;
    }
    void* dpy = x.open_display(null);
    if (!dpy)
    {
        io::printn("cannot connect to $DISPLAY");
        return 1;
    }
    int screen = x.default_screen(dpy);
    ulong win = x.create_simple_window(dpy, x.root_window(dpy, screen),
        100, 100, 480, 240, 1, x.black_pixel(dpy, screen), x.white_pixel(dpy, screen));
    x.select_input(dpy, win, EXPOSURE_MASK | KEY_PRESS_MASK);
    x.store_name(dpy, win, "badc X11 hello");
    x.map_window(dpy, win);

    // An XEvent is a union of 192 bytes whose first member is its type.
    ulong[24] event;
    while (true)
    {
        x.next_event(dpy, &event);
        int kind = *(int*)&event;
        if (kind == EXPOSE)
        {
            String text = "Hello from C3!";
            x.draw_string(dpy, win, x.default_gc(dpy, screen), 24, 32, text.ptr, (int)text.len);
        }
        else if (kind == KEY_PRESS)
        {
            break;
        }
    }
    x.close_display(dpy);
    return 0;
}
