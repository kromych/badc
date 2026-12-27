IMPLEMENTATION MODULE Kernel;

FROM SYSTEM IMPORT ADDRESS, CAST, SHIFT;
FROM Heap IMPORT malloc, free, abort;

TYPE Tree = POINTER TO Node;
     Node = RECORD left, right: Tree END;

PROCEDURE Build(depth: INTEGER): Tree;
VAR t: Tree;
BEGIN
  t := CAST(Tree, malloc(SIZE(Node)));
  IF t = NIL THEN abort END;
  IF depth > 0 THEN
    t^.left := Build(depth-1);
    t^.right := Build(depth-1)
  ELSE
    t^.left := NIL; t^.right := NIL
  END;
  RETURN t
END Build;

PROCEDURE Count(t: Tree): INTEGER;
BEGIN
  IF t^.left = NIL THEN RETURN 1 END;
  RETURN 1 + Count(t^.left) + Count(t^.right)
END Count;

PROCEDURE Destroy(t: Tree);
BEGIN
  IF t^.left # NIL THEN Destroy(t^.left); Destroy(t^.right) END;
  free(CAST(ADDRESS, t))
END Destroy;

PROCEDURE bench(n: INTEGER): REAL;
VAR d, i, iterations, total: INTEGER; t, longLived: Tree;
BEGIN
  t := Build(n+1);
  total := Count(t);
  Destroy(t);
  longLived := Build(n);
  FOR d := 4 TO n BY 2 DO
    iterations := CAST(INTEGER, SHIFT(BITSET{0}, n-d+4));
    FOR i := 1 TO iterations DO
      t := Build(d);
      INC(total, Count(t));
      Destroy(t)
    END
  END;
  INC(total, Count(longLived));
  Destroy(longLived);
  RETURN FLOAT(total)
END bench;

END Kernel.
