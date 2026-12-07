(* Linux Freestanding ELF: no C library, so the image's entry is the
   program's own _start, named by ["C"], and it writes and exits through
   the system calls syscall.S makes. *)
MODULE Start;

FROM SYSTEM IMPORT ADR;
FROM Sys IMPORT sys_write, sys_exit;

VAR
  msg: ARRAY [0 .. 63] OF CHAR;

PROCEDURE ["C"] _start;
VAR
  n: LONGCARD;
  written: LONGINT;
BEGIN
  msg := "Hello from freestanding Modula-2!";
  n := 0;
  WHILE msg[n] # 0C DO
    INC(n)
  END;
  msg[n] := CHR(10);
  written := sys_write(1, ADR(msg), n + 1);
  sys_exit(0)
END _start;

BEGIN
END Start.
