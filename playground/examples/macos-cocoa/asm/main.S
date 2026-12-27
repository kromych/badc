// A Cocoa window in macOS AArch64 assembly. Load AppKit after fork so
// the parent can return to the shell before the child starts its UI.
#if !defined(__APPLE__) || !defined(__aarch64__)
#error "main.S needs macOS on AArch64"
#endif

// Keep the Objective-C runtime entry points in callee-saved registers.
#define GET_CLASS       x19
#define REGISTER_SEL    x20
#define MSG_SEND        x21
#define ALLOCATE_PAIR   x25
#define ADD_METHOD      x26
#define REGISTER_PAIR   x27

    .macro address reg, sym
    adrp    \reg, \sym@PAGE
    add     \reg, \reg, \sym@PAGEOFF
    .endm

    // x22 holds the libobjc handle until the last lookup.
    .macro resolve reg, name
    mov     x0, x22
    address x1, \name
    bl      _dlsym
    cbz     x0, Lload_failed
    mov     \reg, x0
    .endm

    // objc_msgSend takes the receiver in x0 and the selector in x1.
    // Intern the selector first, then put the receiver and arguments
    // in place, since sel_registerName can overwrite x0 through x17.
    .macro selector name
    address x0, \name
    blr     REGISTER_SEL
    mov     x1, x0
    .endm

    .text
    .globl _main
    .p2align 2
_main:
    stp     x19, x20, [sp, #-96]!
    stp     x21, x22, [sp, #16]
    stp     x23, x24, [sp, #32]
    stp     x25, x26, [sp, #48]
    stp     x27, x28, [sp, #64]
    stp     x29, x30, [sp, #80]
    add     x29, sp, #80

    bl      _fork
    cmp     w0, #0
    b.lt    Lfork_failed
    b.gt    Lsuccess

    // Silence AppKit's unbundled-app diagnostics on stderr. Our own
    // setup failures after this point go to stdout.
    address x0, Ldevnull
    mov     w1, #1                  // O_WRONLY
    bl      _open
    cmp     w0, #0
    b.lt    Lload
    mov     w22, w0
    mov     w1, #2
    bl      _dup2
    mov     w0, w22
    bl      _close

Lload:
    // Loading AppKit makes its classes available to objc_getClass.
    address x0, Lappkit
    mov     w1, #2                  // RTLD_NOW
    bl      _dlopen
    cbz     x0, Lload_failed
    address x0, Llibobjc
    mov     w1, #2
    bl      _dlopen
    cbz     x0, Lload_failed
    mov     x22, x0
    resolve GET_CLASS,     LgetClass
    resolve REGISTER_SEL,  LregisterName
    resolve MSG_SEND,      LmsgSend
    resolve ALLOCATE_PAIR, LallocatePair
    resolve ADD_METHOD,    LaddMethod
    resolve REGISTER_PAIR, LregisterPair

    // x23 = [NSApplication sharedApplication]. A regular activation
    // policy gives this unbundled executable a Dock icon and windows.
    address x0, Lapplication
    blr     GET_CLASS
    mov     x28, x0
    selector Lshared
    mov     x0, x28
    blr     MSG_SEND
    cbz     x0, Lapp_failed
    mov     x23, x0
    selector Lpolicy
    mov     x0, x23
    mov     x2, #0
    blr     MSG_SEND

    // Create an NSObject subclass with a single method. AppKit asks
    // this delegate whether the app should quit after the last close.
    address x0, Lobject
    blr     GET_CLASS
    address x1, Ldelegate
    mov     x2, #0                  // no extra instance bytes
    blr     ALLOCATE_PAIR
    cbz     x0, Ldelegate_failed
    mov     x22, x0
    selector LshouldTerminate
    mov     x0, x22
    address x2, LreturnYes
    address x3, Lencoding
    blr     ADD_METHOD
    cbz     w0, Ldelegate_failed
    mov     x0, x22
    blr     REGISTER_PAIR

    // [app setDelegate:[[BadcAppDelegate alloc] init]]
    selector Lalloc
    mov     x0, x22
    blr     MSG_SEND
    mov     x22, x0
    selector Linit
    mov     x0, x22
    blr     MSG_SEND
    cbz     x0, Ldelegate_failed
    mov     x22, x0
    selector LsetDelegate
    mov     x0, x23
    mov     x2, x22
    blr     MSG_SEND

    // x24 = [[NSWindow alloc] initWithContentRect:...]. objc_msgSend
    // uses the selected method's ABI. NSRect is four doubles in d0-d3,
    // leaving x2-x4 for the three remaining arguments.
    address x0, Lwindow
    blr     GET_CLASS
    mov     x24, x0
    selector Lalloc
    mov     x0, x24
    blr     MSG_SEND
    mov     x24, x0
    selector LinitRect
    mov     x0, x24
    address x8, Lrect
    ldp     d0, d1, [x8]
    ldp     d2, d3, [x8, #16]
    mov     x2, #11                 // titled | closable | resizable
    mov     x3, #2                  // NSBackingStoreBuffered
    mov     x4, #0                  // defer = NO
    blr     MSG_SEND
    cbz     x0, Lwindow_failed
    mov     x24, x0

    // [window setTitle:[NSString stringWithUTF8String:...]]
    address x0, Lstring
    blr     GET_CLASS
    mov     x28, x0
    selector LfromUTF8
    mov     x0, x28
    address x2, Ltitle
    blr     MSG_SEND
    mov     x28, x0
    selector LsetTitle
    mov     x0, x24
    mov     x2, x28
    blr     MSG_SEND

    selector Lfront
    mov     x0, x24
    mov     x2, #0                  // sender = nil
    blr     MSG_SEND
    selector Lactivate
    mov     x0, x23
    mov     x2, #1
    blr     MSG_SEND
    selector Lrun
    mov     x0, x23
    blr     MSG_SEND
Lsuccess:
    mov     w0, #0
    b       Ldone

Lfork_failed:
    mov     w0, #2                  // stderr
    address x1, LforkError
    mov     x2, #(LforkEnd - LforkError - 1)
    bl      _write
    b       Lfailure
Lload_failed:
    address x0, LloadError
    b       Lreport
Lapp_failed:
    address x0, LappError
    b       Lreport
Ldelegate_failed:
    address x0, LdelegateError
    b       Lreport
Lwindow_failed:
    address x0, LwindowError
Lreport:
    bl      _puts
Lfailure:
    mov     w0, #1
Ldone:
    ldp     x29, x30, [sp, #80]
    ldp     x27, x28, [sp, #64]
    ldp     x25, x26, [sp, #48]
    ldp     x23, x24, [sp, #32]
    ldp     x21, x22, [sp, #16]
    ldp     x19, x20, [sp], #96
    ret

// BOOL applicationShouldTerminateAfterLastWindowClosed:(id)sender
LreturnYes:
    mov     w0, #1
    ret

    .section __TEXT,__const
    .p2align 3
Lrect:            .double 100.0, 100.0, 480.0, 240.0

    .section __TEXT,__cstring,cstring_literals
Ldevnull:         .asciz "/dev/null"
Lappkit:          .asciz "/System/Library/Frameworks/AppKit.framework/AppKit"
Llibobjc:         .asciz "/usr/lib/libobjc.A.dylib"
LgetClass:        .asciz "objc_getClass"
LregisterName:    .asciz "sel_registerName"
LmsgSend:         .asciz "objc_msgSend"
LallocatePair:    .asciz "objc_allocateClassPair"
LaddMethod:       .asciz "class_addMethod"
LregisterPair:    .asciz "objc_registerClassPair"

Lapplication:     .asciz "NSApplication"
Lshared:          .asciz "sharedApplication"
Lpolicy:          .asciz "setActivationPolicy:"
Lobject:          .asciz "NSObject"
Ldelegate:        .asciz "BadcAppDelegate"
LshouldTerminate: .asciz "applicationShouldTerminateAfterLastWindowClosed:"
Lencoding:        .asciz "B@:@"
Lalloc:           .asciz "alloc"
Linit:            .asciz "init"
LsetDelegate:     .asciz "setDelegate:"
Lwindow:          .asciz "NSWindow"
LinitRect:        .asciz "initWithContentRect:styleMask:backing:defer:"
Lstring:          .asciz "NSString"
LfromUTF8:        .asciz "stringWithUTF8String:"
Ltitle:           .asciz "badc Cocoa hello"
LsetTitle:        .asciz "setTitle:"
Lfront:           .asciz "makeKeyAndOrderFront:"
Lactivate:        .asciz "activateIgnoringOtherApps:"
Lrun:             .asciz "run"

LforkError:       .asciz "hello-macos: fork failed\n"
LforkEnd:
LloadError:       .asciz "hello-macos: AppKit or libobjc did not load"
LappError:        .asciz "hello-macos: NSApplication sharedApplication failed"
LdelegateError:   .asciz "hello-macos: delegate initialization failed"
LwindowError:     .asciz "hello-macos: NSWindow alloc / init failed"
