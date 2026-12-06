(* A Cocoa window: a 480x240 window titled "badc Cocoa hello"; closing it
   ends the program. Objc loads the Objective-C runtime and AppKit at run
   time, and every AppKit call is a message. *)
MODULE CocoaHello;

FROM SYSTEM IMPORT ADDRESS, ADR, CAST;
FROM InOut IMPORT WriteString, WriteLn;
IMPORT Objc;

CONST
  StyleTitled = 1;
  StyleClosable = 2;
  StyleResizable = 8;
  BackingBuffered = 2;

TYPE
  DelegateMethod = PROCEDURE (ADDRESS, ADDRESS, ADDRESS): BOOLEAN;

VAR
  alloc, app, delegateClass, delegate, window, title, r: ADDRESS;
  method: DelegateMethod;
  ok: BOOLEAN;
  buf: ARRAY [0..63] OF CHAR;

(* The app delegate's applicationShouldTerminateAfterLastWindowClosed:. *)
PROCEDURE ShouldTerminate(self, cmd, sender: ADDRESS): BOOLEAN;
BEGIN
  RETURN TRUE
END ShouldTerminate;

BEGIN
  IF NOT Objc.Load() THEN
    WriteString("AppKit or libobjc does not load"); WriteLn
  ELSE
    alloc := Objc.Selector("alloc");
    app := Objc.Msg(Objc.Class("NSApplication"), Objc.Selector("sharedApplication"));
    r := Objc.MsgInt(app, Objc.Selector("setActivationPolicy:"), 0);

    (* A delegate class with the one method, so closing the window ends the
       program. *)
    Objc.CString("BadcAppDelegate", buf);
    delegateClass := Objc.AllocateClassPair(Objc.Class("NSObject"), ADR(buf), 0);
    method := ShouldTerminate;
    Objc.CString("B@:@", buf);
    ok := Objc.AddMethod(delegateClass,
                         Objc.Selector("applicationShouldTerminateAfterLastWindowClosed:"),
                         CAST(ADDRESS, method), ADR(buf));
    Objc.RegisterClassPair(delegateClass);
    delegate := Objc.Msg(Objc.Msg(delegateClass, alloc), Objc.Selector("init"));
    r := Objc.MsgPtr(app, Objc.Selector("setDelegate:"), delegate);

    window := Objc.MsgRect(Objc.Msg(Objc.Class("NSWindow"), alloc),
                           Objc.Selector("initWithContentRect:styleMask:backing:defer:"),
                           100.0, 100.0, 480.0, 240.0,
                           StyleTitled + StyleClosable + StyleResizable,
                           BackingBuffered, FALSE);
    Objc.CString("badc Cocoa hello", buf);
    title := Objc.MsgPtr(Objc.Class("NSString"), Objc.Selector("stringWithUTF8String:"),
                         ADR(buf));
    r := Objc.MsgPtr(window, Objc.Selector("setTitle:"), title);
    r := Objc.MsgPtr(window, Objc.Selector("makeKeyAndOrderFront:"), NIL);
    r := Objc.MsgInt(app, Objc.Selector("activateIgnoringOtherApps:"), 1);
    r := Objc.Msg(app, Objc.Selector("run"))
  END
END CocoaHello.
