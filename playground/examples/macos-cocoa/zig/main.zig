// A Cocoa window: a 480x240 window titled "badc Cocoa hello"; closing it
// ends the program. objc.zig loads the Objective-C runtime and AppKit at run
// time, and every AppKit call is a message.
const std = @import("std");
const objc = @import("objc.zig");

const STYLE_TITLED: usize = 1;
const STYLE_CLOSABLE: usize = 2;
const STYLE_RESIZABLE: usize = 8;
const BACKING_BUFFERED: usize = 2;

fn shouldTerminate(self: ?*anyopaque, cmd: ?*anyopaque, sender: ?*anyopaque) callconv(.c) bool {
    _ = self;
    _ = cmd;
    _ = sender;
    return true;
}

pub fn main() u8 {
    const io = std.Io.Threaded.global_single_threaded.io();
    var stdout = std.Io.File.stdout().writerStreaming(io, &.{});
    const out = &stdout.interface;
    var o: objc.Objc = undefined;
    if (!objc.load(&o)) {
        out.print("AppKit or libobjc does not load\n", .{}) catch {};
        return 1;
    }
    const alloc = o.sel("alloc");
    const app = o.msg(o.get_class("NSApplication"), o.sel("sharedApplication"));
    _ = o.msg_int(app, o.sel("setActivationPolicy:"), 0);

    const delegate_class = o.allocate_class_pair(o.get_class("NSObject"), "BadcAppDelegate", 0);
    _ = o.add_method(
        delegate_class,
        o.sel("applicationShouldTerminateAfterLastWindowClosed:"),
        @ptrCast(&shouldTerminate),
        "B@:@",
    );
    o.register_class_pair(delegate_class);
    const delegate = o.msg(o.msg(delegate_class, alloc), o.sel("init"));
    _ = o.msg_ptr(app, o.sel("setDelegate:"), delegate);

    const window = o.msg_rect(
        o.msg(o.get_class("NSWindow"), alloc),
        o.sel("initWithContentRect:styleMask:backing:defer:"),
        100.0,
        100.0,
        480.0,
        240.0,
        STYLE_TITLED | STYLE_CLOSABLE | STYLE_RESIZABLE,
        BACKING_BUFFERED,
        false,
    );
    if (window == null) {
        out.print("NSWindow did not initialize\n", .{}) catch {};
        return 1;
    }
    const title = o.msg_ptr(
        o.get_class("NSString"),
        o.sel("stringWithUTF8String:"),
        @ptrCast(@constCast("badc Cocoa hello")),
    );
    _ = o.msg_ptr(window, o.sel("setTitle:"), title);
    _ = o.msg_ptr(window, o.sel("makeKeyAndOrderFront:"), null);
    _ = o.msg_int(app, o.sel("activateIgnoringOtherApps:"), 1);
    _ = o.msg(app, o.sel("run"));
    return 0;
}
