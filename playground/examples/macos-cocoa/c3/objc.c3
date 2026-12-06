// The Objective-C runtime, loaded at run time with AppKit: the program
// opens both with the C library's dlopen and takes each runtime function
// from dlsym. AppKit's classes reach the program only through messages, so
// loading AppKit is all it takes.
module objc;

extern fn void* dlopen(ZString path, int mode);
extern fn void* dlsym(void* handle, ZString name);

const int RTLD_NOW = 2;

alias GetClassFn = fn void*(ZString name);
alias SelFn = fn void*(ZString name);
// objc_msgSend takes a message's arguments as the method it reaches
// declares them, so each shape of call has a pointer of its own type.
alias MsgFn = fn void*(void* recv, void* sel);
alias MsgPtrFn = fn void*(void* recv, void* sel, void* arg);
alias MsgIntFn = fn void*(void* recv, void* sel, long arg);
alias MsgRectFn = fn void*(void* recv, void* sel, double x, double y, double w,
    double h, ulong style, ulong backing, bool deferred);
alias AllocateClassPairFn = fn void*(void* superclass, ZString name, usz extra);
alias RegisterClassPairFn = fn void(void* cls);
alias AddMethodFn = fn bool(void* cls, void* sel, void* imp, ZString types);

struct Objc
{
    GetClassFn get_class;
    SelFn sel;
    MsgFn msg;
    MsgPtrFn msg_ptr;
    MsgIntFn msg_int;
    MsgRectFn msg_rect;
    AllocateClassPairFn allocate_class_pair;
    RegisterClassPairFn register_class_pair;
    AddMethodFn add_method;
}

// Fills `o` with the runtime's functions; false when AppKit or libobjc
// does not load or lacks one.
fn bool load(Objc* o)
{
    if (!dlopen("/System/Library/Frameworks/AppKit.framework/AppKit", RTLD_NOW)) return false;
    void* lib = dlopen("/usr/lib/libobjc.A.dylib", RTLD_NOW);
    if (!lib) return false;
    void* send = dlsym(lib, "objc_msgSend");
    o.get_class = (GetClassFn)dlsym(lib, "objc_getClass");
    o.sel = (SelFn)dlsym(lib, "sel_registerName");
    o.msg = (MsgFn)send;
    o.msg_ptr = (MsgPtrFn)send;
    o.msg_int = (MsgIntFn)send;
    o.msg_rect = (MsgRectFn)send;
    o.allocate_class_pair = (AllocateClassPairFn)dlsym(lib, "objc_allocateClassPair");
    o.register_class_pair = (RegisterClassPairFn)dlsym(lib, "objc_registerClassPair");
    o.add_method = (AddMethodFn)dlsym(lib, "class_addMethod");
    return send && o.get_class && o.sel && o.allocate_class_pair
        && o.register_class_pair && o.add_method;
}
