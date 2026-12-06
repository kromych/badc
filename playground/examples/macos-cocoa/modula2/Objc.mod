IMPLEMENTATION MODULE Objc;

FROM SYSTEM IMPORT ADDRESS, ADR, CAST;
FROM Dl IMPORT dlopen, dlsym, RTLD_NOW;

VAR
  lib: ADDRESS;
  found: BOOLEAN;

PROCEDURE Sym(name: ARRAY OF CHAR): ADDRESS;
VAR p: ADDRESS;
BEGIN
  p := dlsym(lib, name);
  IF p = NIL THEN found := FALSE END;
  RETURN p
END Sym;

PROCEDURE Load(): BOOLEAN;
VAR send: ADDRESS;
BEGIN
  IF dlopen("/System/Library/Frameworks/AppKit.framework/AppKit", RTLD_NOW) = NIL THEN
    RETURN FALSE
  END;
  lib := dlopen("/usr/lib/libobjc.A.dylib", RTLD_NOW);
  IF lib = NIL THEN RETURN FALSE END;
  found := TRUE;
  send := Sym("objc_msgSend");
  GetClass := CAST(NameProc, Sym("objc_getClass"));
  RegisterName := CAST(NameProc, Sym("sel_registerName"));
  Msg := CAST(MsgProc, send);
  MsgPtr := CAST(MsgPtrProc, send);
  MsgInt := CAST(MsgIntProc, send);
  MsgRect := CAST(MsgRectProc, send);
  AllocateClassPair := CAST(AllocateClassPairProc, Sym("objc_allocateClassPair"));
  RegisterClassPair := CAST(RegisterClassPairProc, Sym("objc_registerClassPair"));
  AddMethod := CAST(AddMethodProc, Sym("class_addMethod"));
  RETURN found
END Load;

PROCEDURE CString(s: ARRAY OF CHAR; VAR buf: ARRAY OF CHAR);
VAR i: CARDINAL;
BEGIN
  i := 0;
  WHILE (i <= HIGH(s)) AND (i < HIGH(buf)) AND (s[i] # 0C) DO
    buf[i] := s[i];
    INC(i)
  END;
  buf[i] := 0C
END CString;

PROCEDURE Class(name: ARRAY OF CHAR): ADDRESS;
VAR buf: ARRAY [0..127] OF CHAR;
BEGIN
  CString(name, buf);
  RETURN GetClass(ADR(buf))
END Class;

PROCEDURE Selector(name: ARRAY OF CHAR): ADDRESS;
VAR buf: ARRAY [0..127] OF CHAR;
BEGIN
  CString(name, buf);
  RETURN RegisterName(ADR(buf))
END Selector;

END Objc.
