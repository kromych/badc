IMPLEMENTATION MODULE fc;
PROCEDURE fctwice (x: INTEGER) : INTEGER;
BEGIN
  INC(fccount); RETURN 2 * x
END fctwice;
BEGIN
  fccount := 0
END fc.
