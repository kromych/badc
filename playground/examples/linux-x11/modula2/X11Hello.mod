(* An X11 window: a 480x240 window titled "badc X11 hello" that draws a
   greeting on every Expose event and closes on a key press. Xlib loads
   libX11 at run time. *)
MODULE X11Hello;

FROM SYSTEM IMPORT ADDRESS, ADR;
FROM InOut IMPORT WriteString, WriteLn;
IMPORT Xlib;

CONST
  ExposureMask = 8000H;
  KeyPressMask = 1;
  Expose = 12;
  KeyPress = 2;

VAR
  dpy: ADDRESS;
  screen, r: INTEGER;
  win: Xlib.Window;
  title: ARRAY [0..15] OF CHAR;
  text: ARRAY [0..23] OF CHAR;
  (* An XEvent is a union of 192 bytes whose first member is its type. *)
  event: ARRAY [0..47] OF INTEGER;
  done: BOOLEAN;

BEGIN
  IF NOT Xlib.Load() THEN
    WriteString("libX11.so.6 is not installed"); WriteLn
  ELSE
    dpy := Xlib.OpenDisplay(NIL);
    IF dpy = NIL THEN
      WriteString("cannot connect to $DISPLAY"); WriteLn
    ELSE
      screen := Xlib.DefaultScreen(dpy);
      win := Xlib.CreateSimpleWindow(dpy, Xlib.RootWindow(dpy, screen),
                                     100, 100, 480, 240, 1,
                                     Xlib.BlackPixel(dpy, screen),
                                     Xlib.WhitePixel(dpy, screen));
      r := Xlib.SelectInput(dpy, win, ExposureMask + KeyPressMask);
      title := "badc X11 hello";
      r := Xlib.StoreName(dpy, win, ADR(title));
      r := Xlib.MapWindow(dpy, win);
      text := "Hello from Modula-2!";
      done := FALSE;
      REPEAT
        r := Xlib.NextEvent(dpy, ADR(event));
        IF event[0] = Expose THEN
          r := Xlib.DrawString(dpy, win, Xlib.DefaultGC(dpy, screen), 24, 32,
                               ADR(text), LENGTH(text))
        ELSIF event[0] = KeyPress THEN
          done := TRUE
        END
      UNTIL done;
      r := Xlib.CloseDisplay(dpy)
    END
  END
END X11Hello.
