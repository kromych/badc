(* A Windows GUI application: the program module's body shows a message
   box through user32.dll's MessageBoxA, which User32 declares. *)
MODULE Gui;

FROM User32 IMPORT MessageBoxA, MB_ICONINFORMATION;

BEGIN
  IF MessageBoxA(NIL, "Hello from Modula-2!", "badc GUI", MB_ICONINFORMATION) = 0 THEN
  END
END Gui.
