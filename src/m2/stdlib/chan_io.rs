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
PROCEDURE AllocNull(): LONGCARD;
PROCEDURE AllocMem(): LONGCARD;
PROCEDURE SetMemData(slot: LONGCARD; ptr: ADDRESS; len: CARDINAL);
PROCEDURE OpenFile(name: ARRAY OF CHAR; mode: ARRAY OF CHAR;
                   checkNotExists: BOOLEAN; flags: FlagSet; tag: CARDINAL;
                   VAR slot: LONGCARD; VAR res: OpenResults);
PROCEDURE TruncateSlot(slot: LONGCARD): BOOLEAN;
PROCEDURE CloseSlot(slot: LONGCARD);
PROCEDURE IsFileTag(slot: LONGCARD; tag: CARDINAL): BOOLEAN;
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

END __M2Chan.
";

pub(super) const M2CHAN_IMP: &str = "
IMPLEMENTATION MODULE __M2Chan;
FROM SYSTEM IMPORT ADDRESS, ADR, CAST;
FROM IOConsts IMPORT ReadResults;
FROM ChanConsts IMPORT ChanFlags, FlagSet, OpenResults;
IMPORT ChanConsts, __M2RT, __M2StdIO;

CONST
  MAX_SLOTS = 64;
  KIND_FREE = 0;
  KIND_FILE = 1;
  KIND_MEM = 2;
  KIND_STDIN = 3;
  KIND_STDOUT = 4;
  KIND_NULL = 5;

  DIR_NONE = 0;
  DIR_READ = 1;
  DIR_WRITE = 2;

  TAG_SEQ = 1;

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
  IF tag = TAG_SEQ THEN
    pcopy := __M2RT.Malloc(VAL(LONGCARD, i + 1));
    IF pcopy # NIL THEN
      dstAddr := CAST(LONGCARD, pcopy);
      FOR j := 0 TO i DO
        dp := CAST(BytePtr, dstAddr + VAL(LONGCARD, j));
        dp^ := pathBuf[j]
      END;
      idx := VAL(CARDINAL, slot);
      slots[idx].pathPtr := pcopy
    END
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
  IF slots[idx].kind = KIND_STDIN THEN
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
  IF slots[idx].kind = KIND_STDIN THEN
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
  VAR idx: CARDINAL;
BEGIN
  IF ~Valid(slot) THEN RETURN END;
  idx := VAL(CARDINAL, slot);
  IF slots[idx].kind = KIND_STDOUT THEN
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
  IF slots[idx].kind = KIND_STDOUT THEN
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
  ELSIF slots[idx].kind = KIND_STDOUT THEN
    addr := CAST(LONGCARD, from);
    i := 0;
    WHILE i < count DO
      bp := CAST(BytePtr, addr + VAL(LONGCARD, i));
      __M2RT.PutChar(VAL(INTEGER, ORD(bp^)));
      INC(i)
    END
  END
END RawWriteBytes;

VAR
  initIdx: CARDINAL;
BEGIN
  FOR initIdx := 1 TO MAX_SLOTS DO
    ResetSlot(initIdx)
  END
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

PROCEDURE InvalidChan(): ChanId;
PROCEDURE ReadResult(cid: ChanId): ReadResults;
PROCEDURE CurrentFlags(cid: ChanId): FlagSet;
PROCEDURE Flush(cid: ChanId);
PROCEDURE Look(cid: ChanId; VAR ch: CHAR; VAR res: ReadResults);
PROCEDURE Skip(cid: ChanId);
PROCEDURE SkipLook(cid: ChanId; VAR ch: CHAR; VAR res: ReadResults);
PROCEDURE TextRead(cid: ChanId; to: ADDRESS; maxChars: CARDINAL; VAR charsRead: CARDINAL);
PROCEDURE TextWrite(cid: ChanId; from: ADDRESS; charsToWrite: CARDINAL);
PROCEDURE RawRead(cid: ChanId; to: ADDRESS; maxLocs: CARDINAL; VAR locsRead: CARDINAL);
PROCEDURE RawWrite(cid: ChanId; from: ADDRESS; locsToWrite: CARDINAL);

END IOChan.
";

pub(super) const IOCHAN_IMP: &str = "
IMPLEMENTATION MODULE IOChan;
FROM SYSTEM IMPORT ADDRESS, CAST;
FROM IOConsts IMPORT ReadResults;
FROM ChanConsts IMPORT FlagSet;
IMPORT __M2Chan;

TYPE
  ChanId = LONGCARD;
  BytePtr = POINTER TO CHAR;

PROCEDURE InvalidChan(): ChanId;
BEGIN
  RETURN 0
END InvalidChan;

PROCEDURE ReadResult(cid: ChanId): ReadResults;
BEGIN
  RETURN __M2Chan.GetResult(cid)
END ReadResult;

PROCEDURE CurrentFlags(cid: ChanId): FlagSet;
BEGIN
  RETURN __M2Chan.GetFlags(cid)
END CurrentFlags;

PROCEDURE Flush(cid: ChanId);
BEGIN
  __M2Chan.FlushSlot(cid)
END Flush;

PROCEDURE Look(cid: ChanId; VAR ch: CHAR; VAR res: ReadResults);
  VAR c: INTEGER;
BEGIN
  c := __M2Chan.Peek(cid);
  IF c < 0 THEN
    res := endOfInput
  ELSIF (c = 10) OR (c = 13) THEN
    res := endOfLine
  ELSE
    ch := CHR(c);
    res := allRight
  END;
  __M2Chan.SetResult(cid, res)
END Look;

PROCEDURE Skip(cid: ChanId);
  VAR c: INTEGER;
BEGIN
  c := __M2Chan.Get(cid);
  IF c < 0 THEN
    __M2Chan.SetResult(cid, endOfInput)
  ELSE
    IF (c = 13) & (__M2Chan.Peek(cid) = 10) THEN
      __M2Chan.Drop(cid)
    END;
    __M2Chan.SetResult(cid, allRight)
  END
END Skip;

PROCEDURE SkipLook(cid: ChanId; VAR ch: CHAR; VAR res: ReadResults);
BEGIN
  Skip(cid);
  Look(cid, ch, res)
END SkipLook;

PROCEDURE TextRead(cid: ChanId; to: ADDRESS; maxChars: CARDINAL; VAR charsRead: CARDINAL);
  VAR
    c: INTEGER;
    addr: LONGCARD;
    bp: BytePtr;
BEGIN
  charsRead := 0;
  IF maxChars = 0 THEN
    __M2Chan.SetResult(cid, allRight);
    RETURN
  END;
  addr := CAST(LONGCARD, to);
  LOOP
    IF charsRead >= maxChars THEN EXIT END;
    c := __M2Chan.Peek(cid);
    IF (c < 0) OR (c = 10) OR (c = 13) THEN EXIT END;
    __M2Chan.Drop(cid);
    bp := CAST(BytePtr, addr + VAL(LONGCARD, charsRead));
    bp^ := CHR(c);
    INC(charsRead)
  END;
  IF charsRead > 0 THEN
    __M2Chan.SetResult(cid, allRight)
  ELSIF __M2Chan.Peek(cid) < 0 THEN
    __M2Chan.SetResult(cid, endOfInput)
  ELSE
    __M2Chan.SetResult(cid, endOfLine)
  END
END TextRead;

PROCEDURE TextWrite(cid: ChanId; from: ADDRESS; charsToWrite: CARDINAL);
BEGIN
  __M2Chan.RawWriteBytes(cid, from, charsToWrite)
END TextWrite;

PROCEDURE RawRead(cid: ChanId; to: ADDRESS; maxLocs: CARDINAL; VAR locsRead: CARDINAL);
BEGIN
  __M2Chan.RawReadBytes(cid, to, maxLocs, locsRead)
END RawRead;

PROCEDURE RawWrite(cid: ChanId; from: ADDRESS; locsToWrite: CARDINAL);
BEGIN
  __M2Chan.RawWriteBytes(cid, from, locsToWrite)
END RawWrite;

END IOChan.
";

pub(super) const STDCHANS_DEF: &str = "
DEFINITION MODULE StdChans;
FROM IOChan IMPORT ChanId;

PROCEDURE StdInChan(): ChanId;
PROCEDURE StdOutChan(): ChanId;
PROCEDURE StdErrChan(): ChanId;
PROCEDURE InChan(): ChanId;
PROCEDURE OutChan(): ChanId;
PROCEDURE ErrChan(): ChanId;
PROCEDURE NullChan(): ChanId;

END StdChans.
";

pub(super) const STDCHANS_IMP: &str = "
IMPLEMENTATION MODULE StdChans;
FROM SYSTEM IMPORT CAST;
FROM IOChan IMPORT ChanId;
IMPORT __M2Chan;

VAR
  inCid, outCid, nullCid: ChanId;

PROCEDURE StdInChan(): ChanId;
BEGIN
  RETURN inCid
END StdInChan;

PROCEDURE StdOutChan(): ChanId;
BEGIN
  RETURN outCid
END StdOutChan;

PROCEDURE StdErrChan(): ChanId;
BEGIN
  RETURN outCid
END StdErrChan;

PROCEDURE InChan(): ChanId;
BEGIN
  RETURN inCid
END InChan;

PROCEDURE OutChan(): ChanId;
BEGIN
  RETURN outCid
END OutChan;

PROCEDURE ErrChan(): ChanId;
BEGIN
  RETURN outCid
END ErrChan;

PROCEDURE NullChan(): ChanId;
BEGIN
  RETURN nullCid
END NullChan;

BEGIN
  inCid := CAST(ChanId, __M2Chan.AllocStd(FALSE));
  outCid := CAST(ChanId, __M2Chan.AllocStd(TRUE));
  nullCid := CAST(ChanId, __M2Chan.AllocNull())
END StdChans.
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
FROM SYSTEM IMPORT CAST;
FROM IOConsts IMPORT ReadResults;
IMPORT IOChan, __M2Chan;

PROCEDURE IsEOL(c: INTEGER): BOOLEAN;
BEGIN
  RETURN (c = 10) OR (c = 13)
END IsEOL;

PROCEDURE ReadChar(cid: IOChan.ChanId; VAR ch: CHAR);
  VAR slot: LONGCARD; c: INTEGER;
BEGIN
  slot := CAST(LONGCARD, cid);
  c := __M2Chan.Peek(slot);
  IF c < 0 THEN
    __M2Chan.SetResult(slot, endOfInput)
  ELSIF IsEOL(c) THEN
    __M2Chan.SetResult(slot, endOfLine)
  ELSE
    __M2Chan.Drop(slot);
    ch := CHR(c);
    __M2Chan.SetResult(slot, allRight)
  END
END ReadChar;

PROCEDURE SkipLine(cid: IOChan.ChanId);
  VAR slot: LONGCARD; c: INTEGER;
BEGIN
  slot := CAST(LONGCARD, cid);
  LOOP
    c := __M2Chan.Get(slot);
    IF c < 0 THEN
      __M2Chan.SetResult(slot, endOfInput);
      RETURN
    ELSIF c = 10 THEN
      __M2Chan.SetResult(slot, allRight);
      RETURN
    ELSIF c = 13 THEN
      IF __M2Chan.Peek(slot) = 10 THEN
        __M2Chan.Drop(slot)
      END;
      __M2Chan.SetResult(slot, allRight);
      RETURN
    END
  END
END SkipLine;

PROCEDURE ReadString(cid: IOChan.ChanId; VAR s: ARRAY OF CHAR);
  VAR
    slot: LONGCARD;
    i, cap: CARDINAL;
    c: INTEGER;
BEGIN
  slot := CAST(LONGCARD, cid);
  i := 0;
  cap := HIGH(s) + 1;
  LOOP
    IF i >= cap THEN EXIT END;
    c := __M2Chan.Peek(slot);
    IF (c < 0) OR IsEOL(c) THEN EXIT END;
    __M2Chan.Drop(slot);
    s[i] := CHR(c);
    INC(i)
  END;
  IF i < cap THEN
    s[i] := 0C
  END;
  IF i > 0 THEN
    __M2Chan.SetResult(slot, allRight)
  ELSIF __M2Chan.Peek(slot) < 0 THEN
    __M2Chan.SetResult(slot, endOfInput)
  ELSE
    __M2Chan.SetResult(slot, endOfLine)
  END
END ReadString;

PROCEDURE ReadRestLine(cid: IOChan.ChanId; VAR s: ARRAY OF CHAR);
  VAR slot: LONGCARD; c: INTEGER;
BEGIN
  slot := CAST(LONGCARD, cid);
  ReadString(cid, s);
  LOOP
    c := __M2Chan.Peek(slot);
    IF (c < 0) OR IsEOL(c) THEN EXIT END;
    __M2Chan.Drop(slot)
  END
END ReadRestLine;

PROCEDURE IsTokenSpace(c: INTEGER): BOOLEAN;
BEGIN
  RETURN (c = 32) OR (c = 9) OR (c = 11) OR (c = 12)
END IsTokenSpace;

PROCEDURE ReadToken(cid: IOChan.ChanId; VAR s: ARRAY OF CHAR);
  VAR
    slot: LONGCARD;
    i, cap: CARDINAL;
    c: INTEGER;
BEGIN
  slot := CAST(LONGCARD, cid);
  LOOP
    c := __M2Chan.Peek(slot);
    IF IsTokenSpace(c) THEN
      __M2Chan.Drop(slot)
    ELSE
      EXIT
    END
  END;
  i := 0;
  cap := HIGH(s) + 1;
  IF c < 0 THEN
    s[0] := 0C;
    __M2Chan.SetResult(slot, endOfInput);
    RETURN
  ELSIF IsEOL(c) THEN
    s[0] := 0C;
    __M2Chan.SetResult(slot, endOfLine);
    RETURN
  END;
  LOOP
    c := __M2Chan.Peek(slot);
    IF (c < 0) OR IsEOL(c) OR IsTokenSpace(c) THEN EXIT END;
    __M2Chan.Drop(slot);
    IF i < cap THEN
      s[i] := CHR(c);
      INC(i)
    END
  END;
  IF i < cap THEN
    s[i] := 0C
  END;
  __M2Chan.SetResult(slot, allRight)
END ReadToken;

PROCEDURE WriteChar(cid: IOChan.ChanId; ch: CHAR);
BEGIN
  __M2Chan.PutByte(CAST(LONGCARD, cid), VAL(INTEGER, ORD(ch)))
END WriteChar;

PROCEDURE WriteLn(cid: IOChan.ChanId);
BEGIN
  __M2Chan.PutByte(CAST(LONGCARD, cid), 10)
END WriteLn;

PROCEDURE WriteString(cid: IOChan.ChanId; s: ARRAY OF CHAR);
  VAR slot: LONGCARD; i: CARDINAL;
BEGIN
  slot := CAST(LONGCARD, cid);
  FOR i := 0 TO HIGH(s) DO
    IF s[i] = 0C THEN RETURN END;
    __M2Chan.PutByte(slot, VAL(INTEGER, ORD(s[i])))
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
FROM SYSTEM IMPORT CAST;
FROM IOConsts IMPORT ReadResults;
IMPORT IOChan, __M2Chan;

PROCEDURE SkipSpaces(slot: LONGCARD): INTEGER;
  VAR c: INTEGER;
BEGIN
  LOOP
    c := __M2Chan.Peek(slot);
    IF (c = 32) OR (c = 9) THEN
      __M2Chan.Drop(slot)
    ELSE
      RETURN c
    END
  END
END SkipSpaces;

PROCEDURE ReadInt(cid: IOChan.ChanId; VAR int: INTEGER);
  VAR
    slot: LONGCARD;
    c: INTEGER;
    neg, overflow: BOOLEAN;
    digits: CARDINAL;
    acc, limit, d: LONGINT;
BEGIN
  slot := CAST(LONGCARD, cid);
  c := SkipSpaces(slot);
  IF c < 0 THEN
    __M2Chan.SetResult(slot, endOfInput);
    RETURN
  ELSIF (c = 10) OR (c = 13) THEN
    __M2Chan.SetResult(slot, endOfLine);
    RETURN
  END;
  neg := FALSE;
  IF c = 45 THEN
    neg := TRUE;
    __M2Chan.Drop(slot)
  ELSIF c = 43 THEN
    __M2Chan.Drop(slot)
  END;
  acc := 0;
  digits := 0;
  overflow := FALSE;
  IF neg THEN
    limit := 2147483648
  ELSE
    limit := 2147483647
  END;
  LOOP
    c := __M2Chan.Peek(slot);
    IF (c < 48) OR (c > 57) THEN EXIT END;
    __M2Chan.Drop(slot);
    INC(digits);
    d := VAL(LONGINT, c - 48);
    IF acc > (limit - d) DIV 10 THEN
      overflow := TRUE
    ELSE
      acc := acc * 10 + d
    END
  END;
  IF digits = 0 THEN
    __M2Chan.SetResult(slot, wrongFormat)
  ELSIF overflow THEN
    __M2Chan.SetResult(slot, outOfRange)
  ELSE
    IF neg THEN
      int := VAL(INTEGER, -acc)
    ELSE
      int := VAL(INTEGER, acc)
    END;
    __M2Chan.SetResult(slot, allRight)
  END
END ReadInt;

PROCEDURE ReadCard(cid: IOChan.ChanId; VAR card: CARDINAL);
  VAR
    slot: LONGCARD;
    c: INTEGER;
    overflow: BOOLEAN;
    digits: CARDINAL;
    acc, limit, d: LONGCARD;
BEGIN
  slot := CAST(LONGCARD, cid);
  c := SkipSpaces(slot);
  IF c < 0 THEN
    __M2Chan.SetResult(slot, endOfInput);
    RETURN
  ELSIF (c = 10) OR (c = 13) THEN
    __M2Chan.SetResult(slot, endOfLine);
    RETURN
  END;
  acc := 0;
  digits := 0;
  overflow := FALSE;
  limit := 4294967295;
  LOOP
    c := __M2Chan.Peek(slot);
    IF (c < 48) OR (c > 57) THEN EXIT END;
    __M2Chan.Drop(slot);
    INC(digits);
    d := VAL(LONGCARD, c - 48);
    IF acc > (limit - d) DIV 10 THEN
      overflow := TRUE
    ELSE
      acc := acc * 10 + d
    END
  END;
  IF digits = 0 THEN
    __M2Chan.SetResult(slot, wrongFormat)
  ELSIF overflow THEN
    __M2Chan.SetResult(slot, outOfRange)
  ELSE
    card := VAL(CARDINAL, acc);
    __M2Chan.SetResult(slot, allRight)
  END
END ReadCard;

PROCEDURE WriteUnsigned(slot: LONGCARD; val: LONGCARD; width: CARDINAL; neg: BOOLEAN);
  VAR
    buf: ARRAY [0..31] OF CHAR;
    len, total, i: CARDINAL;
    d: LONGCARD;
BEGIN
  len := 0;
  IF val = 0 THEN
    buf[0] := '0';
    len := 1
  ELSE
    WHILE val > 0 DO
      d := val MOD 10;
      buf[len] := CHR(48 + VAL(CARDINAL, d));
      INC(len);
      val := val DIV 10
    END
  END;
  total := len;
  IF neg THEN INC(total) END;
  WHILE total < width DO
    __M2Chan.PutByte(slot, 32);
    INC(total)
  END;
  IF neg THEN
    __M2Chan.PutByte(slot, 45)
  END;
  i := len;
  WHILE i > 0 DO
    DEC(i);
    __M2Chan.PutByte(slot, VAL(INTEGER, ORD(buf[i])))
  END
END WriteUnsigned;

PROCEDURE WriteInt(cid: IOChan.ChanId; int: INTEGER; width: CARDINAL);
  VAR v: LONGINT;
BEGIN
  v := VAL(LONGINT, int);
  IF v < 0 THEN
    WriteUnsigned(CAST(LONGCARD, cid), VAL(LONGCARD, -v), width, TRUE)
  ELSE
    WriteUnsigned(CAST(LONGCARD, cid), VAL(LONGCARD, v), width, FALSE)
  END
END WriteInt;

PROCEDURE WriteCard(cid: IOChan.ChanId; card: CARDINAL; width: CARDINAL);
BEGIN
  WriteUnsigned(CAST(LONGCARD, cid), VAL(LONGCARD, card), width, FALSE)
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
FROM SYSTEM IMPORT ADR, CAST, LOC;
FROM IOConsts IMPORT ReadResults;
IMPORT IOChan, __M2Chan;

PROCEDURE Read(cid: IOChan.ChanId; VAR to: ARRAY OF LOC);
  VAR got, want: CARDINAL;
BEGIN
  want := HIGH(to) + 1;
  IOChan.RawRead(cid, ADR(to[0]), want, got);
  IF (got > 0) & (got < want) THEN
    __M2Chan.SetResult(CAST(LONGCARD, cid), wrongFormat)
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
