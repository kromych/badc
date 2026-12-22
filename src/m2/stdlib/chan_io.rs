pub(super) const CHANCONSTS_DEF: &str = "
DEFINITION MODULE ChanConsts;

TYPE
  ChanFlags = (
    readFlag,
    writeFlag,
    oldFlag,
    textFlag,
    rawFlag,
    interactiveFlag,
    echoFlag
  );
  FlagSet = SET OF ChanFlags;
  OpenResults = (
    opened,
    wrongNameFormat,
    wrongFlags,
    tooManyOpen,
    outOfChans,
    wrongPermissions,
    noRoomOnDevice,
    noSuchFile,
    fileExists,
    wrongFileType,
    noTextOperations,
    noRawOperations,
    noMixedOperations,
    alreadyOpen,
    otherProblem
  );

CONST
  read = FlagSet{readFlag};
  write = FlagSet{writeFlag};
  old = FlagSet{oldFlag};
  text = FlagSet{textFlag};
  raw = FlagSet{rawFlag};
  interactive = FlagSet{interactiveFlag};
  echo = FlagSet{echoFlag};

END ChanConsts.
";

pub(super) const CHANCONSTS_IMP: &str = "
IMPLEMENTATION MODULE ChanConsts;
END ChanConsts.
";

pub(super) const M2CHAN_DEF: &str = "
DEFINITION MODULE __M2Chan;
FROM SYSTEM IMPORT ADDRESS;
FROM IOConsts IMPORT ReadResults;
FROM ChanConsts IMPORT FlagSet, OpenResults;

PROCEDURE AllocStd(isOut: BOOLEAN): LONGCARD;
PROCEDURE AllocStdErr(): LONGCARD;
PROCEDURE AllocNull(): LONGCARD;
PROCEDURE AllocMem(): LONGCARD;
PROCEDURE AllocTerm(flags: FlagSet): LONGCARD;
PROCEDURE SetMemData(slot: LONGCARD; ptr: ADDRESS; len: CARDINAL);
PROCEDURE OpenFile(name: ARRAY OF CHAR; mode: ARRAY OF CHAR;
                   checkNotExists: BOOLEAN; flags: FlagSet; tag: CARDINAL;
                   VAR slot: LONGCARD; VAR res: OpenResults);
PROCEDURE TruncateSlot(slot: LONGCARD): BOOLEAN;
PROCEDURE CloseSlot(slot: LONGCARD);
PROCEDURE IsFileTag(slot: LONGCARD; tag: CARDINAL): BOOLEAN;
PROCEDURE IsTerm(slot: LONGCARD): BOOLEAN;
PROCEDURE GetSlotName(slot: LONGCARD; VAR s: ARRAY OF CHAR);
PROCEDURE ResetSlotState(slot: LONGCARD);
PROCEDURE SeekSlot(slot: LONGCARD; offset: LONGINT; whence: INTEGER): INTEGER;
PROCEDURE TellSlot(slot: LONGCARD): LONGINT;
PROCEDURE GetFlags(slot: LONGCARD): FlagSet;
PROCEDURE SetFlags(slot: LONGCARD; flags: FlagSet);
PROCEDURE GetResult(slot: LONGCARD): ReadResults;
PROCEDURE SetResult(slot: LONGCARD; r: ReadResults);
PROCEDURE Peek(slot: LONGCARD): INTEGER;
PROCEDURE Drop(slot: LONGCARD);
PROCEDURE Get(slot: LONGCARD): INTEGER;
PROCEDURE PutByte(slot: LONGCARD; b: INTEGER);
PROCEDURE FlushSlot(slot: LONGCARD);
PROCEDURE RawReadBytes(slot: LONGCARD; to: ADDRESS; maxBytes: CARDINAL; VAR nRead: CARDINAL);
PROCEDURE RawWriteBytes(slot: LONGCARD; from: ADDRESS; count: CARDINAL);
PROCEDURE RegisterLink(p: ADDRESS): BOOLEAN;
PROCEDURE UnregisterLink(p: ADDRESS);
PROCEDURE IsLink(slot: LONGCARD): BOOLEAN;
PROCEDURE RaiseChanExc(num: CARDINAL; msg: ARRAY OF CHAR);
PROCEDURE IsChanExc(): BOOLEAN;
PROCEDURE ChanExcNum(): CARDINAL;

END __M2Chan.
";

pub(super) const M2CHAN_IMP: &str = "
IMPLEMENTATION MODULE __M2Chan;
FROM SYSTEM IMPORT ADDRESS, ADR, CAST;
FROM IOConsts IMPORT ReadResults;
FROM ChanConsts IMPORT ChanFlags, FlagSet, OpenResults;
IMPORT ChanConsts, EXCEPTIONS, __M2RT, __M2StdIO;

CONST
  MAX_SLOTS = 64;
  MAX_LINKS = 128;
  KIND_FREE = 0;
  KIND_FILE = 1;
  KIND_MEM = 2;
  KIND_STDIN = 3;
  KIND_STDOUT = 4;
  KIND_NULL = 5;
  KIND_STDERR = 6;
  KIND_TERM = 7;

  DIR_NONE = 0;
  DIR_READ = 1;
  DIR_WRITE = 2;

TYPE
  BytePtr = POINTER TO CHAR;
  SlotRec = RECORD
    kind: CARDINAL;
    tag: CARDINAL;
    lastDir: CARDINAL;
    fp: ADDRESS;
    pathPtr: ADDRESS;
    flags: FlagSet;
    hasPeek: BOOLEAN;
    peekVal: INTEGER;
    res: ReadResults;
    memPos: CARDINAL;
    memLen: CARDINAL;
    memPtr: ADDRESS;
  END;

VAR
  slots: ARRAY [1..MAX_SLOTS] OF SlotRec;
  linkChans: ARRAY [1..MAX_LINKS] OF ADDRESS;
  chanExcSrc: EXCEPTIONS.ExceptionSource;

PROCEDURE Valid(slot: LONGCARD): BOOLEAN;
BEGIN
  RETURN (slot >= 1) & (slot <= MAX_SLOTS) & (slots[VAL(CARDINAL, slot)].kind # KIND_FREE)
END Valid;

PROCEDURE FindFree(): LONGCARD;
  VAR i: CARDINAL;
BEGIN
  FOR i := 1 TO MAX_SLOTS DO
    IF slots[i].kind = KIND_FREE THEN
      RETURN VAL(LONGCARD, i)
    END
  END;
  RETURN 0
END FindFree;

PROCEDURE ResetSlot(idx: CARDINAL);
BEGIN
  slots[idx].kind := KIND_FREE;
  slots[idx].tag := 0;
  slots[idx].lastDir := DIR_NONE;
  slots[idx].fp := NIL;
  slots[idx].pathPtr := NIL;
  slots[idx].flags := FlagSet{};
  slots[idx].hasPeek := FALSE;
  slots[idx].peekVal := 0;
  slots[idx].res := notKnown;
  slots[idx].memPos := 0;
  slots[idx].memLen := 0;
  slots[idx].memPtr := NIL
END ResetSlot;

PROCEDURE AllocFileTagged(fp: ADDRESS; flags: FlagSet; tag: CARDINAL): LONGCARD;
  VAR s: LONGCARD; idx: CARDINAL;
BEGIN
  s := FindFree();
  IF s = 0 THEN RETURN 0 END;
  idx := VAL(CARDINAL, s);
  ResetSlot(idx);
  slots[idx].kind := KIND_FILE;
  slots[idx].tag := tag;
  slots[idx].fp := fp;
  slots[idx].flags := flags;
  RETURN s
END AllocFileTagged;

PROCEDURE AllocStd(isOut: BOOLEAN): LONGCARD;
  VAR s: LONGCARD; idx: CARDINAL;
BEGIN
  s := FindFree();
  IF s = 0 THEN RETURN 0 END;
  idx := VAL(CARDINAL, s);
  ResetSlot(idx);
  IF isOut THEN
    slots[idx].kind := KIND_STDOUT;
    slots[idx].flags := FlagSet{writeFlag, textFlag}
  ELSE
    slots[idx].kind := KIND_STDIN;
    slots[idx].flags := FlagSet{readFlag, textFlag}
  END;
  RETURN s
END AllocStd;

PROCEDURE AllocStdErr(): LONGCARD;
  VAR s: LONGCARD; idx: CARDINAL;
BEGIN
  s := FindFree();
  IF s = 0 THEN RETURN 0 END;
  idx := VAL(CARDINAL, s);
  ResetSlot(idx);
  slots[idx].kind := KIND_STDERR;
  slots[idx].flags := FlagSet{writeFlag, textFlag};
  RETURN s
END AllocStdErr;

PROCEDURE AllocNull(): LONGCARD;
  VAR s: LONGCARD; idx: CARDINAL;
BEGIN
  s := FindFree();
  IF s = 0 THEN RETURN 0 END;
  idx := VAL(CARDINAL, s);
  ResetSlot(idx);
  slots[idx].kind := KIND_NULL;
  slots[idx].flags := FlagSet{readFlag, writeFlag, textFlag, rawFlag};
  RETURN s
END AllocNull;

PROCEDURE AllocMem(): LONGCARD;
  VAR s: LONGCARD; idx: CARDINAL;
BEGIN
  s := FindFree();
  IF s = 0 THEN RETURN 0 END;
  idx := VAL(CARDINAL, s);
  ResetSlot(idx);
  slots[idx].kind := KIND_MEM;
  slots[idx].flags := FlagSet{readFlag, textFlag};
  RETURN s
END AllocMem;

PROCEDURE AllocTerm(flags: FlagSet): LONGCARD;
  VAR s: LONGCARD; idx: CARDINAL;
BEGIN
  s := FindFree();
  IF s = 0 THEN RETURN 0 END;
  idx := VAL(CARDINAL, s);
  ResetSlot(idx);
  slots[idx].kind := KIND_TERM;
  slots[idx].flags := flags;
  RETURN s
END AllocTerm;

PROCEDURE SetMemData(slot: LONGCARD; ptr: ADDRESS; len: CARDINAL);
  VAR
    idx, i: CARDINAL;
    sp, dp: BytePtr;
    srcAddr, dstAddr: LONGCARD;
    buf: ADDRESS;
BEGIN
  IF ~Valid(slot) THEN RETURN END;
  idx := VAL(CARDINAL, slot);
  IF slots[idx].memPtr # NIL THEN
    __M2RT.Free(slots[idx].memPtr);
    slots[idx].memPtr := NIL
  END;
  slots[idx].memPos := 0;
  slots[idx].memLen := 0;
  slots[idx].hasPeek := FALSE;
  slots[idx].res := notKnown;
  IF len = 0 THEN RETURN END;
  buf := __M2RT.Malloc(VAL(LONGCARD, len));
  IF buf = NIL THEN RETURN END;
  srcAddr := CAST(LONGCARD, ptr);
  dstAddr := CAST(LONGCARD, buf);
  i := 0;
  WHILE i < len DO
    sp := CAST(BytePtr, srcAddr + VAL(LONGCARD, i));
    dp := CAST(BytePtr, dstAddr + VAL(LONGCARD, i));
    dp^ := sp^;
    INC(i)
  END;
  slots[idx].memPtr := buf;
  slots[idx].memLen := len
END SetMemData;

PROCEDURE OpenFile(name: ARRAY OF CHAR; mode: ARRAY OF CHAR;
                   checkNotExists: BOOLEAN; flags: FlagSet; tag: CARDINAL;
                   VAR slot: LONGCARD; VAR res: OpenResults);
  VAR
    pathBuf: ARRAY [0..1023] OF CHAR;
    modeBuf: ARRAY [0..7] OF CHAR;
    probeMode: ARRAY [0..3] OF CHAR;
    i, j, lim, mlim, idx: CARDINAL;
    fp, probe, pcopy: ADDRESS;
    dp: BytePtr;
    dstAddr: LONGCARD;
    rc: INTEGER;
BEGIN
  slot := 0;
  lim := HIGH(name) + 1;
  i := 0;
  WHILE (i < lim) & (name[i] # 0C) DO
    IF i >= 1023 THEN
      res := ChanConsts.wrongNameFormat;
      RETURN
    END;
    pathBuf[i] := name[i];
    INC(i)
  END;
  pathBuf[i] := 0C;
  IF i = 0 THEN
    res := ChanConsts.wrongNameFormat;
    RETURN
  END;
  IF checkNotExists THEN
    probeMode := 'rb';
    probe := __M2RT.FOpen(ADR(pathBuf[0]), ADR(probeMode[0]));
    IF probe # NIL THEN
      rc := __M2RT.FClose(probe);
      res := ChanConsts.fileExists;
      RETURN
    END
  END;
  mlim := HIGH(mode) + 1;
  IF mlim > 7 THEN mlim := 7 END;
  j := 0;
  WHILE (j < mlim) & (mode[j] # 0C) DO
    modeBuf[j] := mode[j];
    INC(j)
  END;
  modeBuf[j] := 0C;
  fp := __M2RT.FOpen(ADR(pathBuf[0]), ADR(modeBuf[0]));
  IF fp = NIL THEN
    IF modeBuf[0] = 'r' THEN
      res := ChanConsts.noSuchFile
    ELSE
      res := ChanConsts.otherProblem
    END;
    RETURN
  END;
  slot := AllocFileTagged(fp, flags, tag);
  IF slot = 0 THEN
    rc := __M2RT.FClose(fp);
    res := ChanConsts.tooManyOpen;
    RETURN
  END;
  pcopy := __M2RT.Malloc(VAL(LONGCARD, i + 1));
  IF pcopy # NIL THEN
    dstAddr := CAST(LONGCARD, pcopy);
    FOR j := 0 TO i DO
      dp := CAST(BytePtr, dstAddr + VAL(LONGCARD, j));
      dp^ := pathBuf[j]
    END;
    idx := VAL(CARDINAL, slot);
    slots[idx].pathPtr := pcopy
  END;
  res := ChanConsts.opened
END OpenFile;

PROCEDURE TruncateSlot(slot: LONGCARD): BOOLEAN;
  VAR
    idx: CARDINAL;
    rc: INTEGER;
    modeBuf: ARRAY [0..3] OF CHAR;
    fp: ADDRESS;
BEGIN
  IF ~Valid(slot) THEN RETURN FALSE END;
  idx := VAL(CARDINAL, slot);
  IF (slots[idx].kind # KIND_FILE) OR (slots[idx].fp = NIL) THEN RETURN FALSE END;
  IF slots[idx].pathPtr # NIL THEN
    rc := __M2RT.FClose(slots[idx].fp);
    slots[idx].fp := NIL;
    modeBuf := 'w+b';
    fp := __M2RT.FOpen(slots[idx].pathPtr, ADR(modeBuf[0]));
    slots[idx].fp := fp;
    slots[idx].hasPeek := FALSE;
    slots[idx].lastDir := DIR_NONE;
    slots[idx].res := notKnown;
    RETURN fp # NIL
  END;
  __M2RT.FlushStream(slots[idx].fp);
  rc := SeekSlot(slot, 0, 0);
  RETURN rc = 0
END TruncateSlot;

PROCEDURE CloseSlot(slot: LONGCARD);
  VAR idx: CARDINAL; rc: INTEGER;
BEGIN
  IF ~Valid(slot) THEN RETURN END;
  idx := VAL(CARDINAL, slot);
  IF (slots[idx].kind = KIND_FILE) & (slots[idx].fp # NIL) THEN
    rc := __M2RT.FClose(slots[idx].fp);
    slots[idx].fp := NIL
  END;
  IF slots[idx].memPtr # NIL THEN
    __M2RT.Free(slots[idx].memPtr);
    slots[idx].memPtr := NIL
  END;
  IF slots[idx].pathPtr # NIL THEN
    __M2RT.Free(slots[idx].pathPtr);
    slots[idx].pathPtr := NIL
  END;
  ResetSlot(idx)
END CloseSlot;

PROCEDURE IsFileTag(slot: LONGCARD; tag: CARDINAL): BOOLEAN;
  VAR idx: CARDINAL;
BEGIN
  IF ~Valid(slot) THEN RETURN FALSE END;
  idx := VAL(CARDINAL, slot);
  RETURN (slots[idx].kind = KIND_FILE) & (slots[idx].tag = tag)
END IsFileTag;

PROCEDURE IsTerm(slot: LONGCARD): BOOLEAN;
BEGIN
  IF ~Valid(slot) THEN RETURN FALSE END;
  RETURN slots[VAL(CARDINAL, slot)].kind = KIND_TERM
END IsTerm;

PROCEDURE CopyLitName(src: ARRAY OF CHAR; VAR dst: ARRAY OF CHAR);
  VAR i, len, cap: CARDINAL;
BEGIN
  len := LENGTH(src);
  cap := HIGH(dst) + 1;
  i := 0;
  WHILE (i < len) & (i < cap) DO
    dst[i] := src[i];
    INC(i)
  END;
  IF i < cap THEN
    dst[i] := 0C
  END
END CopyLitName;

PROCEDURE GetSlotName(slot: LONGCARD; VAR s: ARRAY OF CHAR);
  VAR
    idx, i, cap: CARDINAL;
    bp: BytePtr;
    addr: LONGCARD;
BEGIN
  cap := HIGH(s) + 1;
  IF ~Valid(slot) THEN
    IF cap > 0 THEN s[0] := 0C END;
    RETURN
  END;
  idx := VAL(CARDINAL, slot);
  IF slots[idx].kind = KIND_FILE THEN
    IF slots[idx].pathPtr = NIL THEN
      IF cap > 0 THEN s[0] := 0C END;
      RETURN
    END;
    addr := CAST(LONGCARD, slots[idx].pathPtr);
    i := 0;
    WHILE i < cap DO
      bp := CAST(BytePtr, addr + VAL(LONGCARD, i));
      IF bp^ = 0C THEN
        s[i] := 0C;
        RETURN
      END;
      s[i] := bp^;
      INC(i)
    END
  ELSIF slots[idx].kind = KIND_STDIN THEN
    CopyLitName('stdin', s)
  ELSIF slots[idx].kind = KIND_STDOUT THEN
    CopyLitName('stdout', s)
  ELSIF slots[idx].kind = KIND_STDERR THEN
    CopyLitName('stderr', s)
  ELSIF slots[idx].kind = KIND_NULL THEN
    CopyLitName('null', s)
  ELSIF slots[idx].kind = KIND_TERM THEN
    CopyLitName('terminal', s)
  ELSIF slots[idx].kind = KIND_MEM THEN
    CopyLitName('ProgramArgs', s)
  ELSE
    IF cap > 0 THEN s[0] := 0C END
  END
END GetSlotName;

PROCEDURE ResetSlotState(slot: LONGCARD);
  VAR idx: CARDINAL;
BEGIN
  IF ~Valid(slot) THEN RETURN END;
  FlushSlot(slot);
  idx := VAL(CARDINAL, slot);
  slots[idx].hasPeek := FALSE;
  slots[idx].lastDir := DIR_NONE;
  slots[idx].res := notKnown;
  IF slots[idx].kind = KIND_STDIN THEN
    __M2StdIO.SetResult(notKnown)
  ELSIF slots[idx].kind = KIND_MEM THEN
    slots[idx].memPos := 0
  END
END ResetSlotState;

PROCEDURE PrepareRead(idx: CARDINAL);
  VAR rc: INTEGER;
BEGIN
  IF (slots[idx].lastDir = DIR_WRITE) & (slots[idx].fp # NIL) THEN
    __M2RT.FlushStream(slots[idx].fp);
    rc := __M2RT.FSeek(slots[idx].fp, 0, 1)
  END;
  slots[idx].lastDir := DIR_READ
END PrepareRead;

PROCEDURE PrepareWrite(idx: CARDINAL);
  VAR rc: INTEGER;
BEGIN
  IF (slots[idx].lastDir = DIR_READ) & (slots[idx].fp # NIL) THEN
    IF slots[idx].hasPeek & (slots[idx].peekVal >= 0) THEN
      rc := __M2RT.FSeek(slots[idx].fp, -1, 1)
    ELSE
      rc := __M2RT.FSeek(slots[idx].fp, 0, 1)
    END;
    slots[idx].hasPeek := FALSE
  END;
  slots[idx].lastDir := DIR_WRITE
END PrepareWrite;

PROCEDURE SeekSlot(slot: LONGCARD; offset: LONGINT; whence: INTEGER): INTEGER;
  VAR idx: CARDINAL;
BEGIN
  IF ~Valid(slot) THEN RETURN -1 END;
  idx := VAL(CARDINAL, slot);
  IF (slots[idx].kind # KIND_FILE) OR (slots[idx].fp = NIL) THEN RETURN -1 END;
  slots[idx].hasPeek := FALSE;
  slots[idx].lastDir := DIR_NONE;
  slots[idx].res := notKnown;
  RETURN __M2RT.FSeek(slots[idx].fp, offset, whence)
END SeekSlot;

PROCEDURE TellSlot(slot: LONGCARD): LONGINT;
  VAR idx: CARDINAL; pos: LONGINT;
BEGIN
  IF ~Valid(slot) THEN RETURN -1 END;
  idx := VAL(CARDINAL, slot);
  IF (slots[idx].kind # KIND_FILE) OR (slots[idx].fp = NIL) THEN RETURN -1 END;
  pos := __M2RT.FTell(slots[idx].fp);
  IF (pos > 0) & slots[idx].hasPeek & (slots[idx].peekVal >= 0) THEN
    DEC(pos)
  END;
  RETURN pos
END TellSlot;

PROCEDURE GetFlags(slot: LONGCARD): FlagSet;
BEGIN
  IF ~Valid(slot) THEN RETURN FlagSet{} END;
  RETURN slots[VAL(CARDINAL, slot)].flags
END GetFlags;

PROCEDURE SetFlags(slot: LONGCARD; flags: FlagSet);
BEGIN
  IF ~Valid(slot) THEN RETURN END;
  slots[VAL(CARDINAL, slot)].flags := flags
END SetFlags;

PROCEDURE GetResult(slot: LONGCARD): ReadResults;
  VAR idx: CARDINAL;
BEGIN
  IF ~Valid(slot) THEN RETURN notKnown END;
  idx := VAL(CARDINAL, slot);
  IF slots[idx].kind = KIND_STDIN THEN
    RETURN __M2StdIO.GetResult()
  END;
  RETURN slots[idx].res
END GetResult;

PROCEDURE SetResult(slot: LONGCARD; r: ReadResults);
  VAR idx: CARDINAL;
BEGIN
  IF ~Valid(slot) THEN RETURN END;
  idx := VAL(CARDINAL, slot);
  IF slots[idx].kind = KIND_STDIN THEN
    __M2StdIO.SetResult(r)
  ELSE
    slots[idx].res := r
  END
END SetResult;

PROCEDURE Peek(slot: LONGCARD): INTEGER;
  VAR
    idx: CARDINAL;
    c: INTEGER;
    bp: BytePtr;
BEGIN
  IF ~Valid(slot) THEN RETURN -1 END;
  idx := VAL(CARDINAL, slot);
  IF (slots[idx].kind = KIND_STDIN) OR (slots[idx].kind = KIND_TERM) THEN
    RETURN __M2StdIO.Peek()
  ELSIF slots[idx].kind = KIND_MEM THEN
    IF (slots[idx].memPos >= slots[idx].memLen) OR (slots[idx].memPtr = NIL) THEN
      RETURN -1
    END;
    bp := CAST(BytePtr, CAST(LONGCARD, slots[idx].memPtr) + VAL(LONGCARD, slots[idx].memPos));
    RETURN VAL(INTEGER, ORD(bp^))
  ELSIF slots[idx].kind = KIND_FILE THEN
    IF slots[idx].fp = NIL THEN RETURN -1 END;
    IF ~slots[idx].hasPeek THEN
      PrepareRead(idx);
      c := __M2RT.FGetC(slots[idx].fp);
      slots[idx].peekVal := c;
      slots[idx].hasPeek := TRUE
    END;
    RETURN slots[idx].peekVal
  END;
  RETURN -1
END Peek;

PROCEDURE Drop(slot: LONGCARD);
  VAR idx: CARDINAL;
BEGIN
  IF ~Valid(slot) THEN RETURN END;
  idx := VAL(CARDINAL, slot);
  IF (slots[idx].kind = KIND_STDIN) OR (slots[idx].kind = KIND_TERM) THEN
    __M2StdIO.Drop()
  ELSIF slots[idx].kind = KIND_MEM THEN
    IF slots[idx].memPos < slots[idx].memLen THEN
      INC(slots[idx].memPos)
    END
  ELSIF slots[idx].kind = KIND_FILE THEN
    slots[idx].hasPeek := FALSE
  END
END Drop;

PROCEDURE Get(slot: LONGCARD): INTEGER;
  VAR c: INTEGER;
BEGIN
  c := Peek(slot);
  IF c >= 0 THEN
    Drop(slot)
  END;
  RETURN c
END Get;

PROCEDURE PutByte(slot: LONGCARD; b: INTEGER);
  VAR
    idx: CARDINAL;
    ch: CHAR;
BEGIN
  IF ~Valid(slot) THEN RETURN END;
  idx := VAL(CARDINAL, slot);
  IF slots[idx].kind = KIND_STDERR THEN
    ch := CHR(b);
    IF __M2RT.WriteFd(2, ADR(ch), 1) # 1 THEN END
  ELSIF (slots[idx].kind = KIND_STDOUT) OR (slots[idx].kind = KIND_TERM) THEN
    __M2RT.PutChar(b)
  ELSIF (slots[idx].kind = KIND_FILE) & (slots[idx].fp # NIL) THEN
    PrepareWrite(idx);
    __M2RT.FPutC(b, slots[idx].fp)
  END
END PutByte;

PROCEDURE FlushSlot(slot: LONGCARD);
  VAR idx: CARDINAL;
BEGIN
  IF ~Valid(slot) THEN RETURN END;
  idx := VAL(CARDINAL, slot);
  IF (slots[idx].kind = KIND_STDOUT) OR (slots[idx].kind = KIND_STDERR) OR (slots[idx].kind = KIND_TERM) THEN
    __M2RT.Flush()
  ELSIF (slots[idx].kind = KIND_FILE) & (slots[idx].fp # NIL) THEN
    __M2RT.FlushStream(slots[idx].fp)
  END
END FlushSlot;

PROCEDURE RawReadBytes(slot: LONGCARD; to: ADDRESS; maxBytes: CARDINAL; VAR nRead: CARDINAL);
  VAR
    idx: CARDINAL;
    got: LONGCARD;
    bp: BytePtr;
    addr: LONGCARD;
    c: INTEGER;
BEGIN
  nRead := 0;
  IF ~Valid(slot) THEN RETURN END;
  IF maxBytes = 0 THEN
    SetResult(slot, allRight);
    RETURN
  END;
  idx := VAL(CARDINAL, slot);
  addr := CAST(LONGCARD, to);
  IF slots[idx].kind = KIND_FILE THEN
    IF slots[idx].fp = NIL THEN
      slots[idx].res := endOfInput;
      RETURN
    END;
    PrepareRead(idx);
    IF slots[idx].hasPeek & (slots[idx].peekVal >= 0) THEN
      bp := CAST(BytePtr, addr);
      bp^ := CHR(slots[idx].peekVal);
      slots[idx].hasPeek := FALSE;
      nRead := 1;
      DEC(maxBytes);
      INC(addr)
    END;
    IF maxBytes > 0 THEN
      got := __M2RT.FRead(CAST(ADDRESS, addr), 1, VAL(LONGCARD, maxBytes), slots[idx].fp);
      INC(nRead, VAL(CARDINAL, got))
    END;
    IF nRead > 0 THEN
      slots[idx].res := allRight
    ELSE
      slots[idx].res := endOfInput
    END
  ELSE
    LOOP
      IF nRead >= maxBytes THEN EXIT END;
      c := Get(slot);
      IF c < 0 THEN EXIT END;
      bp := CAST(BytePtr, addr + VAL(LONGCARD, nRead));
      bp^ := CHR(c);
      INC(nRead)
    END;
    IF nRead > 0 THEN
      SetResult(slot, allRight)
    ELSE
      SetResult(slot, endOfInput)
    END
  END
END RawReadBytes;

PROCEDURE RawWriteBytes(slot: LONGCARD; from: ADDRESS; count: CARDINAL);
  VAR
    idx, i: CARDINAL;
    w: LONGCARD;
    bp: BytePtr;
    addr: LONGCARD;
BEGIN
  IF ~Valid(slot) OR (count = 0) THEN RETURN END;
  idx := VAL(CARDINAL, slot);
  IF (slots[idx].kind = KIND_FILE) & (slots[idx].fp # NIL) THEN
    PrepareWrite(idx);
    w := __M2RT.FWrite(from, 1, VAL(LONGCARD, count), slots[idx].fp)
  ELSIF slots[idx].kind = KIND_STDERR THEN
    IF __M2RT.WriteFd(2, from, VAL(LONGCARD, count)) # VAL(INTEGER, count) THEN END
  ELSIF (slots[idx].kind = KIND_STDOUT) OR (slots[idx].kind = KIND_TERM) THEN
    addr := CAST(LONGCARD, from);
    i := 0;
    WHILE i < count DO
      bp := CAST(BytePtr, addr + VAL(LONGCARD, i));
      __M2RT.PutChar(VAL(INTEGER, ORD(bp^)));
      INC(i)
    END
  END
END RawWriteBytes;

PROCEDURE RegisterLink(p: ADDRESS): BOOLEAN;
  VAR i: CARDINAL;
BEGIN
  IF p = NIL THEN RETURN FALSE END;
  FOR i := 1 TO MAX_LINKS DO
    IF linkChans[i] = NIL THEN
      linkChans[i] := p;
      RETURN TRUE
    END
  END;
  RETURN FALSE
END RegisterLink;

PROCEDURE UnregisterLink(p: ADDRESS);
  VAR i: CARDINAL;
BEGIN
  FOR i := 1 TO MAX_LINKS DO
    IF linkChans[i] = p THEN
      linkChans[i] := NIL;
      RETURN
    END
  END
END UnregisterLink;

PROCEDURE IsLink(slot: LONGCARD): BOOLEAN;
  VAR i: CARDINAL;
BEGIN
  IF slot <= MAX_SLOTS THEN RETURN FALSE END;
  FOR i := 1 TO MAX_LINKS DO
    IF (linkChans[i] # NIL) & (CAST(LONGCARD, linkChans[i]) = slot) THEN
      RETURN TRUE
    END
  END;
  RETURN FALSE
END IsLink;

PROCEDURE RaiseChanExc(num: CARDINAL; msg: ARRAY OF CHAR);
BEGIN
  EXCEPTIONS.RAISE(chanExcSrc, num, msg)
END RaiseChanExc;

PROCEDURE IsChanExc(): BOOLEAN;
BEGIN
  RETURN EXCEPTIONS.IsCurrentSource(chanExcSrc)
END IsChanExc;

PROCEDURE ChanExcNum(): CARDINAL;
BEGIN
  RETURN EXCEPTIONS.CurrentNumber(chanExcSrc)
END ChanExcNum;

VAR
  initIdx: CARDINAL;
BEGIN
  FOR initIdx := 1 TO MAX_SLOTS DO
    ResetSlot(initIdx)
  END;
  FOR initIdx := 1 TO MAX_LINKS DO
    linkChans[initIdx] := NIL
  END;
  EXCEPTIONS.AllocateSource(chanExcSrc)
FINALLY
  FOR initIdx := 1 TO MAX_SLOTS DO
    IF (slots[initIdx].kind = KIND_FILE) OR (slots[initIdx].kind = KIND_MEM) THEN
      CloseSlot(VAL(LONGCARD, initIdx))
    END
  END
END __M2Chan.
";

pub(super) const IOCHAN_DEF: &str = "
DEFINITION MODULE IOChan;
FROM SYSTEM IMPORT ADDRESS;
FROM IOConsts IMPORT ReadResults;
FROM ChanConsts IMPORT FlagSet;

TYPE
  ChanId;
  DeviceErrNum = INTEGER;
  ChanExceptions = (
    wrongDevice,
    notAvailable,
    skipAtEnd,
    softDeviceError,
    hardDeviceError,
    textParseError,
    notAChannel
  );

PROCEDURE InvalidChan(): ChanId;
PROCEDURE Look(cid: ChanId; VAR ch: CHAR; VAR res: ReadResults);
PROCEDURE Skip(cid: ChanId);
PROCEDURE SkipLook(cid: ChanId; VAR ch: CHAR; VAR res: ReadResults);
PROCEDURE WriteLn(cid: ChanId);
PROCEDURE TextRead(cid: ChanId; to: ADDRESS; maxChars: CARDINAL; VAR charsRead: CARDINAL);
PROCEDURE TextWrite(cid: ChanId; from: ADDRESS; charsToWrite: CARDINAL);
PROCEDURE RawRead(cid: ChanId; to: ADDRESS; maxLocs: CARDINAL; VAR locsRead: CARDINAL);
PROCEDURE RawWrite(cid: ChanId; from: ADDRESS; locsToWrite: CARDINAL);
PROCEDURE GetName(cid: ChanId; VAR s: ARRAY OF CHAR);
PROCEDURE Reset(cid: ChanId);
PROCEDURE Flush(cid: ChanId);
PROCEDURE SetReadResult(cid: ChanId; res: ReadResults);
PROCEDURE ReadResult(cid: ChanId): ReadResults;
PROCEDURE CurrentFlags(cid: ChanId): FlagSet;
PROCEDURE IsChanException(): BOOLEAN;
PROCEDURE ChanException(): ChanExceptions;
PROCEDURE DeviceError(cid: ChanId): DeviceErrNum;

END IOChan.
";

pub(super) const IOCHAN_IMP: &str = "
IMPLEMENTATION MODULE IOChan;
FROM SYSTEM IMPORT ADDRESS, CAST;
FROM IOConsts IMPORT ReadResults;
FROM ChanConsts IMPORT FlagSet;
IMPORT IOLink, __M2Chan;

TYPE
  ChanId = ADDRESS;
  BytePtr = POINTER TO CHAR;

PROCEDURE Slot(cid: ChanId): LONGCARD;
BEGIN
  RETURN CAST(LONGCARD, cid)
END Slot;

PROCEDURE InvalidChan(): ChanId;
BEGIN
  RETURN NIL
END InvalidChan;

PROCEDURE ReadResult(cid: ChanId): ReadResults;
  VAR p: IOLink.DeviceTablePtr;
BEGIN
  IF __M2Chan.IsLink(Slot(cid)) THEN
    p := CAST(IOLink.DeviceTablePtr, cid);
    RETURN p^.result
  END;
  RETURN __M2Chan.GetResult(Slot(cid))
END ReadResult;

PROCEDURE SetReadResult(cid: ChanId; res: ReadResults);
  VAR p: IOLink.DeviceTablePtr;
BEGIN
  IF __M2Chan.IsLink(Slot(cid)) THEN
    p := CAST(IOLink.DeviceTablePtr, cid);
    p^.result := res
  ELSE
    __M2Chan.SetResult(Slot(cid), res)
  END
END SetReadResult;

PROCEDURE CurrentFlags(cid: ChanId): FlagSet;
  VAR p: IOLink.DeviceTablePtr;
BEGIN
  IF __M2Chan.IsLink(Slot(cid)) THEN
    p := CAST(IOLink.DeviceTablePtr, cid);
    RETURN p^.flags
  END;
  RETURN __M2Chan.GetFlags(Slot(cid))
END CurrentFlags;

PROCEDURE DeviceError(cid: ChanId): DeviceErrNum;
  VAR p: IOLink.DeviceTablePtr;
BEGIN
  IF __M2Chan.IsLink(Slot(cid)) THEN
    p := CAST(IOLink.DeviceTablePtr, cid);
    RETURN p^.errNum
  END;
  RETURN 0
END DeviceError;

PROCEDURE GetName(cid: ChanId; VAR s: ARRAY OF CHAR);
  VAR p: IOLink.DeviceTablePtr;
BEGIN
  IF __M2Chan.IsLink(Slot(cid)) THEN
    p := CAST(IOLink.DeviceTablePtr, cid);
    p^.doGetName(p, s)
  ELSE
    __M2Chan.GetSlotName(Slot(cid), s)
  END
END GetName;

PROCEDURE Reset(cid: ChanId);
  VAR p: IOLink.DeviceTablePtr;
BEGIN
  IF __M2Chan.IsLink(Slot(cid)) THEN
    p := CAST(IOLink.DeviceTablePtr, cid);
    p^.doReset(p)
  ELSE
    __M2Chan.ResetSlotState(Slot(cid))
  END
END Reset;

PROCEDURE Flush(cid: ChanId);
  VAR p: IOLink.DeviceTablePtr;
BEGIN
  IF __M2Chan.IsLink(Slot(cid)) THEN
    p := CAST(IOLink.DeviceTablePtr, cid);
    p^.doFlush(p)
  ELSE
    __M2Chan.FlushSlot(Slot(cid))
  END
END Flush;

PROCEDURE WriteLn(cid: ChanId);
  VAR p: IOLink.DeviceTablePtr;
BEGIN
  IF __M2Chan.IsLink(Slot(cid)) THEN
    p := CAST(IOLink.DeviceTablePtr, cid);
    p^.doLnWrite(p)
  ELSE
    __M2Chan.PutByte(Slot(cid), 10)
  END
END WriteLn;

PROCEDURE Look(cid: ChanId; VAR ch: CHAR; VAR res: ReadResults);
  VAR p: IOLink.DeviceTablePtr; c: INTEGER;
BEGIN
  IF __M2Chan.IsLink(Slot(cid)) THEN
    p := CAST(IOLink.DeviceTablePtr, cid);
    p^.doLook(p, ch, res);
    RETURN
  END;
  c := __M2Chan.Peek(Slot(cid));
  IF c < 0 THEN
    res := endOfInput
  ELSIF (c = 10) OR (c = 13) THEN
    res := endOfLine
  ELSE
    ch := CHR(c);
    res := allRight
  END;
  __M2Chan.SetResult(Slot(cid), res)
END Look;

PROCEDURE Skip(cid: ChanId);
  VAR p: IOLink.DeviceTablePtr; c: INTEGER;
BEGIN
  IF __M2Chan.IsLink(Slot(cid)) THEN
    p := CAST(IOLink.DeviceTablePtr, cid);
    p^.doSkip(p);
    RETURN
  END;
  c := __M2Chan.Get(Slot(cid));
  IF c < 0 THEN
    __M2Chan.SetResult(Slot(cid), endOfInput)
  ELSE
    IF (c = 13) & (__M2Chan.Peek(Slot(cid)) = 10) THEN
      __M2Chan.Drop(Slot(cid))
    END;
    __M2Chan.SetResult(Slot(cid), allRight)
  END
END Skip;

PROCEDURE SkipLook(cid: ChanId; VAR ch: CHAR; VAR res: ReadResults);
  VAR p: IOLink.DeviceTablePtr;
BEGIN
  IF __M2Chan.IsLink(Slot(cid)) THEN
    p := CAST(IOLink.DeviceTablePtr, cid);
    p^.doSkipLook(p, ch, res);
    RETURN
  END;
  Skip(cid);
  Look(cid, ch, res)
END SkipLook;

PROCEDURE TextRead(cid: ChanId; to: ADDRESS; maxChars: CARDINAL; VAR charsRead: CARDINAL);
  VAR
    p: IOLink.DeviceTablePtr;
    c: INTEGER;
    addr: LONGCARD;
    bp: BytePtr;
BEGIN
  IF __M2Chan.IsLink(Slot(cid)) THEN
    p := CAST(IOLink.DeviceTablePtr, cid);
    p^.doTextRead(p, to, maxChars, charsRead);
    RETURN
  END;
  charsRead := 0;
  IF maxChars = 0 THEN
    __M2Chan.SetResult(Slot(cid), allRight);
    RETURN
  END;
  addr := CAST(LONGCARD, to);
  LOOP
    IF charsRead >= maxChars THEN EXIT END;
    c := __M2Chan.Peek(Slot(cid));
    IF (c < 0) OR (c = 10) OR (c = 13) THEN EXIT END;
    __M2Chan.Drop(Slot(cid));
    bp := CAST(BytePtr, addr + VAL(LONGCARD, charsRead));
    bp^ := CHR(c);
    INC(charsRead)
  END;
  IF charsRead > 0 THEN
    __M2Chan.SetResult(Slot(cid), allRight)
  ELSIF __M2Chan.Peek(Slot(cid)) < 0 THEN
    __M2Chan.SetResult(Slot(cid), endOfInput)
  ELSE
    __M2Chan.SetResult(Slot(cid), endOfLine)
  END
END TextRead;

PROCEDURE TextWrite(cid: ChanId; from: ADDRESS; charsToWrite: CARDINAL);
  VAR p: IOLink.DeviceTablePtr;
BEGIN
  IF __M2Chan.IsLink(Slot(cid)) THEN
    p := CAST(IOLink.DeviceTablePtr, cid);
    p^.doTextWrite(p, from, charsToWrite)
  ELSE
    __M2Chan.RawWriteBytes(Slot(cid), from, charsToWrite)
  END
END TextWrite;

PROCEDURE RawRead(cid: ChanId; to: ADDRESS; maxLocs: CARDINAL; VAR locsRead: CARDINAL);
  VAR p: IOLink.DeviceTablePtr;
BEGIN
  IF __M2Chan.IsLink(Slot(cid)) THEN
    p := CAST(IOLink.DeviceTablePtr, cid);
    p^.doRawRead(p, to, maxLocs, locsRead)
  ELSE
    __M2Chan.RawReadBytes(Slot(cid), to, maxLocs, locsRead)
  END
END RawRead;

PROCEDURE RawWrite(cid: ChanId; from: ADDRESS; locsToWrite: CARDINAL);
  VAR p: IOLink.DeviceTablePtr;
BEGIN
  IF __M2Chan.IsLink(Slot(cid)) THEN
    p := CAST(IOLink.DeviceTablePtr, cid);
    p^.doRawWrite(p, from, locsToWrite)
  ELSE
    __M2Chan.RawWriteBytes(Slot(cid), from, locsToWrite)
  END
END RawWrite;

PROCEDURE IsChanException(): BOOLEAN;
BEGIN
  RETURN __M2Chan.IsChanExc()
END IsChanException;

PROCEDURE ChanException(): ChanExceptions;
BEGIN
  RETURN VAL(ChanExceptions, __M2Chan.ChanExcNum())
END ChanException;

END IOChan.
";

pub(super) const IOLINK_DEF: &str = "
DEFINITION MODULE IOLink;
IMPORT IOChan, IOConsts, ChanConsts, SYSTEM;

TYPE
  DeviceId;
  DeviceData = SYSTEM.ADDRESS;
  DeviceTablePtr = POINTER TO DeviceTable;

  LookProc = PROCEDURE(DeviceTablePtr, VAR CHAR, VAR IOConsts.ReadResults);
  SkipProc = PROCEDURE(DeviceTablePtr);
  SkipLookProc = PROCEDURE(DeviceTablePtr, VAR CHAR, VAR IOConsts.ReadResults);
  WriteLnProc = PROCEDURE(DeviceTablePtr);
  TextReadProc = PROCEDURE(DeviceTablePtr, SYSTEM.ADDRESS, CARDINAL, VAR CARDINAL);
  TextWriteProc = PROCEDURE(DeviceTablePtr, SYSTEM.ADDRESS, CARDINAL);
  RawReadProc = PROCEDURE(DeviceTablePtr, SYSTEM.ADDRESS, CARDINAL, VAR CARDINAL);
  RawWriteProc = PROCEDURE(DeviceTablePtr, SYSTEM.ADDRESS, CARDINAL);
  GetNameProc = PROCEDURE(DeviceTablePtr, VAR ARRAY OF CHAR);
  ResetProc = PROCEDURE(DeviceTablePtr);
  FlushProc = PROCEDURE(DeviceTablePtr);
  FreeProc = PROCEDURE(DeviceTablePtr);

  DeviceTable = RECORD
    cd: DeviceData;
    did: DeviceId;
    cid: IOChan.ChanId;
    result: IOConsts.ReadResults;
    errNum: IOChan.DeviceErrNum;
    flags: ChanConsts.FlagSet;
    doLook: LookProc;
    doSkip: SkipProc;
    doSkipLook: SkipLookProc;
    doLnWrite: WriteLnProc;
    doTextRead: TextReadProc;
    doTextWrite: TextWriteProc;
    doRawRead: RawReadProc;
    doRawWrite: RawWriteProc;
    doGetName: GetNameProc;
    doReset: ResetProc;
    doFlush: FlushProc;
    doFree: FreeProc;
  END;

  DevExceptionRange = [IOChan.notAvailable .. IOChan.textParseError];

PROCEDURE AllocateDeviceId(VAR did: DeviceId);
PROCEDURE MakeChan(did: DeviceId; VAR cid: IOChan.ChanId);
PROCEDURE UnMakeChan(did: DeviceId; VAR cid: IOChan.ChanId);
PROCEDURE DeviceTablePtrValue(cid: IOChan.ChanId; did: DeviceId;
                              x: DevExceptionRange; s: ARRAY OF CHAR): DeviceTablePtr;
PROCEDURE IsDevice(cid: IOChan.ChanId; did: DeviceId): BOOLEAN;
PROCEDURE RAISEdevException(cid: IOChan.ChanId; did: DeviceId;
                            x: DevExceptionRange; s: ARRAY OF CHAR);
PROCEDURE IsIOException(): BOOLEAN;
PROCEDURE IOException(): IOChan.ChanExceptions;

END IOLink.
";

pub(super) const IOLINK_IMP: &str = "
IMPLEMENTATION MODULE IOLink;
FROM SYSTEM IMPORT ADDRESS, CAST;
IMPORT IOChan, IOConsts, ChanConsts, __M2Chan, __M2RT;

TYPE
  DeviceId = ADDRESS;

VAR
  nextDid: CARDINAL;

PROCEDURE DefaultLook(p: DeviceTablePtr; VAR ch: CHAR; VAR r: IOConsts.ReadResults);
BEGIN
  __M2Chan.RaiseChanExc(ORD(IOChan.notAvailable), 'Look not available')
END DefaultLook;

PROCEDURE DefaultSkip(p: DeviceTablePtr);
BEGIN
  __M2Chan.RaiseChanExc(ORD(IOChan.notAvailable), 'Skip not available')
END DefaultSkip;

PROCEDURE DefaultSkipLook(p: DeviceTablePtr; VAR ch: CHAR; VAR r: IOConsts.ReadResults);
BEGIN
  __M2Chan.RaiseChanExc(ORD(IOChan.notAvailable), 'SkipLook not available')
END DefaultSkipLook;

PROCEDURE DefaultWriteLn(p: DeviceTablePtr);
BEGIN
  __M2Chan.RaiseChanExc(ORD(IOChan.notAvailable), 'WriteLn not available')
END DefaultWriteLn;

PROCEDURE DefaultTextRead(p: DeviceTablePtr; to: ADDRESS; maxChars: CARDINAL; VAR charsRead: CARDINAL);
BEGIN
  charsRead := 0;
  __M2Chan.RaiseChanExc(ORD(IOChan.notAvailable), 'TextRead not available')
END DefaultTextRead;

PROCEDURE DefaultTextWrite(p: DeviceTablePtr; from: ADDRESS; charsToWrite: CARDINAL);
BEGIN
  __M2Chan.RaiseChanExc(ORD(IOChan.notAvailable), 'TextWrite not available')
END DefaultTextWrite;

PROCEDURE DefaultRawRead(p: DeviceTablePtr; to: ADDRESS; maxLocs: CARDINAL; VAR locsRead: CARDINAL);
BEGIN
  locsRead := 0;
  __M2Chan.RaiseChanExc(ORD(IOChan.notAvailable), 'RawRead not available')
END DefaultRawRead;

PROCEDURE DefaultRawWrite(p: DeviceTablePtr; from: ADDRESS; locsToWrite: CARDINAL);
BEGIN
  __M2Chan.RaiseChanExc(ORD(IOChan.notAvailable), 'RawWrite not available')
END DefaultRawWrite;

PROCEDURE DefaultGetName(p: DeviceTablePtr; VAR s: ARRAY OF CHAR);
BEGIN
  s[0] := 0C
END DefaultGetName;

PROCEDURE DefaultNoOp(p: DeviceTablePtr);
BEGIN
END DefaultNoOp;

PROCEDURE AllocateDeviceId(VAR did: DeviceId);
BEGIN
  INC(nextDid);
  did := CAST(ADDRESS, VAL(LONGCARD, nextDid))
END AllocateDeviceId;

PROCEDURE MakeChan(did: DeviceId; VAR cid: IOChan.ChanId);
  VAR
    raw: ADDRESS;
    p: DeviceTablePtr;
BEGIN
  cid := IOChan.InvalidChan();
  raw := __M2RT.Malloc(VAL(LONGCARD, SIZE(DeviceTable)));
  IF raw = NIL THEN RETURN END;
  IF ~__M2Chan.RegisterLink(raw) THEN
    __M2RT.Free(raw);
    RETURN
  END;
  p := CAST(DeviceTablePtr, raw);
  cid := CAST(IOChan.ChanId, raw);
  p^.cd := NIL;
  p^.did := did;
  p^.cid := cid;
  p^.result := IOConsts.notKnown;
  p^.errNum := 0;
  p^.flags := ChanConsts.FlagSet{};
  p^.doLook := DefaultLook;
  p^.doSkip := DefaultSkip;
  p^.doSkipLook := DefaultSkipLook;
  p^.doLnWrite := DefaultWriteLn;
  p^.doTextRead := DefaultTextRead;
  p^.doTextWrite := DefaultTextWrite;
  p^.doRawRead := DefaultRawRead;
  p^.doRawWrite := DefaultRawWrite;
  p^.doGetName := DefaultGetName;
  p^.doReset := DefaultNoOp;
  p^.doFlush := DefaultNoOp;
  p^.doFree := DefaultNoOp
END MakeChan;

PROCEDURE IsDevice(cid: IOChan.ChanId; did: DeviceId): BOOLEAN;
  VAR p: DeviceTablePtr;
BEGIN
  IF ~__M2Chan.IsLink(CAST(LONGCARD, cid)) THEN RETURN FALSE END;
  p := CAST(DeviceTablePtr, cid);
  RETURN p^.did = did
END IsDevice;

PROCEDURE DeviceTablePtrValue(cid: IOChan.ChanId; did: DeviceId;
                              x: DevExceptionRange; s: ARRAY OF CHAR): DeviceTablePtr;
BEGIN
  IF IsDevice(cid, did) THEN
    RETURN CAST(DeviceTablePtr, cid)
  END;
  __M2Chan.RaiseChanExc(ORD(x), s);
  RETURN NIL
END DeviceTablePtrValue;

PROCEDURE UnMakeChan(did: DeviceId; VAR cid: IOChan.ChanId);
  VAR raw: ADDRESS;
BEGIN
  IF ~IsDevice(cid, did) THEN
    __M2Chan.RaiseChanExc(ORD(IOChan.wrongDevice), 'UnMakeChan: wrong device');
    RETURN
  END;
  raw := CAST(ADDRESS, cid);
  __M2Chan.UnregisterLink(raw);
  __M2RT.Free(raw);
  cid := IOChan.InvalidChan()
END UnMakeChan;

PROCEDURE RAISEdevException(cid: IOChan.ChanId; did: DeviceId;
                            x: DevExceptionRange; s: ARRAY OF CHAR);
BEGIN
  __M2Chan.RaiseChanExc(ORD(x), s)
END RAISEdevException;

PROCEDURE IsIOException(): BOOLEAN;
BEGIN
  RETURN __M2Chan.IsChanExc()
END IsIOException;

PROCEDURE IOException(): IOChan.ChanExceptions;
BEGIN
  RETURN VAL(IOChan.ChanExceptions, __M2Chan.ChanExcNum())
END IOException;

BEGIN
  nextDid := 0
END IOLink.
";

pub(super) const STDCHANS_DEF: &str = "
DEFINITION MODULE StdChans;
IMPORT IOChan;

TYPE
  ChanId = IOChan.ChanId;

PROCEDURE StdInChan(): ChanId;
PROCEDURE StdOutChan(): ChanId;
PROCEDURE StdErrChan(): ChanId;
PROCEDURE NullChan(): ChanId;

PROCEDURE InChan(): ChanId;
PROCEDURE OutChan(): ChanId;
PROCEDURE ErrChan(): ChanId;

PROCEDURE SetInChan(cid: ChanId);
PROCEDURE SetOutChan(cid: ChanId);
PROCEDURE SetErrChan(cid: ChanId);
PROCEDURE Synchronize;

END StdChans.
";

pub(super) const STDCHANS_IMP: &str = "
IMPLEMENTATION MODULE StdChans;
FROM SYSTEM IMPORT CAST;
IMPORT IOChan, __M2Chan;

VAR
  stdInCid, stdOutCid, stdErrCid, nullCid: ChanId;
  curInCid, curOutCid, curErrCid: ChanId;

PROCEDURE StdInChan(): ChanId;
BEGIN
  RETURN stdInCid
END StdInChan;

PROCEDURE StdOutChan(): ChanId;
BEGIN
  RETURN stdOutCid
END StdOutChan;

PROCEDURE StdErrChan(): ChanId;
BEGIN
  RETURN stdErrCid
END StdErrChan;

PROCEDURE NullChan(): ChanId;
BEGIN
  RETURN nullCid
END NullChan;

PROCEDURE InChan(): ChanId;
BEGIN
  RETURN curInCid
END InChan;

PROCEDURE OutChan(): ChanId;
BEGIN
  RETURN curOutCid
END OutChan;

PROCEDURE ErrChan(): ChanId;
BEGIN
  RETURN curErrCid
END ErrChan;

PROCEDURE SetInChan(cid: ChanId);
BEGIN
  curInCid := cid
END SetInChan;

PROCEDURE SetOutChan(cid: ChanId);
BEGIN
  curOutCid := cid
END SetOutChan;

PROCEDURE SetErrChan(cid: ChanId);
BEGIN
  curErrCid := cid
END SetErrChan;

PROCEDURE Synchronize;
BEGIN
  IOChan.Flush(stdOutCid);
  IOChan.Flush(stdErrCid);
  IOChan.Flush(curOutCid);
  IOChan.Flush(curErrCid)
END Synchronize;

BEGIN
  stdInCid := CAST(ChanId, __M2Chan.AllocStd(FALSE));
  stdOutCid := CAST(ChanId, __M2Chan.AllocStd(TRUE));
  stdErrCid := CAST(ChanId, __M2Chan.AllocStdErr());
  nullCid := CAST(ChanId, __M2Chan.AllocNull());
  curInCid := stdInCid;
  curOutCid := stdOutCid;
  curErrCid := stdErrCid
END StdChans.
";

pub(super) const TERMFILE_DEF: &str = "
DEFINITION MODULE TermFile;
IMPORT IOChan, ChanConsts;

TYPE
  ChanId = IOChan.ChanId;
  FlagSet = ChanConsts.FlagSet;
  OpenResults = ChanConsts.OpenResults;

CONST
  read = ChanConsts.read;
  write = ChanConsts.write;
  text = ChanConsts.text;
  raw = ChanConsts.raw;
  echo = ChanConsts.echo;

PROCEDURE Open(VAR cid: ChanId; flags: FlagSet; VAR res: OpenResults);
PROCEDURE IsTermFile(cid: ChanId): BOOLEAN;
PROCEDURE Close(VAR cid: ChanId);

END TermFile.
";

pub(super) const TERMFILE_IMP: &str = "
IMPLEMENTATION MODULE TermFile;
FROM SYSTEM IMPORT CAST;
FROM ChanConsts IMPORT ChanFlags;
IMPORT ChanConsts, IOChan, __M2Chan;

PROCEDURE Open(VAR cid: ChanId; flags: FlagSet; VAR res: OpenResults);
  VAR slot: LONGCARD;
BEGIN
  cid := IOChan.InvalidChan();
  IF ~(readFlag IN flags) & ~(writeFlag IN flags) THEN
    INCL(flags, readFlag)
  END;
  IF ~(textFlag IN flags) & ~(rawFlag IN flags) THEN
    INCL(flags, textFlag)
  END;
  INCL(flags, interactiveFlag);
  slot := __M2Chan.AllocTerm(flags);
  IF slot = 0 THEN
    res := ChanConsts.outOfChans
  ELSE
    cid := CAST(ChanId, slot);
    res := ChanConsts.opened
  END
END Open;

PROCEDURE IsTermFile(cid: ChanId): BOOLEAN;
BEGIN
  RETURN __M2Chan.IsTerm(CAST(LONGCARD, cid))
END IsTermFile;

PROCEDURE Close(VAR cid: ChanId);
BEGIN
  IF IsTermFile(cid) THEN
    __M2Chan.FlushSlot(CAST(LONGCARD, cid));
    __M2Chan.CloseSlot(CAST(LONGCARD, cid));
    cid := IOChan.InvalidChan()
  END
END Close;

END TermFile.
";

pub(super) const STREAMFILE_DEF: &str = "
DEFINITION MODULE StreamFile;
IMPORT IOChan, ChanConsts;

TYPE
  ChanId = IOChan.ChanId;
  FlagSet = ChanConsts.FlagSet;
  OpenResults = ChanConsts.OpenResults;

CONST
  read = ChanConsts.read;
  write = ChanConsts.write;
  old = ChanConsts.old;
  text = ChanConsts.text;
  raw = ChanConsts.raw;

PROCEDURE Open(VAR cid: ChanId; name: ARRAY OF CHAR; flags: FlagSet; VAR res: OpenResults);
PROCEDURE Close(VAR cid: ChanId);
PROCEDURE IsStreamFile(cid: ChanId): BOOLEAN;

END StreamFile.
";

pub(super) const STREAMFILE_IMP: &str = "
IMPLEMENTATION MODULE StreamFile;
FROM SYSTEM IMPORT CAST;
FROM ChanConsts IMPORT ChanFlags;
IMPORT ChanConsts, IOChan, __M2Chan;

CONST
  TAG_STREAM = 0;

PROCEDURE Open(VAR cid: ChanId; name: ARRAY OF CHAR; flags: FlagSet; VAR res: OpenResults);
  VAR
    slot: LONGCARD;
    wantR, wantW, wantOld: BOOLEAN;
BEGIN
  cid := IOChan.InvalidChan();
  wantR := readFlag IN flags;
  wantW := writeFlag IN flags;
  wantOld := oldFlag IN flags;
  IF ~wantR & ~wantW THEN
    wantR := TRUE;
    INCL(flags, readFlag)
  END;

  IF wantR & wantW THEN
    IF wantOld THEN
      __M2Chan.OpenFile(name, 'r+b', FALSE, flags, TAG_STREAM, slot, res);
      IF res = ChanConsts.noSuchFile THEN
        __M2Chan.OpenFile(name, 'w+b', FALSE, flags, TAG_STREAM, slot, res)
      END
    ELSE
      __M2Chan.OpenFile(name, 'w+b', TRUE, flags, TAG_STREAM, slot, res)
    END
  ELSIF wantW THEN
    __M2Chan.OpenFile(name, 'wb', ~wantOld, flags, TAG_STREAM, slot, res)
  ELSE
    __M2Chan.OpenFile(name, 'rb', FALSE, flags, TAG_STREAM, slot, res)
  END;

  IF res = ChanConsts.opened THEN
    cid := CAST(ChanId, slot)
  END
END Open;

PROCEDURE Close(VAR cid: ChanId);
BEGIN
  IF IsStreamFile(cid) THEN
    __M2Chan.CloseSlot(CAST(LONGCARD, cid));
    cid := IOChan.InvalidChan()
  END
END Close;

PROCEDURE IsStreamFile(cid: ChanId): BOOLEAN;
BEGIN
  RETURN __M2Chan.IsFileTag(CAST(LONGCARD, cid), TAG_STREAM)
END IsStreamFile;

END StreamFile.
";

pub(super) const TEXTIO_DEF: &str = "
DEFINITION MODULE TextIO;
IMPORT IOChan;

PROCEDURE ReadChar(cid: IOChan.ChanId; VAR ch: CHAR);
PROCEDURE ReadRestLine(cid: IOChan.ChanId; VAR s: ARRAY OF CHAR);
PROCEDURE ReadString(cid: IOChan.ChanId; VAR s: ARRAY OF CHAR);
PROCEDURE ReadToken(cid: IOChan.ChanId; VAR s: ARRAY OF CHAR);
PROCEDURE SkipLine(cid: IOChan.ChanId);

PROCEDURE WriteChar(cid: IOChan.ChanId; ch: CHAR);
PROCEDURE WriteLn(cid: IOChan.ChanId);
PROCEDURE WriteString(cid: IOChan.ChanId; s: ARRAY OF CHAR);

END TextIO.
";

pub(super) const TEXTIO_IMP: &str = "
IMPLEMENTATION MODULE TextIO;
FROM SYSTEM IMPORT ADR;
FROM IOConsts IMPORT ReadResults;
IMPORT IOChan;

PROCEDURE ReadChar(cid: IOChan.ChanId; VAR ch: CHAR);
  VAR res: ReadResults;
BEGIN
  IOChan.Look(cid, ch, res);
  IF res = allRight THEN
    IOChan.Skip(cid)
  END
END ReadChar;

PROCEDURE SkipLine(cid: IOChan.ChanId);
  VAR ch: CHAR; res: ReadResults;
BEGIN
  IOChan.Look(cid, ch, res);
  WHILE res = allRight DO
    IOChan.SkipLook(cid, ch, res)
  END;
  IF res = endOfLine THEN
    IOChan.Skip(cid)
  END
END SkipLine;

PROCEDURE ReadString(cid: IOChan.ChanId; VAR s: ARRAY OF CHAR);
  VAR got, cap: CARDINAL;
BEGIN
  cap := HIGH(s) + 1;
  IOChan.TextRead(cid, ADR(s[0]), cap, got);
  IF got < cap THEN
    s[got] := 0C
  END;
  IF got > 0 THEN
    IOChan.SetReadResult(cid, allRight)
  END
END ReadString;

PROCEDURE ReadRestLine(cid: IOChan.ChanId; VAR s: ARRAY OF CHAR);
  VAR ch: CHAR; res, saved: ReadResults;
BEGIN
  ReadString(cid, s);
  saved := IOChan.ReadResult(cid);
  IF saved = allRight THEN
    IOChan.Look(cid, ch, res);
    WHILE res = allRight DO
      IOChan.SkipLook(cid, ch, res)
    END;
    IOChan.SetReadResult(cid, allRight)
  END
END ReadRestLine;

PROCEDURE IsTokenSpace(ch: CHAR): BOOLEAN;
BEGIN
  RETURN (ch = ' ') OR (ch = 11C) OR (ch = 13C) OR (ch = 14C)
END IsTokenSpace;

PROCEDURE ReadToken(cid: IOChan.ChanId; VAR s: ARRAY OF CHAR);
  VAR
    ch: CHAR;
    res: ReadResults;
    i, cap: CARDINAL;
BEGIN
  IOChan.Look(cid, ch, res);
  WHILE (res = allRight) & IsTokenSpace(ch) DO
    IOChan.SkipLook(cid, ch, res)
  END;
  i := 0;
  cap := HIGH(s) + 1;
  IF res # allRight THEN
    s[0] := 0C;
    IOChan.SetReadResult(cid, res);
    RETURN
  END;
  WHILE (res = allRight) & ~IsTokenSpace(ch) DO
    IF i < cap THEN
      s[i] := ch;
      INC(i)
    END;
    IOChan.SkipLook(cid, ch, res)
  END;
  IF i < cap THEN
    s[i] := 0C
  END;
  IOChan.SetReadResult(cid, allRight)
END ReadToken;

PROCEDURE WriteChar(cid: IOChan.ChanId; ch: CHAR);
BEGIN
  IOChan.TextWrite(cid, ADR(ch), 1)
END WriteChar;

PROCEDURE WriteLn(cid: IOChan.ChanId);
BEGIN
  IOChan.WriteLn(cid)
END WriteLn;

PROCEDURE WriteString(cid: IOChan.ChanId; s: ARRAY OF CHAR);
  VAR n: CARDINAL;
BEGIN
  n := LENGTH(s);
  IF n > 0 THEN
    IOChan.TextWrite(cid, ADR(s[0]), n)
  END
END WriteString;

END TextIO.
";

pub(super) const WHOLEIO_DEF: &str = "
DEFINITION MODULE WholeIO;
IMPORT IOChan;

PROCEDURE ReadInt(cid: IOChan.ChanId; VAR int: INTEGER);
PROCEDURE WriteInt(cid: IOChan.ChanId; int: INTEGER; width: CARDINAL);
PROCEDURE ReadCard(cid: IOChan.ChanId; VAR card: CARDINAL);
PROCEDURE WriteCard(cid: IOChan.ChanId; card: CARDINAL; width: CARDINAL);

END WholeIO.
";

pub(super) const WHOLEIO_IMP: &str = "
IMPLEMENTATION MODULE WholeIO;
FROM SYSTEM IMPORT ADR;
FROM IOConsts IMPORT ReadResults;
IMPORT IOChan;

PROCEDURE SkipSpaces(cid: IOChan.ChanId; VAR ch: CHAR; VAR res: ReadResults);
BEGIN
  IOChan.Look(cid, ch, res);
  WHILE (res = allRight) & ((ch = ' ') OR (ch = 11C)) DO
    IOChan.SkipLook(cid, ch, res)
  END
END SkipSpaces;

PROCEDURE ReadInt(cid: IOChan.ChanId; VAR int: INTEGER);
  VAR
    ch: CHAR;
    res: ReadResults;
    neg, overflow: BOOLEAN;
    digits: CARDINAL;
    acc, limit, d: LONGINT;
BEGIN
  SkipSpaces(cid, ch, res);
  IF res # allRight THEN
    IOChan.SetReadResult(cid, res);
    RETURN
  END;
  neg := FALSE;
  IF ch = '-' THEN
    neg := TRUE;
    IOChan.SkipLook(cid, ch, res)
  ELSIF ch = '+' THEN
    IOChan.SkipLook(cid, ch, res)
  END;
  acc := 0;
  digits := 0;
  overflow := FALSE;
  IF neg THEN
    limit := 2147483648
  ELSE
    limit := 2147483647
  END;
  WHILE (res = allRight) & (ch >= '0') & (ch <= '9') DO
    INC(digits);
    d := VAL(LONGINT, ORD(ch) - 48);
    IF acc > (limit - d) DIV 10 THEN
      overflow := TRUE
    ELSE
      acc := acc * 10 + d
    END;
    IOChan.SkipLook(cid, ch, res)
  END;
  IF digits = 0 THEN
    IOChan.SetReadResult(cid, wrongFormat)
  ELSIF overflow THEN
    IOChan.SetReadResult(cid, outOfRange)
  ELSE
    IF neg THEN
      int := VAL(INTEGER, -acc)
    ELSE
      int := VAL(INTEGER, acc)
    END;
    IOChan.SetReadResult(cid, allRight)
  END
END ReadInt;

PROCEDURE ReadCard(cid: IOChan.ChanId; VAR card: CARDINAL);
  VAR
    ch: CHAR;
    res: ReadResults;
    overflow: BOOLEAN;
    digits: CARDINAL;
    acc, limit, d: LONGCARD;
BEGIN
  SkipSpaces(cid, ch, res);
  IF res # allRight THEN
    IOChan.SetReadResult(cid, res);
    RETURN
  END;
  acc := 0;
  digits := 0;
  overflow := FALSE;
  limit := 4294967295;
  WHILE (res = allRight) & (ch >= '0') & (ch <= '9') DO
    INC(digits);
    d := VAL(LONGCARD, ORD(ch) - 48);
    IF acc > (limit - d) DIV 10 THEN
      overflow := TRUE
    ELSE
      acc := acc * 10 + d
    END;
    IOChan.SkipLook(cid, ch, res)
  END;
  IF digits = 0 THEN
    IOChan.SetReadResult(cid, wrongFormat)
  ELSIF overflow THEN
    IOChan.SetReadResult(cid, outOfRange)
  ELSE
    card := VAL(CARDINAL, acc);
    IOChan.SetReadResult(cid, allRight)
  END
END ReadCard;

PROCEDURE WriteSpaces(cid: IOChan.ChanId; n: CARDINAL);
  VAR sp: ARRAY [0..15] OF CHAR; chunk: CARDINAL;
BEGIN
  sp := '                ';
  WHILE n > 0 DO
    IF n > 16 THEN chunk := 16 ELSE chunk := n END;
    IOChan.TextWrite(cid, ADR(sp[0]), chunk);
    DEC(n, chunk)
  END
END WriteSpaces;

PROCEDURE WriteUnsigned(cid: IOChan.ChanId; val: LONGCARD; width: CARDINAL; neg: BOOLEAN);
  VAR
    rev: ARRAY [0..31] OF CHAR;
    out: ARRAY [0..32] OF CHAR;
    len, outLen, i: CARDINAL;
    d: LONGCARD;
BEGIN
  len := 0;
  IF val = 0 THEN
    rev[0] := '0';
    len := 1
  ELSE
    WHILE val > 0 DO
      d := val MOD 10;
      rev[len] := CHR(48 + VAL(CARDINAL, d));
      INC(len);
      val := val DIV 10
    END
  END;
  outLen := 0;
  IF neg THEN
    out[0] := '-';
    outLen := 1
  END;
  i := len;
  WHILE i > 0 DO
    DEC(i);
    out[outLen] := rev[i];
    INC(outLen)
  END;
  IF outLen < width THEN
    WriteSpaces(cid, width - outLen)
  END;
  IOChan.TextWrite(cid, ADR(out[0]), outLen)
END WriteUnsigned;

PROCEDURE WriteInt(cid: IOChan.ChanId; int: INTEGER; width: CARDINAL);
  VAR v: LONGINT;
BEGIN
  v := VAL(LONGINT, int);
  IF v < 0 THEN
    WriteUnsigned(cid, VAL(LONGCARD, -v), width, TRUE)
  ELSE
    WriteUnsigned(cid, VAL(LONGCARD, v), width, FALSE)
  END
END WriteInt;

PROCEDURE WriteCard(cid: IOChan.ChanId; card: CARDINAL; width: CARDINAL);
BEGIN
  WriteUnsigned(cid, VAL(LONGCARD, card), width, FALSE)
END WriteCard;

END WholeIO.
";

pub(super) const RAWIO_DEF: &str = "
DEFINITION MODULE RawIO;
IMPORT IOChan, SYSTEM;

PROCEDURE Read(cid: IOChan.ChanId; VAR to: ARRAY OF SYSTEM.LOC);
PROCEDURE Write(cid: IOChan.ChanId; from: ARRAY OF SYSTEM.LOC);

END RawIO.
";

pub(super) const RAWIO_IMP: &str = "
IMPLEMENTATION MODULE RawIO;
FROM SYSTEM IMPORT ADR, LOC;
FROM IOConsts IMPORT ReadResults;
IMPORT IOChan;

PROCEDURE Read(cid: IOChan.ChanId; VAR to: ARRAY OF LOC);
  VAR got, want: CARDINAL;
BEGIN
  want := HIGH(to) + 1;
  IOChan.RawRead(cid, ADR(to[0]), want, got);
  IF (got > 0) & (got < want) THEN
    IOChan.SetReadResult(cid, wrongFormat)
  END
END Read;

PROCEDURE Write(cid: IOChan.ChanId; from: ARRAY OF LOC);
BEGIN
  IOChan.RawWrite(cid, ADR(from[0]), HIGH(from) + 1)
END Write;

END RawIO.
";

pub(super) const SRAWIO_DEF: &str = "
DEFINITION MODULE SRawIO;
IMPORT SYSTEM;

PROCEDURE Read(VAR to: ARRAY OF SYSTEM.LOC);
PROCEDURE Write(from: ARRAY OF SYSTEM.LOC);

END SRawIO.
";

pub(super) const SRAWIO_IMP: &str = "
IMPLEMENTATION MODULE SRawIO;
FROM SYSTEM IMPORT LOC;
IMPORT RawIO, StdChans;

PROCEDURE Read(VAR to: ARRAY OF LOC);
BEGIN
  RawIO.Read(StdChans.InChan(), to)
END Read;

PROCEDURE Write(from: ARRAY OF LOC);
BEGIN
  RawIO.Write(StdChans.OutChan(), from)
END Write;

END SRawIO.
";

pub(super) const PROGRAMARGS_DEF: &str = "
DEFINITION MODULE ProgramArgs;
IMPORT IOChan;

PROCEDURE ArgChan(): IOChan.ChanId;
PROCEDURE IsArgPresent(): BOOLEAN;
PROCEDURE NextArg;
PROCEDURE ArgCount(): CARDINAL;
PROCEDURE GetArg(index: CARDINAL; VAR arg: ARRAY OF CHAR): CARDINAL;

END ProgramArgs.
";

pub(super) const PROGRAMARGS_IMP: &str = "
IMPLEMENTATION MODULE ProgramArgs;
FROM SYSTEM IMPORT ADR, CAST;
IMPORT IOChan, __M2RT, __M2Chan;

VAR
  argSlot: LONGCARD;
  curIdx: CARDINAL;
  total: CARDINAL;

PROCEDURE LoadCurrent;
  VAR
    buf: ARRAY [0..1023] OF CHAR;
    len: CARDINAL;
BEGIN
  IF curIdx < total THEN
    len := __M2RT.ArgGet(curIdx, ADR(buf[0]), 1024);
    __M2Chan.SetMemData(argSlot, ADR(buf[0]), len)
  ELSE
    buf[0] := 0C;
    __M2Chan.SetMemData(argSlot, ADR(buf[0]), 0)
  END
END LoadCurrent;

PROCEDURE ArgChan(): IOChan.ChanId;
BEGIN
  RETURN CAST(IOChan.ChanId, argSlot)
END ArgChan;

PROCEDURE IsArgPresent(): BOOLEAN;
BEGIN
  RETURN curIdx < total
END IsArgPresent;

PROCEDURE NextArg;
BEGIN
  IF curIdx < total THEN
    INC(curIdx)
  END;
  LoadCurrent()
END NextArg;

PROCEDURE ArgCount(): CARDINAL;
BEGIN
  RETURN __M2RT.ArgCount()
END ArgCount;

PROCEDURE GetArg(index: CARDINAL; VAR arg: ARRAY OF CHAR): CARDINAL;
BEGIN
  RETURN __M2RT.ArgGet(index, ADR(arg[0]), HIGH(arg) + 1)
END GetArg;

BEGIN
  argSlot := __M2Chan.AllocMem();
  total := __M2RT.ArgCount();
  curIdx := 1;
  LoadCurrent()
END ProgramArgs.
";

pub(super) const SEQFILE_DEF: &str = "
DEFINITION MODULE SeqFile;
IMPORT IOChan, ChanConsts;

TYPE
  ChanId = IOChan.ChanId;
  FlagSet = ChanConsts.FlagSet;
  OpenResults = ChanConsts.OpenResults;

CONST
  read = ChanConsts.read;
  write = ChanConsts.write;
  old = ChanConsts.old;
  text = ChanConsts.text;
  raw = ChanConsts.raw;

PROCEDURE OpenWrite(VAR cid: ChanId; name: ARRAY OF CHAR; flags: FlagSet; VAR res: OpenResults);
PROCEDURE OpenAppend(VAR cid: ChanId; name: ARRAY OF CHAR; flags: FlagSet; VAR res: OpenResults);
PROCEDURE OpenRead(VAR cid: ChanId; name: ARRAY OF CHAR; flags: FlagSet; VAR res: OpenResults);
PROCEDURE IsSeqFile(cid: ChanId): BOOLEAN;
PROCEDURE Reread(cid: ChanId);
PROCEDURE Rewrite(cid: ChanId);
PROCEDURE Close(VAR cid: ChanId);

END SeqFile.
";

pub(super) const SEQFILE_IMP: &str = "
IMPLEMENTATION MODULE SeqFile;
FROM SYSTEM IMPORT CAST;
FROM ChanConsts IMPORT ChanFlags;
IMPORT ChanConsts, IOChan, __M2Chan;

CONST
  TAG_SEQ = 1;

PROCEDURE OpenWrite(VAR cid: ChanId; name: ARRAY OF CHAR; flags: FlagSet; VAR res: OpenResults);
  VAR slot: LONGCARD;
BEGIN
  cid := IOChan.InvalidChan();
  EXCL(flags, readFlag);
  INCL(flags, writeFlag);
  __M2Chan.OpenFile(name, 'w+b', ~(oldFlag IN flags), flags, TAG_SEQ, slot, res);
  IF res = ChanConsts.opened THEN
    cid := CAST(ChanId, slot)
  END
END OpenWrite;

PROCEDURE OpenAppend(VAR cid: ChanId; name: ARRAY OF CHAR; flags: FlagSet; VAR res: OpenResults);
  VAR slot: LONGCARD;
BEGIN
  cid := IOChan.InvalidChan();
  EXCL(flags, readFlag);
  INCL(flags, writeFlag);
  __M2Chan.OpenFile(name, 'a+b', FALSE, flags, TAG_SEQ, slot, res);
  IF res = ChanConsts.opened THEN
    cid := CAST(ChanId, slot)
  END
END OpenAppend;

PROCEDURE OpenRead(VAR cid: ChanId; name: ARRAY OF CHAR; flags: FlagSet; VAR res: OpenResults);
  VAR slot: LONGCARD;
BEGIN
  cid := IOChan.InvalidChan();
  EXCL(flags, writeFlag);
  INCL(flags, readFlag);
  __M2Chan.OpenFile(name, 'rb', FALSE, flags, TAG_SEQ, slot, res);
  IF res = ChanConsts.opened THEN
    cid := CAST(ChanId, slot)
  END
END OpenRead;

PROCEDURE IsSeqFile(cid: ChanId): BOOLEAN;
BEGIN
  RETURN __M2Chan.IsFileTag(CAST(LONGCARD, cid), TAG_SEQ)
END IsSeqFile;

PROCEDURE Reread(cid: ChanId);
  VAR slot: LONGCARD; rc: INTEGER; f: FlagSet;
BEGIN
  IF ~IsSeqFile(cid) THEN RETURN END;
  slot := CAST(LONGCARD, cid);
  __M2Chan.FlushSlot(slot);
  rc := __M2Chan.SeekSlot(slot, 0, 0);
  f := __M2Chan.GetFlags(slot);
  EXCL(f, writeFlag);
  INCL(f, readFlag);
  __M2Chan.SetFlags(slot, f)
END Reread;

PROCEDURE Rewrite(cid: ChanId);
  VAR slot: LONGCARD; ok: BOOLEAN; f: FlagSet;
BEGIN
  IF ~IsSeqFile(cid) THEN RETURN END;
  slot := CAST(LONGCARD, cid);
  ok := __M2Chan.TruncateSlot(slot);
  f := __M2Chan.GetFlags(slot);
  EXCL(f, readFlag);
  INCL(f, writeFlag);
  __M2Chan.SetFlags(slot, f)
END Rewrite;

PROCEDURE Close(VAR cid: ChanId);
BEGIN
  IF IsSeqFile(cid) THEN
    __M2Chan.CloseSlot(CAST(LONGCARD, cid));
    cid := IOChan.InvalidChan()
  END
END Close;

END SeqFile.
";

pub(super) const RNDFILE_DEF: &str = "
DEFINITION MODULE RndFile;
IMPORT IOChan, ChanConsts;

TYPE
  ChanId = IOChan.ChanId;
  FlagSet = ChanConsts.FlagSet;
  OpenResults = ChanConsts.OpenResults;
  FilePos = LONGINT;

CONST
  read = ChanConsts.read;
  write = ChanConsts.write;
  old = ChanConsts.old;
  text = ChanConsts.text;
  raw = ChanConsts.raw;

PROCEDURE OpenOld(VAR cid: ChanId; name: ARRAY OF CHAR; flags: FlagSet; VAR res: OpenResults);
PROCEDURE OpenClean(VAR cid: ChanId; name: ARRAY OF CHAR; flags: FlagSet; VAR res: OpenResults);
PROCEDURE IsRndFile(cid: ChanId): BOOLEAN;
PROCEDURE IsRndFileException(): BOOLEAN;
PROCEDURE StartPos(cid: ChanId): FilePos;
PROCEDURE CurrentPos(cid: ChanId): FilePos;
PROCEDURE EndPos(cid: ChanId): FilePos;
PROCEDURE NewPos(cid: ChanId; chunks: INTEGER; chunkSize: CARDINAL; fromPos: FilePos): FilePos;
PROCEDURE SetPos(cid: ChanId; pos: FilePos);
PROCEDURE Close(VAR cid: ChanId);

END RndFile.
";

pub(super) const RNDFILE_IMP: &str = "
IMPLEMENTATION MODULE RndFile;
FROM SYSTEM IMPORT CAST;
FROM ChanConsts IMPORT ChanFlags;
FROM IOConsts IMPORT ReadResults;
IMPORT ChanConsts, IOChan, __M2Chan;

CONST
  TAG_RND = 2;

PROCEDURE OpenOld(VAR cid: ChanId; name: ARRAY OF CHAR; flags: FlagSet; VAR res: OpenResults);
  VAR slot: LONGCARD;
BEGIN
  cid := IOChan.InvalidChan();
  IF ~(readFlag IN flags) & ~(writeFlag IN flags) THEN
    INCL(flags, readFlag)
  END;
  IF writeFlag IN flags THEN
    __M2Chan.OpenFile(name, 'r+b', FALSE, flags, TAG_RND, slot, res)
  ELSE
    __M2Chan.OpenFile(name, 'rb', FALSE, flags, TAG_RND, slot, res)
  END;
  IF res = ChanConsts.opened THEN
    cid := CAST(ChanId, slot)
  END
END OpenOld;

PROCEDURE OpenClean(VAR cid: ChanId; name: ARRAY OF CHAR; flags: FlagSet; VAR res: OpenResults);
  VAR slot: LONGCARD;
BEGIN
  cid := IOChan.InvalidChan();
  INCL(flags, writeFlag);
  __M2Chan.OpenFile(name, 'w+b', ~(oldFlag IN flags), flags, TAG_RND, slot, res);
  IF res = ChanConsts.opened THEN
    cid := CAST(ChanId, slot)
  END
END OpenClean;

PROCEDURE IsRndFile(cid: ChanId): BOOLEAN;
BEGIN
  RETURN __M2Chan.IsFileTag(CAST(LONGCARD, cid), TAG_RND)
END IsRndFile;

PROCEDURE IsRndFileException(): BOOLEAN;
BEGIN
  RETURN FALSE
END IsRndFileException;

PROCEDURE StartPos(cid: ChanId): FilePos;
BEGIN
  RETURN 0
END StartPos;

PROCEDURE CurrentPos(cid: ChanId): FilePos;
  VAR pos: FilePos;
BEGIN
  pos := __M2Chan.TellSlot(CAST(LONGCARD, cid));
  IF pos < 0 THEN RETURN 0 END;
  RETURN pos
END CurrentPos;

PROCEDURE EndPos(cid: ChanId): FilePos;
  VAR
    slot: LONGCARD;
    saved, endP: FilePos;
    savedRes: ReadResults;
    rc: INTEGER;
BEGIN
  slot := CAST(LONGCARD, cid);
  savedRes := __M2Chan.GetResult(slot);
  __M2Chan.FlushSlot(slot);
  saved := __M2Chan.TellSlot(slot);
  rc := __M2Chan.SeekSlot(slot, 0, 2);
  endP := __M2Chan.TellSlot(slot);
  IF saved >= 0 THEN
    rc := __M2Chan.SeekSlot(slot, saved, 0)
  END;
  __M2Chan.SetResult(slot, savedRes);
  IF endP < 0 THEN RETURN 0 END;
  RETURN endP
END EndPos;

PROCEDURE NewPos(cid: ChanId; chunks: INTEGER; chunkSize: CARDINAL; fromPos: FilePos): FilePos;
  VAR p: FilePos;
BEGIN
  p := fromPos + VAL(FilePos, chunks) * VAL(FilePos, chunkSize);
  IF p < 0 THEN RETURN 0 END;
  RETURN p
END NewPos;

PROCEDURE SetPos(cid: ChanId; pos: FilePos);
  VAR slot: LONGCARD; rc: INTEGER;
BEGIN
  slot := CAST(LONGCARD, cid);
  __M2Chan.FlushSlot(slot);
  rc := __M2Chan.SeekSlot(slot, pos, 0)
END SetPos;

PROCEDURE Close(VAR cid: ChanId);
BEGIN
  IF IsRndFile(cid) THEN
    __M2Chan.CloseSlot(CAST(LONGCARD, cid));
    cid := IOChan.InvalidChan()
  END
END Close;

END RndFile.
";
