(* An array NEW allocates, read after DISPOSE frees it. DISPOSE sets the
   pointer to NIL, so the read goes through a copy taken before. *)
MODULE UseAfterFree;

FROM Storage IMPORT ALLOCATE, DEALLOCATE;
FROM STextIO IMPORT WriteString, WriteLn;
FROM SWholeIO IMPORT WriteInt;

TYPE
  Buffer = POINTER TO ARRAY [0 .. 3] OF INTEGER;

VAR
  buf, copy: Buffer;
  x: INTEGER;
BEGIN
  NEW(buf);
  buf^[0] := 42;
  WriteString("before free: buf[0] = ");
  WriteInt(buf^[0], 1);
  WriteLn;
  copy := buf;
  DISPOSE(buf);

  (* With --track-pointers, the SSA interpreter stops here: *)
  x := copy^[0];
  WriteString("after free:  buf[0] = ");
  WriteInt(x, 1);
  WriteLn
END UseAfterFree.
