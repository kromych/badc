// A Cocoa window: a 480x240 window titled "badc Cocoa hello"; closing it
// ends the program. objc.ha loads the Objective-C runtime and AppKit at run
// time, and every AppKit call is a message.
@symbol("puts") fn puts(s: *const u8) int;

def STYLE_TITLED: u64 = 1;
def STYLE_CLOSABLE: u64 = 2;
def STYLE_RESIZABLE: u64 = 8;
def BACKING_BUFFERED: u64 = 2;

// The app delegate's applicationShouldTerminateAfterLastWindowClosed:.
fn should_terminate(self: *opaque, cmd: *opaque, sender: *opaque) bool = true;

export fn main() void = {
	const o = match (load()) {
	case void =>
		puts(cstr("AppKit or libobjc does not load\0"));
		return;
	case let o: objc =>
		yield o;
	};
	const alloc_sel = sel(&o, "alloc\0");

	const app = must(o.msg(class(&o, "NSApplication\0"),
		sel(&o, "sharedApplication\0")), "NSApp");
	o.msg_int(app, sel(&o, "setActivationPolicy:\0"), 0);

	// A delegate class with the one method, so closing the window ends
	// the program.
	const delegate_class = must(o.allocate_class_pair(class(&o, "NSObject\0"),
		cstr("BadcAppDelegate\0"), 0), "BadcAppDelegate");
	o.add_method(delegate_class,
		sel(&o, "applicationShouldTerminateAfterLastWindowClosed:\0"),
		&should_terminate: *opaque, cstr("B@:@\0"));
	o.register_class_pair(delegate_class);
	const delegate = must(o.msg(must(o.msg(delegate_class, alloc_sel), "alloc"),
		sel(&o, "init\0")), "init");
	o.msg_ptr(app, sel(&o, "setDelegate:\0"), delegate);

	const window = must(o.msg_rect(
		must(o.msg(class(&o, "NSWindow\0"), alloc_sel), "alloc"),
		sel(&o, "initWithContentRect:styleMask:backing:defer:\0"),
		100.0, 100.0, 480.0, 240.0,
		STYLE_TITLED | STYLE_CLOSABLE | STYLE_RESIZABLE, BACKING_BUFFERED,
		false), "NSWindow");
	const title = o.msg_ptr(class(&o, "NSString\0"),
		sel(&o, "stringWithUTF8String:\0"),
		cstr("badc Cocoa hello\0"): *opaque);
	o.msg_ptr(window, sel(&o, "setTitle:\0"), title);
	o.msg_ptr(window, sel(&o, "makeKeyAndOrderFront:\0"), null);
	o.msg_int(app, sel(&o, "activateIgnoringOtherApps:\0"), 1);
	o.msg(app, sel(&o, "run\0"));
};
