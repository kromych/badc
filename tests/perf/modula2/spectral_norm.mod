IMPLEMENTATION MODULE Kernel;

FROM MathC IMPORT sqrt;

TYPE Vector = ARRAY [0..1999] OF REAL;
VAR u, v, tmp: Vector;

PROCEDURE Element(i, j: INTEGER): REAL;
BEGIN
  RETURN 1.0 / FLOAT((i + j)*(i + j + 1) DIV 2 + i + 1)
END Element;

PROCEDURE MulAtA(VAR x, y: Vector; n: INTEGER);
VAR i, j: INTEGER; s: REAL;
BEGIN
  FOR i := 0 TO n-1 DO
    s := 0.0;
    FOR j := 0 TO n-1 DO s := s + Element(i,j)*x[j] END;
    tmp[i] := s
  END;
  FOR i := 0 TO n-1 DO
    s := 0.0;
    FOR j := 0 TO n-1 DO s := s + Element(j,i)*tmp[j] END;
    y[i] := s
  END
END MulAtA;

PROCEDURE bench(n: INTEGER): REAL;
VAR i: INTEGER; uv, vv: REAL;
BEGIN
  FOR i := 0 TO n-1 DO u[i] := 1.0 END;
  FOR i := 1 TO 10 DO
    MulAtA(u, v, n);
    MulAtA(v, u, n)
  END;
  uv := 0.0; vv := 0.0;
  FOR i := 0 TO n-1 DO
    uv := uv + u[i]*v[i];
    vv := vv + v[i]*v[i]
  END;
  RETURN sqrt(uv/vv)
END bench;

END Kernel.
