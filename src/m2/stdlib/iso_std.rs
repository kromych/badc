pub(super) const SYSCLOCK_DEF: &str = "
DEFINITION MODULE SysClock;

CONST
  maxSecondParts = 0;

TYPE
  Month = [1..12];
  Day = [1..31];
  Hour = [0..23];
  Min = [0..59];
  Sec = [0..59];
  Fraction = [0..maxSecondParts];
  UTCDiff = [-780..720];
  DateTime = RECORD
    year: CARDINAL;
    month: Month;
    day: Day;
    hour: Hour;
    minute: Min;
    second: Sec;
    fractions: Fraction;
    zone: UTCDiff;
    summerTimeFlag: BOOLEAN;
  END;

PROCEDURE CanGetClock(): BOOLEAN;
PROCEDURE CanSetClock(): BOOLEAN;
PROCEDURE IsValidDateTime(userData: DateTime): BOOLEAN;
PROCEDURE GetClock(VAR userData: DateTime);
PROCEDURE SetClock(userData: DateTime);

END SysClock.
";

pub(super) const SYSCLOCK_IMP: &str = "
IMPLEMENTATION MODULE SysClock;
IMPORT __M2RT;

PROCEDURE IsLeapYear(y: CARDINAL): BOOLEAN;
BEGIN
  RETURN ((y MOD 4) = 0) & (((y MOD 100) # 0) OR ((y MOD 400) = 0))
END IsLeapYear;

PROCEDURE DaysInMonth(y: CARDINAL; m: CARDINAL): CARDINAL;
BEGIN
  CASE m OF
    1, 3, 5, 7, 8, 10, 12: RETURN 31
  | 4, 6, 9, 11: RETURN 30
  | 2:
    IF IsLeapYear(y) THEN
      RETURN 29
    END;
    RETURN 28
  ELSE
    RETURN 0
  END
END DaysInMonth;

PROCEDURE CanGetClock(): BOOLEAN;
BEGIN
  RETURN __M2RT.Time() >= 0
END CanGetClock;

PROCEDURE CanSetClock(): BOOLEAN;
BEGIN
  RETURN FALSE
END CanSetClock;

PROCEDURE IsValidDateTime(userData: DateTime): BOOLEAN;
  VAR dim: CARDINAL;
BEGIN
  IF (userData.month < 1) OR (userData.month > 12) THEN RETURN FALSE END;
  dim := DaysInMonth(userData.year, userData.month);
  IF (userData.day < 1) OR (userData.day > dim) THEN RETURN FALSE END;
  IF userData.hour > 23 THEN RETURN FALSE END;
  IF userData.minute > 59 THEN RETURN FALSE END;
  IF userData.second > 59 THEN RETURN FALSE END;
  IF userData.fractions > maxSecondParts THEN RETURN FALSE END;
  IF (userData.zone < -780) OR (userData.zone > 720) THEN RETURN FALSE END;
  RETURN TRUE
END IsValidDateTime;

PROCEDURE GetClock(VAR userData: DateTime);
  VAR
    t, days, secOfDay, z, era, doe, yoe, y, doy, mp, d, m: LONGINT;
BEGIN
  t := __M2RT.Time();
  IF t < 0 THEN
    userData.year := 1970;
    userData.month := 1;
    userData.day := 1;
    userData.hour := 0;
    userData.minute := 0;
    userData.second := 0;
    userData.fractions := 0;
    userData.zone := 0;
    userData.summerTimeFlag := FALSE;
    RETURN
  END;
  days := t DIV 86400;
  secOfDay := t MOD 86400;
  z := days + 719468;
  era := z DIV 146097;
  doe := z - era * 146097;
  yoe := (doe - (doe DIV 1460) + (doe DIV 36524) - (doe DIV 146096)) DIV 365;
  y := yoe + era * 400;
  doy := doe - (365 * yoe + (yoe DIV 4) - (yoe DIV 100));
  mp := (5 * doy + 2) DIV 153;
  d := doy - ((153 * mp + 2) DIV 5) + 1;
  IF mp < 10 THEN
    m := mp + 3
  ELSE
    m := mp - 9
  END;
  IF m <= 2 THEN
    INC(y)
  END;
  userData.year := VAL(CARDINAL, y);
  userData.month := VAL(Month, m);
  userData.day := VAL(Day, d);
  userData.hour := VAL(Hour, secOfDay DIV 3600);
  userData.minute := VAL(Min, (secOfDay MOD 3600) DIV 60);
  userData.second := VAL(Sec, secOfDay MOD 60);
  userData.fractions := 0;
  userData.zone := 0;
  userData.summerTimeFlag := FALSE
END GetClock;

PROCEDURE SetClock(userData: DateTime);
BEGIN
END SetClock;

END SysClock.
";

pub(super) const TERMINATION_DEF: &str = "
DEFINITION MODULE TERMINATION;

PROCEDURE IsTerminating(): BOOLEAN;
PROCEDURE HasHalted(): BOOLEAN;

END TERMINATION.
";

pub(super) const TERMINATION_IMP: &str = "
IMPLEMENTATION MODULE TERMINATION;
IMPORT __M2RT;

PROCEDURE IsTerminating(): BOOLEAN;
BEGIN
  RETURN __M2RT.TermIsTerminating()
END IsTerminating;

PROCEDURE HasHalted(): BOOLEAN;
BEGIN
  RETURN __M2RT.TermHasHalted()
END HasHalted;

END TERMINATION.
";

pub(super) const CHARCLASS_DEF: &str = "
DEFINITION MODULE CharClass;

PROCEDURE IsNumeric(ch: CHAR): BOOLEAN;
PROCEDURE IsLetter(ch: CHAR): BOOLEAN;
PROCEDURE IsUpper(ch: CHAR): BOOLEAN;
PROCEDURE IsLower(ch: CHAR): BOOLEAN;
PROCEDURE IsControl(ch: CHAR): BOOLEAN;
PROCEDURE IsWhiteSpace(ch: CHAR): BOOLEAN;

END CharClass.
";

pub(super) const CHARCLASS_IMP: &str = "
IMPLEMENTATION MODULE CharClass;

PROCEDURE IsNumeric(ch: CHAR): BOOLEAN;
BEGIN
  RETURN (ch >= '0') & (ch <= '9')
END IsNumeric;

PROCEDURE IsUpper(ch: CHAR): BOOLEAN;
BEGIN
  RETURN (ch >= 'A') & (ch <= 'Z')
END IsUpper;

PROCEDURE IsLower(ch: CHAR): BOOLEAN;
BEGIN
  RETURN (ch >= 'a') & (ch <= 'z')
END IsLower;

PROCEDURE IsLetter(ch: CHAR): BOOLEAN;
BEGIN
  RETURN IsUpper(ch) OR IsLower(ch)
END IsLetter;

PROCEDURE IsControl(ch: CHAR): BOOLEAN;
BEGIN
  RETURN (ch < ' ') OR (ch = 177C)
END IsControl;

PROCEDURE IsWhiteSpace(ch: CHAR): BOOLEAN;
BEGIN
  RETURN (ch = ' ') OR (ch = 11C) OR (ch = 12C) OR (ch = 13C) OR (ch = 14C) OR (ch = 15C)
END IsWhiteSpace;

END CharClass.
";

pub(super) const TERMINAL_DEF: &str = "
DEFINITION MODULE Terminal;

PROCEDURE Read(VAR ch: CHAR);
PROCEDURE BusyRead(VAR ch: CHAR);
PROCEDURE ReadAgain;
PROCEDURE Write(ch: CHAR);
PROCEDURE WriteLn;
PROCEDURE WriteString(string: ARRAY OF CHAR);

END Terminal.
";

pub(super) const TERMINAL_IMP: &str = "
IMPLEMENTATION MODULE Terminal;
IMPORT __M2StdIO, __M2RT;

VAR
  lastCh: CHAR;
  hasLast: BOOLEAN;
  readAgainFlag: BOOLEAN;

PROCEDURE Read(VAR ch: CHAR);
  VAR c: INTEGER;
BEGIN
  IF readAgainFlag & hasLast THEN
    readAgainFlag := FALSE;
    ch := lastCh;
    RETURN
  END;
  c := __M2StdIO.Get();
  IF c < 0 THEN
    ch := 0C
  ELSE
    ch := CHR(c)
  END;
  lastCh := ch;
  hasLast := TRUE
END Read;

PROCEDURE BusyRead(VAR ch: CHAR);
BEGIN
  IF readAgainFlag & hasLast THEN
    readAgainFlag := FALSE;
    ch := lastCh
  ELSE
    ch := 0C
  END
END BusyRead;

PROCEDURE ReadAgain;
BEGIN
  IF hasLast THEN
    readAgainFlag := TRUE
  END
END ReadAgain;

PROCEDURE Write(ch: CHAR);
BEGIN
  __M2RT.PutChar(VAL(INTEGER, ORD(ch)))
END Write;

PROCEDURE WriteLn;
BEGIN
  __M2RT.PutChar(10)
END WriteLn;

PROCEDURE WriteString(string: ARRAY OF CHAR);
  VAR i: CARDINAL;
BEGIN
  FOR i := 0 TO HIGH(string) DO
    IF string[i] = 0C THEN RETURN END;
    __M2RT.PutChar(VAL(INTEGER, ORD(string[i])))
  END
END WriteString;

BEGIN
  lastCh := 0C;
  hasLast := FALSE;
  readAgainFlag := FALSE
END Terminal.
";

pub(super) const PROCESSES_DEF: &str = "
DEFINITION MODULE Processes;
IMPORT SYSTEM;

TYPE
  ProcessId;
  Parameter = SYSTEM.ADDRESS;
  Body = PROC;
  Urgency = INTEGER;
  Sources = CARDINAL;
  ProcessesExceptions = (
    passiveProgram,
    processError
  );

PROCEDURE Create(procBody: Body; extraSpace: CARDINAL;
                 procUrg: Urgency; procParams: Parameter;
                 VAR procId: ProcessId);

PROCEDURE Start(procBody: Body; extraSpace: CARDINAL;
                procUrg: Urgency; procParams: Parameter;
                VAR procId: ProcessId);

PROCEDURE StopMe;
PROCEDURE SuspendMe;
PROCEDURE Activate(procId: ProcessId);
PROCEDURE SuspendMeAndActivate(procId: ProcessId);
PROCEDURE Switch(procId: ProcessId; VAR info: Parameter);
PROCEDURE Wait;
PROCEDURE Attach(eventSource: Sources);
PROCEDURE Detach(eventSource: Sources);
PROCEDURE IsAttached(eventSource: Sources): BOOLEAN;
PROCEDURE Handler(eventSource: Sources): ProcessId;
PROCEDURE Me(): ProcessId;
PROCEDURE MyParam(): Parameter;
PROCEDURE UrgencyOf(procId: ProcessId): Urgency;
PROCEDURE ProcessesException(): ProcessesExceptions;
PROCEDURE IsProcessesException(): BOOLEAN;
PROCEDURE Reschedule;

END Processes.
";

pub(super) const PROCESSES_IMP: &str = "
IMPLEMENTATION MODULE Processes;
IMPORT SYSTEM, COROUTINES, Storage, EXCEPTIONS;

CONST
  MAX_PROCS = 64;
  MAX_SOURCES = 64;
  BASE_STACK = 16384;

  ST_FREE = 0;
  ST_READY = 1;
  ST_RUNNING = 2;
  ST_SUSPENDED = 3;
  ST_WAITING = 4;
  ST_STOPPED = 5;

TYPE
  ProcDesc = RECORD
    slot: CARDINAL;
    state: CARDINAL;
    coro: COROUTINES.COROUTINE;
    body: Body;
    param: Parameter;
    urgency: Urgency;
    workspace: SYSTEM.ADDRESS;
    wsSize: CARDINAL;
  END;
  ProcessId = POINTER TO ProcDesc;

VAR
  procs: ARRAY [0..MAX_PROCS - 1] OF ProcDesc;
  current: ProcessId;
  rrCursor: CARDINAL;
  handlers: ARRAY [0..MAX_SOURCES - 1] OF ProcessId;
  attached: ARRAY [0..MAX_SOURCES - 1] OF BOOLEAN;
  excSource: EXCEPTIONS.ExceptionSource;
  pendingFreeWs: SYSTEM.ADDRESS;
  pendingFreeSize: CARDINAL;
  initIdx: CARDINAL;

PROCEDURE ReapPending;
  VAR ws: SYSTEM.ADDRESS; sz: CARDINAL;
BEGIN
  IF pendingFreeWs # NIL THEN
    ws := pendingFreeWs;
    sz := pendingFreeSize;
    pendingFreeWs := NIL;
    pendingFreeSize := 0;
    Storage.DEALLOCATE(ws, sz)
  END
END ReapPending;

PROCEDURE HasLiveOther(): BOOLEAN;
  VAR i: CARDINAL;
BEGIN
  FOR i := 0 TO MAX_PROCS - 1 DO
    IF (procs[i].state = ST_SUSPENDED) OR (procs[i].state = ST_WAITING) THEN
      RETURN TRUE
    END
  END;
  RETURN FALSE
END HasLiveOther;

PROCEDURE RaiseExc(e: ProcessesExceptions);
BEGIN
  IF e = passiveProgram THEN
    EXCEPTIONS.RAISE(excSource, ORD(e), 'Processes: passive program')
  ELSE
    EXCEPTIONS.RAISE(excSource, ORD(e), 'Processes: process error')
  END
END RaiseExc;

PROCEDURE PickNext(): ProcessId;
  VAR
    i, idx, bestIdx: CARDINAL;
    found: BOOLEAN;
    bestUrg: Urgency;
BEGIN
  found := FALSE;
  bestIdx := 0;
  bestUrg := MIN(Urgency);
  FOR i := 1 TO MAX_PROCS DO
    idx := (rrCursor + i) MOD MAX_PROCS;
    IF procs[idx].state = ST_READY THEN
      IF ~found OR (procs[idx].urgency > bestUrg) THEN
        found := TRUE;
        bestIdx := idx;
        bestUrg := procs[idx].urgency
      END
    END
  END;
  IF ~found THEN
    RETURN NIL
  END;
  rrCursor := bestIdx;
  RETURN SYSTEM.ADR(procs[bestIdx])
END PickNext;

PROCEDURE TransferTo(next: ProcessId);
  VAR prev: ProcessId;
BEGIN
  IF next = NIL THEN
    RETURN
  END;
  IF next = current THEN
    current^.state := ST_RUNNING;
    RETURN
  END;
  prev := current;
  current := next;
  current^.state := ST_RUNNING;
  COROUTINES.TRANSFER(prev^.coro, next^.coro);
  ReapPending
END TransferTo;

PROCEDURE ProcTrampoline;
  VAR b: Body;
BEGIN
  ReapPending;
  b := current^.body;
  b();
  StopMe
END ProcTrampoline;

PROCEDURE Create(procBody: Body; extraSpace: CARDINAL;
                 procUrg: Urgency; procParams: Parameter;
                 VAR procId: ProcessId);
  VAR
    i, wsSize: CARDINAL;
    found: BOOLEAN;
    ws: SYSTEM.ADDRESS;
    p: ProcessId;
BEGIN
  ReapPending;
  IF (procBody = NIL) OR (extraSpace > MAX(CARDINAL) - BASE_STACK) THEN
    procId := NIL;
    RaiseExc(processError);
    RETURN
  END;
  found := FALSE;
  i := 1;
  WHILE (i < MAX_PROCS) & ~found DO
    IF (procs[i].state = ST_FREE) OR (procs[i].state = ST_STOPPED) THEN
      found := TRUE
    ELSE
      INC(i)
    END
  END;
  IF ~found THEN
    procId := NIL;
    RaiseExc(processError);
    RETURN
  END;
  p := SYSTEM.ADR(procs[i]);
  IF (p^.state = ST_STOPPED) & (p^.workspace # NIL) THEN
    Storage.DEALLOCATE(p^.workspace, p^.wsSize)
  END;
  wsSize := BASE_STACK + extraSpace;
  Storage.ALLOCATE(ws, wsSize);
  IF ws = NIL THEN
    procId := NIL;
    RaiseExc(processError);
    RETURN
  END;
  p^.slot := i;
  p^.state := ST_SUSPENDED;
  p^.body := procBody;
  p^.param := procParams;
  p^.urgency := procUrg;
  p^.workspace := ws;
  p^.wsSize := wsSize;
  COROUTINES.NEWCOROUTINE(ProcTrampoline, ws, wsSize, p^.coro, 0);
  procId := p
END Create;

PROCEDURE Start(procBody: Body; extraSpace: CARDINAL;
                procUrg: Urgency; procParams: Parameter;
                VAR procId: ProcessId);
BEGIN
  Create(procBody, extraSpace, procUrg, procParams, procId);
  IF procId # NIL THEN
    Activate(procId)
  END
END Start;

PROCEDURE StopMe;
  VAR
    next: ProcessId;
    i: CARDINAL;
BEGIN
  FOR i := 0 TO MAX_SOURCES - 1 DO
    IF attached[i] & (handlers[i] = current) THEN
      Detach(i)
    END
  END;
  current^.state := ST_STOPPED;
  next := PickNext();
  IF next = NIL THEN
    IF HasLiveOther() THEN
      current^.state := ST_RUNNING;
      RaiseExc(passiveProgram);
      RETURN
    END;
    HALT(0)
  END;
  IF current^.workspace # NIL THEN
    ReapPending;
    pendingFreeWs := current^.workspace;
    pendingFreeSize := current^.wsSize;
    current^.workspace := NIL;
    current^.wsSize := 0
  END;
  TransferTo(next)
END StopMe;

PROCEDURE SuspendMe;
  VAR next: ProcessId;
BEGIN
  current^.state := ST_SUSPENDED;
  next := PickNext();
  IF next = NIL THEN
    current^.state := ST_RUNNING;
    RaiseExc(passiveProgram);
    RETURN
  END;
  TransferTo(next)
END SuspendMe;

PROCEDURE Activate(procId: ProcessId);
BEGIN
  IF procId = NIL THEN RETURN END;
  IF (procId^.state = ST_SUSPENDED) OR (procId^.state = ST_WAITING) THEN
    procId^.state := ST_READY;
    IF procId^.urgency > current^.urgency THEN
      current^.state := ST_READY;
      rrCursor := procId^.slot;
      TransferTo(procId)
    END
  END
END Activate;

PROCEDURE SuspendMeAndActivate(procId: ProcessId);
  VAR next: ProcessId;
BEGIN
  current^.state := ST_SUSPENDED;
  IF (procId # NIL) & ((procId^.state = ST_SUSPENDED) OR (procId^.state = ST_WAITING)) THEN
    procId^.state := ST_READY
  END;
  next := PickNext();
  IF next = NIL THEN
    current^.state := ST_RUNNING;
    RaiseExc(passiveProgram);
    RETURN
  END;
  TransferTo(next)
END SuspendMeAndActivate;

PROCEDURE Switch(procId: ProcessId; VAR info: Parameter);
  VAR target: ProcessId;
BEGIN
  IF (procId = NIL) OR (procId^.state = ST_FREE) OR (procId^.state = ST_STOPPED) THEN
    RaiseExc(processError);
    RETURN
  END;
  target := procId;
  target^.param := info;
  current^.state := ST_SUSPENDED;
  rrCursor := target^.slot;
  TransferTo(target);
  info := current^.param
END Switch;

PROCEDURE Reschedule;
  VAR next: ProcessId;
BEGIN
  current^.state := ST_READY;
  next := PickNext();
  IF (next # NIL) & (next # current) THEN
    TransferTo(next)
  ELSE
    current^.state := ST_RUNNING
  END
END Reschedule;

PROCEDURE Wait;
  VAR next: ProcessId;
BEGIN
  current^.state := ST_WAITING;
  next := PickNext();
  IF next # NIL THEN
    TransferTo(next)
  ELSE
    current^.state := ST_RUNNING
  END
END Wait;

PROCEDURE Attach(eventSource: Sources);
BEGIN
  IF eventSource < MAX_SOURCES THEN
    handlers[eventSource] := current;
    attached[eventSource] := TRUE;
    COROUTINES.ATTACH(eventSource)
  END
END Attach;

PROCEDURE Detach(eventSource: Sources);
BEGIN
  IF eventSource < MAX_SOURCES THEN
    handlers[eventSource] := NIL;
    attached[eventSource] := FALSE;
    COROUTINES.DETACH(eventSource)
  END
END Detach;

PROCEDURE IsAttached(eventSource: Sources): BOOLEAN;
BEGIN
  IF eventSource < MAX_SOURCES THEN
    RETURN attached[eventSource]
  END;
  RETURN FALSE
END IsAttached;

PROCEDURE Handler(eventSource: Sources): ProcessId;
BEGIN
  IF (eventSource < MAX_SOURCES) & attached[eventSource] THEN
    RETURN handlers[eventSource]
  END;
  RETURN NIL
END Handler;

PROCEDURE Me(): ProcessId;
BEGIN
  RETURN current
END Me;

PROCEDURE MyParam(): Parameter;
BEGIN
  RETURN current^.param
END MyParam;

PROCEDURE UrgencyOf(procId: ProcessId): Urgency;
BEGIN
  IF procId = NIL THEN RETURN 0 END;
  RETURN procId^.urgency
END UrgencyOf;

PROCEDURE IsProcessesException(): BOOLEAN;
BEGIN
  RETURN EXCEPTIONS.IsCurrentSource(excSource)
END IsProcessesException;

PROCEDURE ProcessesException(): ProcessesExceptions;
BEGIN
  RETURN VAL(ProcessesExceptions, EXCEPTIONS.CurrentNumber(excSource))
END ProcessesException;

BEGIN
  EXCEPTIONS.AllocateSource(excSource);
  pendingFreeWs := NIL;
  pendingFreeSize := 0;
  FOR initIdx := 0 TO MAX_PROCS - 1 DO
    procs[initIdx].slot := initIdx;
    procs[initIdx].state := ST_FREE;
    procs[initIdx].coro := NIL;
    procs[initIdx].param := NIL;
    procs[initIdx].urgency := 0;
    procs[initIdx].workspace := NIL;
    procs[initIdx].wsSize := 0
  END;
  FOR initIdx := 0 TO MAX_SOURCES - 1 DO
    handlers[initIdx] := NIL;
    attached[initIdx] := FALSE
  END;
  procs[0].state := ST_RUNNING;
  procs[0].coro := COROUTINES.CURRENT();
  current := SYSTEM.ADR(procs[0]);
  rrCursor := 0
FINALLY
  ReapPending;
  FOR initIdx := 1 TO MAX_PROCS - 1 DO
    IF (procs[initIdx].workspace # NIL) & (SYSTEM.ADR(procs[initIdx]) # current) THEN
      Storage.DEALLOCATE(procs[initIdx].workspace, procs[initIdx].wsSize)
    END
  END
END Processes.
";
