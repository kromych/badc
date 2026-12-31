IMPLEMENTATION MODULE Kernel;

FROM MathC IMPORT sqrt;

CONST
  TwoPi = 6.283185307179586476925286766559;
  Steps4 = 2000;
  Steps8 = 200;

TYPE
  State = ARRAY [0..3] OF REAL;
  Stages = ARRAY [0..3] OF State;

VAR
  a: Stages;
  b: State;

PROCEDURE InitTableau;
BEGIN
  b[0] := 1.73927422568726925E-01;
  b[1] := 3.26072577431273047E-01;
  b[2] := b[1];
  b[3] := b[0];
  a[0,0] := 8.69637112843634624E-02; a[0,1] := -2.66041800849987943E-02;
  a[0,2] := 1.26274626894047250E-02; a[0,3] := -3.55514968579568333E-03;
  a[1,0] := 1.88118117499868065E-01; a[1,1] := 1.63036288715636524E-01;
  a[1,2] := -2.78804286024708949E-02; a[1,3] := 6.73550059453815585E-03;
  a[2,0] := 1.67191921974188779E-01; a[2,1] := 3.53953006033743967E-01;
  a[2,2] := 1.63036288715636524E-01; a[2,3] := -1.41906949311411436E-02;
  a[3,0] := 1.77482572254522603E-01; a[3,1] := 3.13445114741868369E-01;
  a[3,2] := 3.52676757516271866E-01; a[3,3] := 8.69637112843634624E-02
END InitTableau;

PROCEDURE Kepler(VAR s, ds: State);
VAR x, y, r2, invR3: REAL;
BEGIN
  x := s[0]; y := s[1];
  r2 := x*x + y*y;
  invR3 := 1.0 / (r2 * sqrt(r2));
  ds[0] := s[2]; ds[1] := s[3];
  ds[2] := -x * invR3; ds[3] := -y * invR3
END Kepler;

PROCEDURE RK4(VAR s: State; h: REAL);
VAR k1, k2, k3, k4, tmp: State;
    h2, h6: REAL; d: INTEGER;
BEGIN
  h2 := 0.5*h; h6 := h/6.0;
  Kepler(s, k1);
  FOR d := 0 TO 3 DO tmp[d] := s[d] + h2*k1[d] END;
  Kepler(tmp, k2);
  FOR d := 0 TO 3 DO tmp[d] := s[d] + h2*k2[d] END;
  Kepler(tmp, k3);
  FOR d := 0 TO 3 DO tmp[d] := s[d] + h*k3[d] END;
  Kepler(tmp, k4);
  FOR d := 0 TO 3 DO
    s[d] := s[d] + h6*(k1[d] + 2.0*k2[d] + 2.0*k3[d] + k4[d])
  END
END RK4;

PROCEDURE RK8(VAR s: State; h: REAL);
VAR k: Stages; first, stage, next: State;
    i, d, iter: INTEGER;
    diff, maxDiff, a0, a1, a2, a3: REAL;
BEGIN
  Kepler(s, first);
  FOR i := 0 TO 3 DO k[i] := first END;
  iter := 0;
  LOOP
    maxDiff := 0.0;
    FOR i := 0 TO 3 DO
      a0 := a[i,0]; a1 := a[i,1]; a2 := a[i,2]; a3 := a[i,3];
      FOR d := 0 TO 3 DO
        stage[d] := s[d] + h*(a0*k[0,d] + a1*k[1,d] + a2*k[2,d] + a3*k[3,d])
      END;
      Kepler(stage, next);
      FOR d := 0 TO 3 DO
        diff := ABS(next[d] - k[i,d]);
        IF diff > maxDiff THEN maxDiff := diff END;
        k[i,d] := next[d]
      END
    END;
    INC(iter);
    IF (iter = 32) OR (maxDiff < 1.0E-14) THEN EXIT END
  END;
  FOR d := 0 TO 3 DO
    s[d] := s[d] + h*(b[0]*k[0,d] + b[1]*k[1,d] + b[2]*k[2,d] + b[3]*k[3,d])
  END
END RK8;

PROCEDURE Energy(VAR s: State): REAL;
BEGIN
  RETURN 0.5*(s[2]*s[2] + s[3]*s[3]) - 1.0/sqrt(s[0]*s[0] + s[1]*s[1])
END Energy;

PROCEDURE PositionError(VAR s: State): REAL;
VAR x: REAL;
BEGIN
  x := s[0] - 0.4;
  RETURN sqrt(x*x + s[1]*s[1])
END PositionError;

PROCEDURE bench(n: INTEGER): REAL;
VAR s4, s8: State;
    h4, h8, err4, err8, l8: REAL;
    step: INTEGER;
BEGIN
  InitTableau;
  s4[0] := 0.4; s4[1] := 0.0; s4[2] := 0.0; s4[3] := 2.0;
  s8 := s4;
  h4 := TwoPi / FLOAT(Steps4); h8 := TwoPi / FLOAT(Steps8);
  FOR step := 1 TO n*Steps4 DO RK4(s4, h4) END;
  FOR step := 1 TO n*Steps8 DO RK8(s8, h8) END;
  err4 := PositionError(s4); err8 := PositionError(s8);
  l8 := s8[0]*s8[3] - s8[1]*s8[2];
  IF (err4 > 1.0E-3) OR (ABS(Energy(s4) + 0.5) > 1.0E-6) OR
     (err8 > 1.0E-8) OR (ABS(Energy(s8) + 0.5) > 1.0E-12) OR
     (ABS(l8 - 0.8) > 1.0E-12) THEN RETURN -1.0 END;
  RETURN err4 + err8
END bench;

END Kernel.
