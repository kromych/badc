pub(super) const COROUTINES_DEF: &str = "
DEFINITION MODULE COROUTINES;
IMPORT SYSTEM;

TYPE
  COROUTINE;
  INTERRUPTSOURCE = CARDINAL;
  PROTECTION = [0..32767];

PROCEDURE NEWCOROUTINE(procBody: PROC; workspace: SYSTEM.ADDRESS;
                       size: CARDINAL; VAR cr: COROUTINE;
                       initProtection: PROTECTION);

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
    ctx: ARRAY [0..31] OF LONGCARD;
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

PROCEDURE CoroTrampoline;
  VAR
    cur: COROUTINE;
    body: PROC;
BEGIN
  cur := currentCoro;
  __M2RT.ProtSet(cur^.prot);
  body := cur^.body;
  body();
  HALT(1)
EXCEPT
  HALT(1)
END CoroTrampoline;

PROCEDURE NEWCOROUTINE(procBody: PROC; workspace: SYSTEM.ADDRESS;
                       size: CARDINAL; VAR cr: COROUTINE;
                       initProtection: PROTECTION);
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
