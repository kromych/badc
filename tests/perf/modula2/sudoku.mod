IMPLEMENTATION MODULE Kernel;

FROM SYSTEM IMPORT CAST, CARDINAL8, SHIFT;

CONST Count = 11;

TYPE
  Puzzle = ARRAY [0..81] OF CHAR;
  Cells = ARRAY [0..80] OF CARDINAL8;
  Masks = ARRAY [0..8] OF BITSET;
  Solver = RECORD
    cell, solution: Cells;
    row, col, box: Masks;
    found, nodes: INTEGER
  END;

VAR
  puzzles: ARRAY [0..Count-1] OF Puzzle;
  boxOf: Cells;
  bitCount, lowestDigit: ARRAY [0..511] OF CARDINAL8;

PROCEDURE InitTables;
VAR i, m, d, bit: CARDINAL;
BEGIN
  puzzles[0] := "800000000003600000070090200050007000000045700000100030001000068008500010090000400";
  puzzles[1] := "100007090030020008009600500005300900010080002600004000300000010040000007007000300";
  puzzles[2] := "100000002090400050006000700050903000000070000000850040700000600030009080002000001";
  puzzles[3] := "000000039000001005003050800008090006070002000100400000009080050020000600400700000";
  puzzles[4] := "000000012000000003002300400001800005060070800000009000008500000900040500470006000";
  puzzles[5] := "000000000000003085001020000000507000004000100090000000500000073002010000000040009";
  puzzles[6] := "000000010400000000020000000000050407008000300001090000300400200050100000000806000";
  puzzles[7] := "000000010400000000020000000000050604008000300001090000300400200050100000000807000";
  puzzles[8] := "000000012000035000000600070700000300000400800100000000000120000080000040050000600";
  puzzles[9] := "000000012003600000000007000410020000000500300700000600280000040000300500000000000";
  puzzles[10] := "000000012008030000000000040120500000000004700060000000507000300000620000000100000";
  FOR i := 0 TO 80 DO boxOf[i] := VAL(CARDINAL8, i DIV 27 * 3 + i MOD 9 DIV 3) END;
  bitCount[0] := 0;
  FOR m := 1 TO 511 DO
    bitCount[m] := VAL(CARDINAL8, VAL(CARDINAL, bitCount[m DIV 2]) + m MOD 2);
    d := 1; bit := 1;
    WHILE m DIV bit MOD 2 = 0 DO INC(d); bit := bit*2 END;
    lowestDigit[m] := VAL(CARDINAL8, d)
  END
END InitTables;

PROCEDURE Search(VAR s: Solver; filled: INTEGER);
VAR i, best, bestCount, r, c, b: INTEGER;
    avail, mask, bit: BITSET;
    m: CARDINAL;
BEGIN
  INC(s.nodes);
  IF filled = 81 THEN
    IF s.found = 0 THEN s.solution := s.cell END;
    INC(s.found);
    RETURN
  END;
  best := 0; bestCount := 10; mask := {};
  i := 0;
  WHILE (i < 81) AND (bestCount > 1) DO
    IF s.cell[i] = 0 THEN
      avail := {0..8} - (s.row[i DIV 9] + s.col[i MOD 9] + s.box[boxOf[i]]);
      m := CAST(CARDINAL, avail);
      IF VAL(INTEGER, bitCount[m]) < bestCount THEN
        best := i;
        bestCount := bitCount[m];
        mask := avail
      END
    END;
    INC(i)
  END;
  r := best DIV 9; c := best MOD 9; b := boxOf[best];
  WHILE (mask # {}) AND (s.found < 2) DO
    bit := mask * CAST(BITSET, 0 - CAST(CARDINAL, mask));
    s.cell[best] := lowestDigit[CAST(CARDINAL, bit)];
    s.row[r] := s.row[r] + bit;
    s.col[c] := s.col[c] + bit;
    s.box[b] := s.box[b] + bit;
    Search(s, filled + 1);
    s.row[r] := s.row[r] - bit;
    s.col[c] := s.col[c] - bit;
    s.box[b] := s.box[b] - bit;
    mask := mask - bit
  END;
  s.cell[best] := 0
END Search;

PROCEDURE Solve(VAR s: Solver; VAR puzzle: Puzzle): BOOLEAN;
VAR i, d, r, c, b, filled: INTEGER; bit: BITSET;
BEGIN
  filled := 0; s.found := 0; s.nodes := 0;
  FOR i := 0 TO 8 DO
    s.row[i] := {}; s.col[i] := {}; s.box[i] := {}
  END;
  FOR i := 0 TO 80 DO
    d := ORD(puzzle[i]) - ORD('0');
    s.cell[i] := VAL(CARDINAL8, d);
    IF d # 0 THEN
      r := i DIV 9; c := i MOD 9; b := boxOf[i];
      bit := SHIFT({0}, d-1);
      IF (s.row[r] + s.col[c] + s.box[b]) * bit # {} THEN RETURN FALSE END;
      s.row[r] := s.row[r] + bit;
      s.col[c] := s.col[c] + bit;
      s.box[b] := s.box[b] + bit;
      INC(filled)
    END
  END;
  Search(s, filled);
  RETURN s.found = 1
END Solve;

PROCEDURE bench(n: INTEGER): REAL;
VAR s: Solver; firstNodes: ARRAY [0..Count-1] OF INTEGER;
    r, p, i: INTEGER; checksum: CARDINAL;
BEGIN
  InitTables;
  checksum := 0;
  FOR r := 1 TO n DO
    FOR p := 0 TO Count-1 DO
      IF NOT Solve(s, puzzles[p]) THEN RETURN -1.0 END;
      IF r = 1 THEN firstNodes[p] := s.nodes END;
      IF s.nodes # firstNodes[p] THEN RETURN -1.0 END;
      FOR i := 0 TO 80 DO checksum := checksum*31 + VAL(CARDINAL, s.solution[i]) END
    END
  END;
  RETURN FLOAT(checksum)
END bench;

END Kernel.
