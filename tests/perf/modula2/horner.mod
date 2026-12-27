IMPLEMENTATION MODULE Kernel;

CONST Count = 4096;
VAR c: ARRAY [0..15] OF REAL;
    xs: ARRAY [0..Count-1] OF REAL;

PROCEDURE Horner(x: REAL): REAL;
BEGIN
  RETURN c[0] + x*(c[1] + x*(c[2] + x*(c[3] + x*(c[4] + x*(c[5] + x*(c[6]
       + x*(c[7] + x*(c[8] + x*(c[9] + x*(c[10] + x*(c[11] + x*(c[12]
       + x*(c[13] + x*(c[14] + x*c[15]))))))))))))))
END Horner;

PROCEDURE Estrin(x: REAL): REAL;
VAR x2, x4, x8, q0, q1, q2, q3: REAL;
BEGIN
  x2 := x*x; x4 := x2*x2; x8 := x4*x4;
  q0 := (c[0]+c[1]*x) + (c[2]+c[3]*x)*x2;
  q1 := (c[4]+c[5]*x) + (c[6]+c[7]*x)*x2;
  q2 := (c[8]+c[9]*x) + (c[10]+c[11]*x)*x2;
  q3 := (c[12]+c[13]*x) + (c[14]+c[15]*x)*x2;
  RETURN (q0 + q1*x4) + (q2 + q3*x4)*x8
END Estrin;

PROCEDURE bench(n: INTEGER): REAL;
VAR i, r: INTEGER; h, e: REAL;
BEGIN
  c[0] := 1.0;
  FOR i := 1 TO 15 DO c[i] := c[i-1] / FLOAT(i) END;
  FOR i := 0 TO Count-1 DO xs[i] := (FLOAT(i) + 0.5) / FLOAT(Count) - 0.5 END;
  h := 0.0; e := 0.0;
  FOR r := 1 TO n DO
    FOR i := 0 TO Count-1 DO h := h + Horner(xs[i]) END
  END;
  FOR r := 1 TO n DO
    FOR i := 0 TO Count-1 DO e := e + Estrin(xs[i]) END
  END;
  RETURN h+e
END bench;

END Kernel.
