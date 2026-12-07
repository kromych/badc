(* Links Modula-2 with cross-platform assembly (fast.S) into one native
   binary: Fast.def declares the assembly routine under its C name. Switch
   Platform (Linux / macOS / Windows, x86-64 / AArch64) and build. *)
MODULE Main;

FROM Fast IMPORT add_scaled;
FROM STextIO IMPORT WriteString, WriteLn;
FROM SWholeIO IMPORT WriteInt;

VAR
  i: INTEGER;
BEGIN
  FOR i := 0 TO 4 DO
    WriteString("add_scaled(100, ");
    WriteInt(i, 1);
    WriteString(") = ");
    WriteInt(VAL(INTEGER, add_scaled(100, i)), 1);
    WriteLn
  END
END Main.
