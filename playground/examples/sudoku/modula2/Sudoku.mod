(* Sudoku by backtracking. Each row, column and box keeps the digits it
   holds as a set; the search fills the empty cell with the fewest
   candidates, tries them in increasing order, and stops at a second
   solution, so a puzzle whose solution is unique is searched exhaustively. *)
MODULE Sudoku;

FROM InOut IMPORT Write, WriteString, WriteInt, WriteLn;

CONST
  Puzzle1 = "800000000003600000070090200050007000000045700000100030001000068008500010090000400";
  Puzzle2 = "100007090030020008009600500005300900010080002600004000300000010040000007007000300";
  Puzzle3 = "000000010400000000020000000000050407008000300001090000300400200050100000000806000";

TYPE
  Grid = ARRAY [0 .. 80] OF INTEGER;

VAR
  cell, solution: Grid;
  row, col, box: ARRAY [0 .. 8] OF BITSET;
  found, nodes: INTEGER;

PROCEDURE BoxOf(i: INTEGER): INTEGER;
BEGIN
  RETURN i DIV 27 * 3 + i MOD 9 DIV 3
END BoxOf;

PROCEDURE Search(filled: INTEGER);
VAR
  i, n, d, best, bestCount, r, c, b: INTEGER;
  m, bestMask: BITSET;
BEGIN
  INC(nodes);
  IF filled = 81 THEN
    IF found = 0 THEN
      solution := cell
    END;
    INC(found);
    RETURN
  END;
  best := -1;
  bestCount := 10;
  bestMask := {};
  i := 0;
  WHILE (i < 81) AND (bestCount > 1) DO
    IF cell[i] = 0 THEN
      m := {0 .. 8} - (row[i DIV 9] + col[i MOD 9] + box[BoxOf(i)]);
      n := 0;
      FOR d := 0 TO 8 DO
        IF d IN m THEN
          INC(n)
        END
      END;
      IF n < bestCount THEN
        best := i;
        bestCount := n;
        bestMask := m
      END
    END;
    INC(i)
  END;
  r := best DIV 9;
  c := best MOD 9;
  b := BoxOf(best);
  d := 0;
  WHILE (d < 9) AND (found < 2) DO
    IF d IN bestMask THEN
      cell[best] := d + 1;
      INCL(row[r], d);
      INCL(col[c], d);
      INCL(box[b], d);
      Search(filled + 1);
      EXCL(row[r], d);
      EXCL(col[c], d);
      EXCL(box[b], d)
    END;
    INC(d)
  END;
  cell[best] := 0
END Search;

PROCEDURE Solve(number: INTEGER; puzzle: ARRAY OF CHAR);
VAR
  i, d, filled, r, c: INTEGER;
BEGIN
  filled := 0;
  found := 0;
  nodes := 0;
  FOR i := 0 TO 8 DO
    row[i] := {};
    col[i] := {};
    box[i] := {}
  END;
  FOR i := 0 TO 80 DO
    d := ORD(puzzle[i]) - ORD("0");
    cell[i] := d;
    IF d # 0 THEN
      INCL(row[i DIV 9], d - 1);
      INCL(col[i MOD 9], d - 1);
      INCL(box[BoxOf(i)], d - 1);
      INC(filled)
    END
  END;
  Search(filled);
  WriteString("puzzle ");
  WriteInt(number, 1);
  IF found = 1 THEN
    WriteString(": one solution, ")
  ELSE
    WriteString(": not unique, ")
  END;
  WriteInt(nodes, 1);
  WriteString(" nodes");
  WriteLn;
  FOR r := 0 TO 8 DO
    FOR c := 0 TO 8 DO
      WriteInt(solution[r * 9 + c], 1);
      IF c = 8 THEN
        WriteLn
      ELSIF c MOD 3 = 2 THEN
        WriteString(" | ")
      ELSE
        Write(" ")
      END
    END;
    IF (r = 2) OR (r = 5) THEN
      WriteString("------+-------+------");
      WriteLn
    END
  END
END Solve;

BEGIN
  Solve(1, Puzzle1);
  Solve(2, Puzzle2);
  Solve(3, Puzzle3)
END Sudoku.
