// The Objective-C runtime, loaded at run time with AppKit: the program
// opens both with the C library's dlopen and takes each runtime function
// from dlsym. AppKit's classes reach the program only through messages, so
// loading AppKit is all it takes.
@symbol("dlopen") fn dlopen(path: *const u8, mode: int) nullable *opaque;
@symbol("dlsym") fn dlsym(handle: *opaque, name: *const u8) nullable *opaque;

def RTLD_NOW: int = 2;

// The address of a string's bytes; a literal passed to C ends in "\0".
fn cstr(s: str) *const u8 = *(&s: **const u8);

// objc_msgSend takes a message's arguments as the method it reaches
// declares them, so each shape of call has a pointer of its own type.
type objc = struct {
	get_class: *fn(name: *const u8) nullable *opaque,
	sel: *fn(name: *const u8) *opaque,
	msg: *fn(recv: *opaque, sel: *opaque) nullable *opaque,
	msg_ptr: *fn(recv: *opaque, sel: *opaque, arg: nullable *opaque) nullable *opaque,
	msg_int: *fn(recv: *opaque, sel: *opaque, arg: i64) nullable *opaque,
	msg_rect: *fn(recv: *opaque, sel: *opaque, x: f64, y: f64, w: f64, h: f64,
		style: u64, backing: u64, deferred: bool) nullable *opaque,
	allocate_class_pair: *fn(superclass: *opaque, name: *const u8,
		extra: size) nullable *opaque,
	register_class_pair: *fn(class: *opaque) void,
	add_method: *fn(class: *opaque, sel: *opaque, imp: *opaque,
		types: *const u8) bool,
};

fn sym(lib: *opaque, name: str) *opaque = {
	match (dlsym(lib, cstr(name))) {
	case null =>
		abort("libobjc lacks a function the program calls");
	case let p: *opaque =>
		return p;
	};
};

// The runtime's functions, or void when AppKit or libobjc does not load.
fn load() (objc | void) = {
	if (dlopen(cstr("/System/Library/Frameworks/AppKit.framework/AppKit\0"),
			RTLD_NOW) == null) {
		return;
	};
	const lib = match (dlopen(cstr("/usr/lib/libobjc.A.dylib\0"), RTLD_NOW)) {
	case null =>
		return;
	case let l: *opaque =>
		yield l;
	};
	const send = sym(lib, "objc_msgSend\0");
	return objc {
		get_class = sym(lib, "objc_getClass\0"): *fn(name: *const u8) nullable *opaque,
		sel = sym(lib, "sel_registerName\0"): *fn(name: *const u8) *opaque,
		msg = send: *fn(recv: *opaque, sel: *opaque) nullable *opaque,
		msg_ptr = send: *fn(recv: *opaque, sel: *opaque,
			arg: nullable *opaque) nullable *opaque,
		msg_int = send: *fn(recv: *opaque, sel: *opaque, arg: i64) nullable *opaque,
		msg_rect = send: *fn(recv: *opaque, sel: *opaque, x: f64, y: f64,
			w: f64, h: f64, style: u64, backing: u64,
			deferred: bool) nullable *opaque,
		allocate_class_pair = sym(lib, "objc_allocateClassPair\0"): *fn(
			superclass: *opaque, name: *const u8, extra: size) nullable *opaque,
		register_class_pair = sym(lib, "objc_registerClassPair\0"): *fn(
			class: *opaque) void,
		add_method = sym(lib, "class_addMethod\0"): *fn(class: *opaque,
			sel: *opaque, imp: *opaque, types: *const u8) bool,
	};
};

// The object a message returned, which the program needs to go on.
fn must(p: nullable *opaque, what: str) *opaque = {
	match (p) {
	case null =>
		abort(what);
	case let p: *opaque =>
		return p;
	};
};

// The class `name` names; `name` ends in "\0".
fn class(o: *objc, name: str) *opaque = must(o.get_class(cstr(name)), name);

// The selector `name` names; `name` ends in "\0".
fn sel(o: *objc, name: str) *opaque = o.sel(cstr(name));
