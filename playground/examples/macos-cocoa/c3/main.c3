// A Cocoa window: a 480x240 window titled "badc Cocoa hello"; closing it
// ends the program. objc.c3 loads the Objective-C runtime and AppKit at run
// time, and every AppKit call is a message.
module cocoahello;
import std::io;
import objc;

const ulong STYLE_TITLED = 1;
const ulong STYLE_CLOSABLE = 2;
const ulong STYLE_RESIZABLE = 8;
const ulong BACKING_BUFFERED = 2;

// The app delegate's applicationShouldTerminateAfterLastWindowClosed:.
fn bool should_terminate(void* self, void* cmd, void* sender)
{
    return true;
}

fn int main()
{
    Objc o;
    if (!objc::load(&o))
    {
        io::printn("AppKit or libobjc does not load");
        return 1;
    }
    void* alloc = o.sel("alloc");
    void* app = o.msg(o.get_class("NSApplication"), o.sel("sharedApplication"));
    o.msg_int(app, o.sel("setActivationPolicy:"), 0);

    // A delegate class with the one method, so closing the window ends the
    // program.
    void* delegate_class = o.allocate_class_pair(o.get_class("NSObject"), "BadcAppDelegate", 0);
    o.add_method(delegate_class, o.sel("applicationShouldTerminateAfterLastWindowClosed:"),
        &should_terminate, "B@:@");
    o.register_class_pair(delegate_class);
    void* delegate = o.msg(o.msg(delegate_class, alloc), o.sel("init"));
    o.msg_ptr(app, o.sel("setDelegate:"), delegate);

    void* window = o.msg_rect(o.msg(o.get_class("NSWindow"), alloc),
        o.sel("initWithContentRect:styleMask:backing:defer:"),
        100.0, 100.0, 480.0, 240.0,
        STYLE_TITLED | STYLE_CLOSABLE | STYLE_RESIZABLE, BACKING_BUFFERED, false);
    if (!window)
    {
        io::printn("NSWindow did not initialize");
        return 1;
    }
    void* title = o.msg_ptr(o.get_class("NSString"), o.sel("stringWithUTF8String:"),
        (void*)"badc Cocoa hello");
    o.msg_ptr(window, o.sel("setTitle:"), title);
    o.msg_ptr(window, o.sel("makeKeyAndOrderFront:"), null);
    o.msg_int(app, o.sel("activateIgnoringOtherApps:"), 1);
    o.msg(app, o.sel("run"));
    return 0;
}
