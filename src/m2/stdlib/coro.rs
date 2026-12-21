pub(super) const COROUTINES_DEF: &str = "
DEFINITION MODULE COROUTINES;
IMPORT SYSTEM;

TYPE
  COROUTINE;
  INTERRUPTSOURCE = CARDINAL;
  PROTECTION = [0..32767];

PROCEDURE NEWCOROUTINE(procBody: PROC; workspace: SYSTEM.ADDRESS;
                       size: CARDINAL; VAR cr: COROUTINE;
                       [initProtection: PROTECTION = 0]);

PROCEDURE TRANSFER(VAR from: COROUTINE; to: COROUTINE);

PROCEDURE IOTRANSFER(VAR from: COROUTINE; to: COROUTINE);

PROCEDURE ATTACH(source: INTERRUPTSOURCE);

PROCEDURE DETACH(source: INTERRUPTSOURCE);

PROCEDURE IsATTACHED(source: INTERRUPTSOURCE): BOOLEAN;

PROCEDURE HANDLER(source: INTERRUPTSOURCE): COROUTINE;

PROCEDURE CURRENT(): COROUTINE;

PROCEDURE LISTEN(p: PROTECTION);

PROCEDURE PROT(): PROTECTION;

END COROUTINES.
";

pub(super) const COROUTINES_IMP: &str = "
IMPLEMENTATION MODULE COROUTINES;
IMPORT SYSTEM, __M2RT;

CONST
  MaxSources = 64;
  MinWorkspace = 512;

TYPE
  CoroDesc = RECORD
    ctx: ARRAY [0..35] OF LONGCARD;
    body: PROC;
    prot: INTEGER;
  END;
  COROUTINE = POINTER TO CoroDesc;

VAR
  mainCoro: CoroDesc;
  currentCoro: COROUTINE;
  handlers: ARRAY [0..MaxSources - 1] OF COROUTINE;
  attached: ARRAY [0..MaxSources - 1] OF BOOLEAN;
  i: CARDINAL;
  ending: BOOLEAN;
  endMessage: ARRAY [0..255] OF CHAR;

(* Report an exception a coroutine left unhandled as the program body
   reports one, its message on standard error, and stop. *)
PROCEDURE ReportAndHalt;
  VAR
    note: ARRAY [0..19] OF CHAR;
    len: CARDINAL;
    nl: CHAR;
BEGIN
  note := 'uncaught exception: ';
  nl := 12C;
  len := 0;
  WHILE (len <= HIGH(endMessage)) & (endMessage[len] # 0C) DO INC(len) END;
  IF __M2RT.WriteFd(2, SYSTEM.ADR(note), VAL(LONGCARD, SIZE(note))) < 0 THEN END;
  IF __M2RT.WriteFd(2, SYSTEM.ADR(endMessage), VAL(LONGCARD, len)) < 0 THEN END;
  IF __M2RT.WriteFd(2, SYSTEM.ADR(nl), 1) < 0 THEN END;
  HALT(1)
END ReportAndHalt;

PROCEDURE CoroTrampoline;
  VAR
    cur: COROUTINE;
    body: PROC;
BEGIN
  cur := currentCoro;
  __M2RT.ProtSet(cur^.prot);
  body := cur^.body;
  body();
  (* A coroutine's body does not return: coException. *)
  __M2RT.M2Trap(13)
EXCEPT
  (* Nothing below the trampoline handles what the body left unhandled.
     The main coroutine reports it and stops, on the thread's own stack: a
     workspace may hold too little for the C library's write. *)
  __M2RT.ExcGetMessage(SYSTEM.ADR(endMessage), SIZE(endMessage));
  ending := TRUE;
  currentCoro := SYSTEM.ADR(mainCoro);
  __M2RT.CoroSwitch(SYSTEM.ADR(cur^.ctx), SYSTEM.ADR(mainCoro.ctx))
END CoroTrampoline;

PROCEDURE NEWCOROUTINE(procBody: PROC; workspace: SYSTEM.ADDRESS;
                       size: CARDINAL; VAR cr: COROUTINE;
                       [initProtection: PROTECTION = 0]);
  VAR
    raw, aligned, descRaw, descSize, stackStart, endAddr, stackSize: LONGCARD;
    desc: COROUTINE;
BEGIN
  IF (workspace = NIL) OR (size < MinWorkspace) THEN
    __M2RT.M2Trap(13);
    RETURN
  END;
  raw := SYSTEM.CAST(LONGCARD, workspace);
  endAddr := raw + VAL(LONGCARD, size);
  aligned := (raw + 15) - ((raw + 15) MOD 16);
  descRaw := VAL(LONGCARD, SYSTEM.TSIZE(CoroDesc));
  descSize := (descRaw + 15) - ((descRaw + 15) MOD 16);
  stackStart := aligned + descSize;
  IF stackStart + 128 > endAddr THEN
    __M2RT.M2Trap(13);
    RETURN
  END;
  stackSize := endAddr - stackStart;
  desc := SYSTEM.CAST(COROUTINE, aligned);
  desc^.body := procBody;
  desc^.prot := VAL(INTEGER, initProtection);
  __M2RT.CoroInit(
    SYSTEM.ADR(desc^.ctx),
    CoroTrampoline,
    SYSTEM.CAST(SYSTEM.ADDRESS, stackStart),
    stackSize
  );
  cr := desc
END NEWCOROUTINE;

PROCEDURE TRANSFER(VAR from: COROUTINE; to: COROUTINE);
  VAR prev: COROUTINE;
BEGIN
  IF to = NIL THEN
    __M2RT.M2Trap(13);
    RETURN
  END;
  prev := currentCoro;
  prev^.prot := __M2RT.ProtGet();
  from := prev;
  IF prev # to THEN
    currentCoro := to;
    __M2RT.ProtSet(to^.prot);
    __M2RT.CoroSwitch(SYSTEM.ADR(prev^.ctx), SYSTEM.ADR(to^.ctx))
  END;
  IF ending THEN ReportAndHalt END;
  __M2RT.ProtSet(currentCoro^.prot)
END TRANSFER;

PROCEDURE IOTRANSFER(VAR from: COROUTINE; to: COROUTINE);
BEGIN
  TRANSFER(from, to)
END IOTRANSFER;

PROCEDURE ATTACH(source: INTERRUPTSOURCE);
BEGIN
  IF source < MaxSources THEN
    handlers[source] := currentCoro;
    attached[source] := TRUE
  END
END ATTACH;

PROCEDURE DETACH(source: INTERRUPTSOURCE);
BEGIN
  IF source < MaxSources THEN
    handlers[source] := NIL;
    attached[source] := FALSE
  END
END DETACH;

PROCEDURE IsATTACHED(source: INTERRUPTSOURCE): BOOLEAN;
BEGIN
  IF source < MaxSources THEN
    RETURN attached[source]
  END;
  RETURN FALSE
END IsATTACHED;

PROCEDURE HANDLER(source: INTERRUPTSOURCE): COROUTINE;
BEGIN
  IF (source < MaxSources) & attached[source] THEN
    RETURN handlers[source]
  END;
  RETURN NIL
END HANDLER;

PROCEDURE CURRENT(): COROUTINE;
BEGIN
  RETURN currentCoro
END CURRENT;

PROCEDURE LISTEN(p: PROTECTION);
  VAR saved: INTEGER;
BEGIN
  saved := __M2RT.ProtGet();
  __M2RT.ProtSet(VAL(INTEGER, p));
  __M2RT.ProtSet(saved)
END LISTEN;

PROCEDURE PROT(): PROTECTION;
  VAR p: INTEGER;
BEGIN
  p := __M2RT.ProtGet();
  IF p < 0 THEN
    RETURN 0
  END;
  RETURN VAL(PROTECTION, p)
END PROT;

BEGIN
  currentCoro := SYSTEM.ADR(mainCoro);
  mainCoro.prot := __M2RT.ProtGet();
  FOR i := 0 TO MaxSources - 1 DO
    handlers[i] := NIL;
    attached[i] := FALSE
  END
END COROUTINES.
";
