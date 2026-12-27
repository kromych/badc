IMPLEMENTATION MODULE Kernel;

FROM MathC IMPORT sqrt, sin, cos;

CONST
  N = 10;
  NDVR = N*N*N;
  Steps = 90;
  W1 = 3832.17; W2 = 1648.47; W3 = 3942.53;
  Phi111 = -309.5; Phi112 = 36.0; Phi122 = 155.0;
  Phi222 = -62.0; Phi133 = -922.0; Phi233 = 142.0;
  Phi1111 = 35.0; Phi2222 = 12.0; Phi3333 = 38.0;
  Phi1122 = -22.0; Phi1133 = 95.0; Phi2233 = -24.0;

TYPE
  Grid = ARRAY [0..N-1] OF REAL;
  Matrix = ARRAY [0..N*N-1] OF REAL;
  Vector = ARRAY [0..NDVR-1] OF REAL;
  Coeffs = ARRAY [0..Steps-1] OF REAL;

VAR
  t1, t2, t3: Matrix;
  q1Pts, q2Pts, q3Pts: Grid;
  potential: Vector;
  basis: ARRAY [0..Steps-1] OF Vector;
  triDiag, triVec: ARRAY [0..Steps*Steps-1] OF REAL;
  triEval: Coeffs;

(* Cyclic Jacobi rotations with eigenpairs sorted in ascending order. *)
PROCEDURE Jacobi(n: INTEGER; VAR a, values, vectors: ARRAY OF REAL);
VAR i, j, p, q, r, sweep, best: INTEGER;
    off, apq, app, aqq, tau, t, c, s, arp, arq, vrp, vrq, tmp: REAL;
BEGIN
  FOR i := 0 TO n-1 DO
    FOR j := 0 TO n-1 DO
      IF i = j THEN vectors[i*n+j] := 1.0 ELSE vectors[i*n+j] := 0.0 END
    END
  END;
  sweep := 0;
  LOOP
    IF sweep = 60 THEN EXIT END;
    INC(sweep);
    off := 0.0;
    FOR p := 0 TO n-1 DO
      FOR q := p+1 TO n-1 DO
        apq := a[p*n+q];
        off := off + apq*apq
      END
    END;
    IF off < 1.0E-24 THEN EXIT END;
    FOR p := 0 TO n-1 DO
      FOR q := p+1 TO n-1 DO
        apq := a[p*n+q];
        IF ABS(apq) >= 1.0E-15 THEN
          app := a[p*n+p];
          aqq := a[q*n+q];
          tau := (aqq - app) / (2.0 * apq);
          IF tau >= 0.0 THEN
            t := 1.0 / (tau + sqrt(1.0 + tau*tau))
          ELSE
            t := -1.0 / (-tau + sqrt(1.0 + tau*tau))
          END;
          c := 1.0 / sqrt(1.0 + t*t);
          s := t*c;
          a[p*n+p] := app - t*apq;
          a[q*n+q] := aqq + t*apq;
          a[p*n+q] := 0.0;
          a[q*n+p] := 0.0;
          FOR r := 0 TO n-1 DO
            IF (r # p) AND (r # q) THEN
              arp := a[r*n+p]; arq := a[r*n+q];
              a[r*n+p] := c*arp - s*arq;
              a[p*n+r] := a[r*n+p];
              a[r*n+q] := s*arp + c*arq;
              a[q*n+r] := a[r*n+q]
            END;
            vrp := vectors[r*n+p]; vrq := vectors[r*n+q];
            vectors[r*n+p] := c*vrp - s*vrq;
            vectors[r*n+q] := s*vrp + c*vrq
          END
        END
      END
    END
  END;
  FOR i := 0 TO n-1 DO values[i] := a[i*n+i] END;
  FOR i := 0 TO n-1 DO
    best := i;
    FOR j := i+1 TO n-1 DO
      IF values[j] < values[best] THEN best := j END
    END;
    IF best # i THEN
      tmp := values[i]; values[i] := values[best]; values[best] := tmp;
      FOR r := 0 TO n-1 DO
        tmp := vectors[r*n+i];
        vectors[r*n+i] := vectors[r*n+best];
        vectors[r*n+best] := tmp
      END
    END
  END
END Jacobi;

(* Harmonic oscillator grid and kinetic matrix in the position basis. *)
PROCEDURE BuildDVR(omega: REAL; VAR points: Grid; VAR kinetic: Matrix);
VAR q, u, fbr, tmp: Matrix;
    m, i, j, k: INTEGER;
    v, off, sum: REAL;
BEGIN
  FOR i := 0 TO N*N-1 DO q[i] := 0.0; fbr[i] := 0.0 END;
  FOR m := 0 TO N-2 DO
    v := sqrt(0.5 * FLOAT(m+1));
    q[m*N+m+1] := v;
    q[(m+1)*N+m] := v
  END;
  Jacobi(N, q, points, u);

  FOR m := 0 TO N-1 DO
    fbr[m*N+m] := 0.5*omega*(FLOAT(m) + 0.5);
    IF m+2 < N THEN
      off := -0.25*omega*sqrt(FLOAT((m+1)*(m+2)));
      fbr[m*N+m+2] := off;
      fbr[(m+2)*N+m] := off
    END
  END;
  FOR i := 0 TO N-1 DO
    FOR j := 0 TO N-1 DO
      sum := 0.0;
      FOR k := 0 TO N-1 DO sum := sum + fbr[i*N+k]*u[k*N+j] END;
      tmp[i*N+j] := sum
    END
  END;
  FOR i := 0 TO N-1 DO
    FOR j := 0 TO N-1 DO
      sum := 0.0;
      FOR k := 0 TO N-1 DO sum := sum + u[k*N+i]*tmp[k*N+j] END;
      kinetic[i*N+j] := sum
    END
  END
END BuildDVR;

PROCEDURE BuildPotential;
VAR i, j, k: INTEGER;
    x, y, z, x2, y2, z2, x3, y3, x4, y4, z4: REAL;
    harmonic, cubic, quartic, r2: REAL;
BEGIN
  FOR i := 0 TO N-1 DO
    x := q1Pts[i]; x2 := x*x; x3 := x2*x; x4 := x2*x2;
    FOR j := 0 TO N-1 DO
      y := q2Pts[j]; y2 := y*y; y3 := y2*y; y4 := y2*y2;
      FOR k := 0 TO N-1 DO
        z := q3Pts[k]; z2 := z*z; z4 := z2*z2;
        harmonic := 0.5*(W1*x2 + W2*y2 + W3*z2);
        cubic := (Phi111/6.0)*x3 + 0.5*Phi112*x2*y + 0.5*Phi122*x*y2
               + (Phi222/6.0)*y3 + 0.5*Phi133*x*z2 + 0.5*Phi233*y*z2;
        quartic := (Phi1111/24.0)*x4 + (Phi2222/24.0)*y4 + (Phi3333/24.0)*z4
                 + 0.25*Phi1122*x2*y2 + 0.25*Phi1133*x2*z2 + 0.25*Phi2233*y2*z2;
        r2 := x2 + y2 + z2;
        potential[(i*N+j)*N+k] := harmonic + cubic + quartic + 0.08*r2*r2
      END
    END
  END
END BuildPotential;

(* Apply the diagonal potential and the three kinetic contractions. *)
PROCEDURE ApplyH(VAR input, output: Vector);
VAR i, j, k, ip, jp, kp, ij, jk, src, dst: INTEGER;
    t, s: REAL;
BEGIN
  FOR i := 0 TO NDVR-1 DO output[i] := potential[i]*input[i] END;
  FOR i := 0 TO N-1 DO
    FOR ip := 0 TO N-1 DO
      t := t1[i*N+ip];
      src := ip*N*N; dst := i*N*N;
      FOR jk := 0 TO N*N-1 DO
        output[dst+jk] := output[dst+jk] + t*input[src+jk]
      END
    END
  END;
  FOR i := 0 TO N-1 DO
    FOR j := 0 TO N-1 DO
      dst := (i*N+j)*N;
      FOR jp := 0 TO N-1 DO
        t := t2[j*N+jp];
        src := (i*N+jp)*N;
        FOR k := 0 TO N-1 DO output[dst+k] := output[dst+k] + t*input[src+k] END
      END
    END
  END;
  FOR ij := 0 TO N*N-1 DO
    src := ij*N;
    FOR k := 0 TO N-1 DO
      s := 0.0;
      FOR kp := 0 TO N-1 DO s := s + t3[k*N+kp]*input[src+kp] END;
      output[src+k] := output[src+k] + s
    END
  END
END ApplyH;

PROCEDURE Lanczos;
VAR i, j, m, pass: INTEGER;
    norm2, v, inv, a, b, dot: REAL;
    alpha, beta: Coeffs; w: Vector;
BEGIN
  norm2 := 0.0;
  FOR i := 0 TO NDVR-1 DO
    v := sin(0.37*FLOAT(i+1)) + 0.5*cos(0.71*FLOAT(i+1));
    basis[0,i] := v;
    norm2 := norm2 + v*v
  END;
  inv := 1.0/sqrt(norm2);
  FOR i := 0 TO NDVR-1 DO basis[0,i] := basis[0,i]*inv END;

  FOR m := 0 TO Steps-1 DO
    ApplyH(basis[m], w);
    a := 0.0;
    FOR i := 0 TO NDVR-1 DO a := a + basis[m,i]*w[i] END;
    alpha[m] := a;
    FOR pass := 1 TO 2 DO
      FOR j := 0 TO m DO
        dot := 0.0;
        FOR i := 0 TO NDVR-1 DO dot := dot + basis[j,i]*w[i] END;
        FOR i := 0 TO NDVR-1 DO w[i] := w[i] - dot*basis[j,i] END
      END
    END;
    norm2 := 0.0;
    FOR i := 0 TO NDVR-1 DO norm2 := norm2 + w[i]*w[i] END;
    b := sqrt(norm2);
    beta[m] := b;
    IF m+1 < Steps THEN
      IF b > 1.0E-14 THEN inv := 1.0/b ELSE inv := 0.0 END;
      FOR i := 0 TO NDVR-1 DO basis[m+1,i] := w[i]*inv END
    END
  END;

  FOR i := 0 TO Steps*Steps-1 DO triDiag[i] := 0.0 END;
  FOR m := 0 TO Steps-1 DO
    triDiag[m*Steps+m] := alpha[m];
    IF m+1 < Steps THEN
      triDiag[m*Steps+m+1] := beta[m];
      triDiag[(m+1)*Steps+m] := beta[m]
    END
  END;
  Jacobi(Steps, triDiag, triEval, triVec)
END Lanczos;

PROCEDURE bench(n: INTEGER): REAL;
VAR rep: INTEGER; zpe, nu2, overtone, nu1, nu3, checksum: REAL;
BEGIN
  BuildDVR(W1, q1Pts, t1);
  BuildDVR(W2, q2Pts, t2);
  BuildDVR(W3, q3Pts, t3);
  BuildPotential;
  checksum := 0.0;
  FOR rep := 1 TO n DO
    Lanczos;
    checksum := checksum + (triEval[0] + triEval[1] + triEval[3] + triEval[4])
  END;
  zpe := triEval[0]; nu2 := triEval[1]-zpe; overtone := triEval[2]-zpe;
  nu1 := triEval[3]-zpe; nu3 := triEval[4]-zpe;
  IF (zpe < 4400.0) OR (zpe > 4900.0) OR (nu2 < 1450.0) OR (nu2 > 1750.0)
     OR (overtone <= nu2) OR (nu1 <= overtone) OR (nu3 <= nu1)
     OR (nu1 < 3400.0) OR (nu1 > 3950.0) OR (nu3 < 3500.0) OR (nu3 > 4050.0)
     OR (checksum <= 0.0) THEN RETURN -1.0 END;
  RETURN zpe + nu2 + overtone + nu1 + nu3
END bench;

END Kernel.
