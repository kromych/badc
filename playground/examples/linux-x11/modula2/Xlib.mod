IMPLEMENTATION MODULE Xlib;

FROM SYSTEM IMPORT ADDRESS, CAST;
FROM Dl IMPORT dlopen, dlsym, RTLD_NOW;

VAR
  lib: ADDRESS;
  found: BOOLEAN;

(* The function `name` names, noting in `found` when there is none. *)
PROCEDURE Sym(name: ARRAY OF CHAR): ADDRESS;
VAR p: ADDRESS;
BEGIN
  p := dlsym(lib, name);
  IF p = NIL THEN found := FALSE END;
  RETURN p
END Sym;

PROCEDURE Load(): BOOLEAN;
BEGIN
  lib := dlopen("libX11.so.6", RTLD_NOW);
  IF lib = NIL THEN RETURN FALSE END;
  found := TRUE;
  OpenDisplay := CAST(OpenDisplayProc, Sym("XOpenDisplay"));
  CloseDisplay := CAST(DisplayProc, Sym("XCloseDisplay"));
  DefaultScreen := CAST(DisplayProc, Sym("XDefaultScreen"));
  RootWindow := CAST(ScreenValueProc, Sym("XRootWindow"));
  BlackPixel := CAST(ScreenValueProc, Sym("XBlackPixel"));
  WhitePixel := CAST(ScreenValueProc, Sym("XWhitePixel"));
  CreateSimpleWindow := CAST(CreateSimpleWindowProc, Sym("XCreateSimpleWindow"));
  SelectInput := CAST(SelectInputProc, Sym("XSelectInput"));
  StoreName := CAST(StoreNameProc, Sym("XStoreName"));
  MapWindow := CAST(WindowProc, Sym("XMapWindow"));
  DefaultGC := CAST(DefaultGCProc, Sym("XDefaultGC"));
  DrawString := CAST(DrawStringProc, Sym("XDrawString"));
  NextEvent := CAST(NextEventProc, Sym("XNextEvent"));
  RETURN found
END Load;

END Xlib.
