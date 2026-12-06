(* A UEFI application: the firmware calls efi_main with the image's handle
   and the system table, and the program prints through the console's
   OutputString, which takes UTF-16 -- so the message is widened from a
   Modula-2 string, whose characters are bytes. *)
MODULE Efi;

FROM SYSTEM IMPORT ADDRESS, ADR, CARDINAL16, CARDINAL32, CARDINAL64;

TYPE
  PTextOutput = POINTER TO TextOutput;
  OutputStringProc = PROCEDURE (PTextOutput, ADDRESS): CARDINAL64;
  TextOutput = RECORD
    reset: ADDRESS;
    outputString: OutputStringProc
  END;
  TableHeader = RECORD
    signature: CARDINAL64;
    revision, headerSize, crc32, reserved: CARDINAL32
  END;
  PSystemTable = POINTER TO SystemTable;
  SystemTable = RECORD
    hdr: TableHeader;
    firmwareVendor: ADDRESS;
    firmwareRevision: CARDINAL32;
    consoleInHandle, conIn, consoleOutHandle: ADDRESS;
    conOut: PTextOutput
  END;

VAR
  msg: ARRAY [0 .. 63] OF CARDINAL16;

(* s as UTF-16 in msg, with CR LF and the terminating zero. *)
PROCEDURE Widen(s: ARRAY OF CHAR);
VAR
  i: CARDINAL;
BEGIN
  i := 0;
  WHILE (i <= HIGH(s)) AND (s[i] # 0C) DO
    msg[i] := ORD(s[i]);
    INC(i)
  END;
  msg[i] := 13;
  msg[i + 1] := 10;
  msg[i + 2] := 0
END Widen;

PROCEDURE ["C"] efi_main(imageHandle: ADDRESS; st: PSystemTable): CARDINAL64;
VAR
  status: CARDINAL64;
BEGIN
  Widen("Hello from Modula-2!");
  IF (st # NIL) AND (st^.conOut # NIL) THEN
    status := st^.conOut^.outputString(st^.conOut, ADR(msg))
  END;
  RETURN 0 (* EFI_SUCCESS *)
END efi_main;

BEGIN
END Efi.
