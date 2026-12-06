// libX11, loaded at run time: there is no libX11 to link against in the
// browser, so the program opens libX11.so.6 with the C library's dlopen and
// takes each function it calls from dlsym, as a pointer of its type.
module xlib;

extern fn void* dlopen(ZString path, int mode);
extern fn void* dlsym(void* handle, ZString name);

const int RTLD_NOW = 2;

alias OpenDisplayFn = fn void*(ZString name);
alias DisplayFn = fn int(void* dpy);
alias ScreenValueFn = fn ulong(void* dpy, int screen);
alias CreateSimpleWindowFn = fn ulong(void* dpy, ulong parent, int x, int y,
    uint w, uint h, uint border_width, ulong border, ulong background);
alias SelectInputFn = fn int(void* dpy, ulong win, long mask);
alias StoreNameFn = fn int(void* dpy, ulong win, ZString title);
alias WindowFn = fn int(void* dpy, ulong win);
alias DefaultGcFn = fn void*(void* dpy, int screen);
alias DrawStringFn = fn int(void* dpy, ulong win, void* gc, int x, int y,
    char* text, int n);
alias NextEventFn = fn int(void* dpy, void* event);

struct Xlib
{
    OpenDisplayFn open_display;
    DisplayFn close_display;
    DisplayFn default_screen;
    ScreenValueFn root_window;
    ScreenValueFn black_pixel;
    ScreenValueFn white_pixel;
    CreateSimpleWindowFn create_simple_window;
    SelectInputFn select_input;
    StoreNameFn store_name;
    WindowFn map_window;
    DefaultGcFn default_gc;
    DrawStringFn draw_string;
    NextEventFn next_event;
}

// Fills `x` with libX11's functions; false when the library is not
// installed or lacks one.
fn bool load(Xlib* x)
{
    void* lib = dlopen("libX11.so.6", RTLD_NOW);
    if (!lib) return false;
    x.open_display = (OpenDisplayFn)dlsym(lib, "XOpenDisplay");
    x.close_display = (DisplayFn)dlsym(lib, "XCloseDisplay");
    x.default_screen = (DisplayFn)dlsym(lib, "XDefaultScreen");
    x.root_window = (ScreenValueFn)dlsym(lib, "XRootWindow");
    x.black_pixel = (ScreenValueFn)dlsym(lib, "XBlackPixel");
    x.white_pixel = (ScreenValueFn)dlsym(lib, "XWhitePixel");
    x.create_simple_window = (CreateSimpleWindowFn)dlsym(lib, "XCreateSimpleWindow");
    x.select_input = (SelectInputFn)dlsym(lib, "XSelectInput");
    x.store_name = (StoreNameFn)dlsym(lib, "XStoreName");
    x.map_window = (WindowFn)dlsym(lib, "XMapWindow");
    x.default_gc = (DefaultGcFn)dlsym(lib, "XDefaultGC");
    x.draw_string = (DrawStringFn)dlsym(lib, "XDrawString");
    x.next_event = (NextEventFn)dlsym(lib, "XNextEvent");
    return x.open_display && x.close_display && x.default_screen && x.root_window
        && x.black_pixel && x.white_pixel && x.create_simple_window && x.select_input
        && x.store_name && x.map_window && x.default_gc && x.draw_string && x.next_event;
}
